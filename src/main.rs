mod artifacts;
mod config;
mod doctor;
mod gencmd;
mod embedcfg;
mod historycmd;
mod mcpcmd;
mod skillcmd;
mod webcmd;

use clap::{Parser, Subcommand};
use ql_core::{CoreConfig, tools::ShellKind};
use ql_provider::mock::MockProvider;
use ql_provider::models::{self, Registry};
use ql_provider::openai::OpenAiProvider;
use ql_provider::Provider;
use std::sync::Arc;

#[derive(Parser)]
#[command(
    name = "kisslake",
    version = env!("KISSLAKE_VERSION"),
    long_version = concat!(env!("KISSLAKE_VERSION"), "\ntarget:  ", env!("KISSLAKE_TARGET"), "\nprofile: ", env!("KISSLAKE_PROFILE")),
    about = "Local-model agent harness"
)]
struct Cli {
    /// Model id (default: config `model`, else registry role "main").
    #[arg(long, short, global = true)]
    model: Option<String>,
    /// Reasoning effort, e.g. low, medium, high (`kisslake models` lists each model's; only sent if the model supports it).
    #[arg(long, global = true)]
    effort: Option<String>,
    /// Use the offline mock provider instead of the model servers.
    #[arg(long)]
    mock: bool,
    /// Do not write a session log file.
    #[arg(long)]
    no_save: bool,
    /// Continue the most recent session started in this directory.
    #[arg(long, short = 'c')]
    r#continue: bool,
    /// Resume a session by id (prefix is enough; see `kisslake sessions`).
    #[arg(long, short = 'r', value_name = "ID")]
    resume: Option<String>,
    /// Optional agent name stored in the session metadata.
    #[arg(long)]
    name: Option<String>,
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Check connectivity; with --probe, test every registry model's capabilities.
    Doctor {
        /// Probe streaming, reasoning, tool calls and effort for each model.
        #[arg(long)]
        probe: bool,
        /// Comma-separated model ids to probe (default: all text models in the registry).
        #[arg(long, value_delimiter = ',')]
        models: Option<Vec<String>>,
    },
    /// List saved sessions (most recent first).
    Sessions {
        /// Only sessions started in the current directory.
        #[arg(long)]
        here: bool,
        /// Also subagents' own session logs (hidden by default).
        #[arg(long)]
        all: bool,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Skill library: list, search, show, validate, paths, eject.
    Skill {
        #[command(subcommand)]
        action: skillcmd::SkillCmd,
    },
    /// Past sessions: search, show, digest, reindex.
    History {
        #[command(subcommand)]
        action: historycmd::HistoryCmd,
    },
    /// Learnings (durable facts): add, search, list, verify, rm.
    Learn {
        #[command(subcommand)]
        action: historycmd::LearnCmd,
    },
    /// Use an MCP server for a task: list its tools, call one, disconnect (servers in mcp.json).
    Mcp {
        /// Another mcp.json (default: the one in kisslake's config folder).
        #[arg(long, global = true)]
        config: Option<std::path::PathBuf>,
        #[command(subcommand)]
        what: mcpcmd::McpCmd,
    },
    /// Web search, page scraping and image search (serper.dev; key in SERPER_API_KEY).
    Web {
        #[command(subcommand)]
        what: webcmd::WebCmd,
    },
    /// Generate images on the local image service; files go to the artifacts folder.
    Gen {
        #[command(subcommand)]
        what: gencmd::GenCmd,
    },
    /// Retrieval evaluation: measure skill search quality on a query set.
    Eval {
        #[command(subcommand)]
        what: skillcmd::EvalCmd,
    },
    /// Print the effective model registry, endpoints and roles.
    Models,
    /// Write a sample config file if none exists and print its path.
    Config,
}

struct Settings {
    cfg: config::Config,
}

impl Settings {
    /// One client per configured endpoint (each capped at its slots), routed by model id.
    fn provider(&self) -> anyhow::Result<ql_provider::router::Router> {
        let mut eps: std::collections::BTreeMap<String, Arc<dyn Provider>> = std::collections::BTreeMap::new();
        for (name, e) in config::endpoints(&self.cfg) {
            // A missing key is not fatal here: a server that needs one answers 401 when used.
            let key = e.api_key_env.as_ref().and_then(|var| std::env::var(var).ok()).unwrap_or_default();
            let client: Arc<dyn Provider> = Arc::new(OpenAiProvider::new(name.clone(), e.url, key)?);
            eps.insert(name, Arc::new(ql_provider::limit::LimitedProvider::new(client, e.slots.unwrap_or(1))));
        }
        Ok(ql_provider::router::Router::new(eps, "llama"))
    }
}

/// Subagents that may run at once: the slots of the subagent model's endpoint. The parent waits
/// inside its `agent` call meanwhile, and the endpoint's limit caps everyone together anyway.
fn subagent_parallel(cfg: &config::Config, sub: &str) -> usize {
    let ep = models::lookup(sub).map(|i| i.endpoint.clone()).unwrap_or_else(|| "llama".into());
    config::endpoints(cfg).get(&ep).and_then(|e| e.slots).unwrap_or(1)
}

/// Session logs keep everything verbatim (commands, output, anything a command printed), so
/// kisslake's data and cache folders are kept private to the user on Unix: `0700` on the
/// `kisslake` folder itself makes everything below it (sessions, artifacts, knowledge, history
/// index) unreachable for other local users, whatever the umask made the files. A missing folder
/// is created 0700; Windows' per-user folders are private already.
fn private_data_dirs() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::fs::DirBuilderExt;
        for base in [ql_dirs::data_local_dir(), ql_dirs::cache_dir()].into_iter().flatten() {
            let d = base.join("kisslake");
            if !d.exists() {
                // First run: create it private (its parents with the usual mode), so nothing
                // written before the next start is readable by others.
                if let Some(parent) = d.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::DirBuilder::new().mode(0o700).create(&d);
                continue;
            }
            // Only the owner may change the mode: a folder that isn't ours fails quietly.
            if let Ok(m) = std::fs::metadata(&d)
                && m.is_dir()
                && m.permissions().mode() & 0o077 != 0
            {
                let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700));
            }
        }
    }
}

fn main() -> anyhow::Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    let res = rt.block_on(real_main());
    // Dropping the runtime waits for every spawn_blocking task. A blocking task that never ends
    // (e.g. a read on a pipe that stays open) would keep the process alive after the UI closed.
    let t = std::time::Instant::now();
    rt.shutdown_timeout(std::time::Duration::from_secs(1));
    if std::env::var_os("KISSLAKE_DEBUG_SHUTDOWN").is_some() {
        eprintln!("runtime shutdown took {:?}", t.elapsed());
    }
    res
}

async fn real_main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    private_data_dirs();
    let (cfg, overrides) = config::load()?;
    let refs: Vec<&str> = overrides.iter().map(String::as_str).collect();
    models::init(Registry::load(&refs).map_err(|e| anyhow::anyhow!("model registry: {e}"))?);
    let reg = models::registry();
    let model = cli
        .model
        .clone()
        .or_else(|| cfg.model.clone())
        .or_else(|| reg.role("main").map(String::from))
        .ok_or_else(|| anyhow::anyhow!("no model: set `model` in config.toml or a `main` role in models.toml"))?;
    let effort = cli.effort.clone().or_else(|| cfg.effort.clone());
    let s = Settings { cfg };

    match cli.cmd {
        Some(Cmd::Doctor { probe, models }) => {
            let p = s.provider()?;
            println!("kisslake: {}", env!("KISSLAKE_VERSION"));
            println!("system:   {}", ql_core::platform_summary());
            for (name, e) in config::endpoints(&s.cfg) {
                println!("endpoint: {name:<8} {} (slots {})", e.url, e.slots.unwrap_or(1));
            }
            println!(
                "web:      {}",
                if std::env::var(webcmd::KEY_VAR).is_ok_and(|k| !k.trim().is_empty()) { format!("{} set (kisslake web …)", webcmd::KEY_VAR) } else { format!("{} not set (web search unavailable)", webcmd::KEY_VAR) }
            );
            if probe {
                doctor::probe(Arc::new(p), models, 1).await
            } else {
                println!("model:    {model}");
                doctor::quick(&p, &model).await
            }
        }
        Some(Cmd::Models) => {
            println!("registry verified_at {}", reg.meta.verified_at);
            for m in &reg.models {
                println!(
                    "{:<28} {:<7} ctx={:<7} vision={:<5} thinking={:<7} {}",
                    m.id,
                    m.endpoint,
                    m.context,
                    m.vision,
                    format!("{:?}", m.thinking).to_lowercase(),
                    m.notes
                );
            }
            println!("\nroles:");
            for (r, m) in &reg.roles {
                println!("  {r:<11} {m}");
            }
            for r in ["compact", "subagent", "digest"].into_iter().filter(|r| reg.role(r).is_none()) {
                println!("  {r:<11} (the main model)");
            }
            Ok(())
        }
        Some(Cmd::Sessions { here, all, limit }) => {
            let Some(dir) = s.cfg.sessions_dir.clone().or_else(ql_core::default_sessions_dir) else { return Ok(()) };
            let cwd = std::env::current_dir()?.display().to_string();
            for x in ql_core::sessions::list(&dir).into_iter().filter(|x| (!here || x.cwd == cwd) && (all || !x.is_subagent())).take(limit) {
                let first: String = x.first_user.chars().take(60).collect();
                let name = x.agent_name.map(|n| format!(" [{n}]")).unwrap_or_default();
                println!("{}  {}  {:>3} msgs  {:<18} {}{}  — {}", &x.id, x.created, x.turns, x.model, x.cwd, name, first);
            }
            Ok(())
        }
        Some(Cmd::Skill { action }) => skillcmd::run(action, &s.cfg),
        Some(Cmd::History { action }) => {
            historycmd::history(action, &s.cfg, &model, || Ok(Arc::new(s.provider()?) as Arc<dyn Provider>)).await
        }
        Some(Cmd::Learn { action }) => historycmd::learn(action, &s.cfg),
        Some(Cmd::Web { what }) => webcmd::run(what).await,
        Some(Cmd::Gen { what }) => gencmd::run(what, &s.cfg).await,
        Some(Cmd::Mcp { config, what }) => {
            let code = mcpcmd::run(what, mcpcmd::Opts { config }).await?;
            if code != 0 {
                use std::io::Write;
                let _ = std::io::stdout().flush();
                std::process::exit(code);
            }
            Ok(())
        }
        Some(Cmd::Eval { what }) => skillcmd::eval(what, &s.cfg),
        Some(Cmd::Config) => {
            match config::ensure_sample() {
                Some(p) => println!("created {}", p.display()),
                None => println!("{}", config::config_dir().map(|d| d.join("config.toml").display().to_string()).unwrap_or_default()),
            }
            Ok(())
        }
        None => {
            // Each endpoint caps its own in-flight requests (its slots), shared by the agent and its subagents.
            let provider: Arc<dyn Provider> = if cli.mock { Arc::new(MockProvider::default()) } else { Arc::new(s.provider()?) };
            let mut metadata = std::collections::BTreeMap::new();
            metadata.insert("kisslake_version".into(), serde_json::json!(env!("KISSLAKE_VERSION")));
            if let Some(n) = cli.name {
                metadata.insert("agent_name".into(), serde_json::json!(n));
            }
            let shell = match s.cfg.shell.as_deref() {
                Some("pwsh") | Some("powershell") => ShellKind::Pwsh,
                Some("bash") => ShellKind::Bash,
                _ => ShellKind::platform_default(),
            };
            let sessions_dir = if cli.no_save { None } else { s.cfg.sessions_dir.clone().or_else(ql_core::default_sessions_dir) };
            let cwd = std::env::current_dir()?;
            let (approvals, approvals_rx) = ql_core::safety::Approvals::new();
            let library = ql_skills::Library::load(ql_skills::builtin::BUILTIN, &config::skill_roots(&s.cfg, &cwd));
            let library_errors: Vec<String> = library.errors.iter().map(|(p, e)| format!("{}: {e}", p.display())).collect();
            let resume = match (&cli.resume, cli.r#continue, &sessions_dir) {
                (Some(id), _, Some(dir)) => Some(ql_core::sessions::find(dir, id).map_err(|e| anyhow::anyhow!(e))?.path),
                (None, true, Some(dir)) => Some(
                    ql_core::sessions::latest_for_cwd(dir, &cwd)
                        .ok_or_else(|| anyhow::anyhow!("no previous session in {}", cwd.display()))?
                        .path,
                ),
                (Some(_), _, None) | (None, true, None) => anyhow::bail!("sessions are not saved (--no-save)"),
                _ => None,
            };
            let cfg = CoreConfig {
                model: model.clone(),
                shell,
                cwd,
                sessions_dir,
                resume,
                effort,
                compact_at: s.cfg.compact_at.unwrap_or(160_000),
                keep_recent_tokens: s.cfg.keep_recent_tokens.unwrap_or(20_000),
                cache_ttl_secs: s.cfg.cache_ttl_secs.unwrap_or(1200),
                parallel_tools: s.cfg.parallel_tools.unwrap_or(true),
                tool_concurrency: s.cfg.tool_concurrency.unwrap_or(3),
                skills: Some(Arc::new(library)),
                skill_hint_min_score: if s.cfg.skill_hints.unwrap_or(true) { Some(s.cfg.skill_hint_min_score.unwrap_or(skillcmd::DEFAULT_HINT_SCORE)) } else { None },
                embeddings: embedcfg::config(&s.cfg),
                subagent: s.cfg.subagents.unwrap_or(true).then(|| {
                    let sub = reg.role("subagent").unwrap_or(&model).to_string();
                    ql_core::subagent::SubagentConfig { max_parallel: subagent_parallel(&s.cfg, &sub), model: sub, max_steps: s.cfg.subagent_max_steps.unwrap_or(40) }
                }),
                max_steps: None,
                role_prompt: None,
                shared_embedder: None,
                mcp_pool: None,
                safety: Some(ql_core::safety::SafetyConfig {
                    mode: ql_core::safety::Mode::parse(s.cfg.safety.as_deref().unwrap_or("standard")),
                    allow: s.cfg.safety_allow.clone().unwrap_or_default(),
                    confirm: s.cfg.safety_confirm.clone().unwrap_or_default(),
                }),
                approvals: Some(approvals.clone()),
                memory: if cli.no_save {
                    None
                } else {
                    let paths = historycmd::paths(&s.cfg);
                    Some(ql_core::MemoryConfig {
                        sync: historycmd::sync_enabled(&s.cfg, &paths),
                        paths,
                        digests: s.cfg.digests.unwrap_or(true) && !cli.mock,
                        idle_minutes: s.cfg.digest_idle_minutes.unwrap_or(0),
                        catch_up: s.cfg.digest_catch_up.unwrap_or(0),
                        hint_min_score: if s.cfg.history_hints.unwrap_or(true) { Some(s.cfg.history_hint_min_score.unwrap_or(ql_core::HISTORY_HINT_BM25)) } else { None },
                    })
                },
                metadata,
            };
            let name = provider.name().to_string();
            for e in library_errors {
                eprintln!("skill library: {e}");
            }
            let picker_paths = cfg.sessions_dir.clone().map(|d| {
                let p = historycmd::paths(&s.cfg);
                let sync = historycmd::sync_enabled(&s.cfg, &p);
                ql_tui::MemPaths { sessions: d, knowledge: p.knowledge, sync }
            });
            let (mut cfg, mut approvals_rx) = (cfg, approvals_rx);
            loop {
                let core = ql_core::spawn(provider.clone(), cfg.clone());
                #[cfg(feature = "screenshots")]
                if let Ok(script) = std::env::var("KISSLAKE_SHOT_SCRIPT") {
                    let script = std::fs::read_to_string(&script)?;
                    let title = std::env::var("KISSLAKE_SHOT_TITLE").unwrap_or_else(|_| "kisslake".into());
                    return ql_tui::shot::run(core, model.clone(), name.clone(), Some(approvals_rx), &script, &title).await;
                }
                let next = ql_tui::run(core, model.clone(), name.clone(), Some(approvals_rx), picker_paths.clone()).await?;
                // `/sessions` → Enter: resume the chosen session in a fresh core.
                let Some(path) = next else { return Ok(()) };
                let (a, rx) = ql_core::safety::Approvals::new();
                cfg.approvals = Some(a);
                cfg.resume = Some(path);
                approvals_rx = rx;
            }
        }
    }
}
