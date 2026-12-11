//! Embeds the history-eval corpus (eval/history) so `kisslake eval history` runs from any directory.

use std::path::Path;

fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, root, out);
        } else if p.extension().is_some_and(|x| x == "md" || x == "toml") {
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            let abs = p.canonicalize().unwrap().to_string_lossy().replace('\\', "/");
            out.push(format!("    ({rel:?}, include_str!({abs:?})),"));
        }
    }
}

fn git(args: &[&str]) -> Option<String> {
    let o = std::process::Command::new("git").args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

/// `0.1.0 (2e35825, 2026-12-06)`; `+dirty` when built with uncommitted changes. Release tarballs
/// built outside git can pass KISSLAKE_BUILD_COMMIT and KISSLAKE_BUILD_DATE (YYYY-MM-DD).
fn version_info() {
    let commit = std::env::var("KISSLAKE_BUILD_COMMIT").ok().or_else(|| git(&["rev-parse", "--short=7", "HEAD"]));
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"]).is_some();
    let date = std::env::var("KISSLAKE_BUILD_DATE").ok().or_else(|| git(&["log", "-1", "--format=%cs"])).unwrap_or_default();
    let ver = env!("CARGO_PKG_VERSION");
    let v = match commit {
        Some(c) => format!("{ver} ({c}{}, {date})", if dirty { "+dirty" } else { "" }),
        None => ver.to_string(),
    };
    println!("cargo:rustc-env=KISSLAKE_VERSION={v}");
    println!("cargo:rustc-env=KISSLAKE_TARGET={}", std::env::var("TARGET").unwrap_or_default());
    println!("cargo:rustc-env=KISSLAKE_PROFILE={}", std::env::var("PROFILE").unwrap_or_default());
    for p in [".git/HEAD", ".git/index", ".git/refs/heads"] {
        if Path::new(p).exists() {
            println!("cargo:rerun-if-changed={p}");
        }
    }
    println!("cargo:rerun-if-env-changed=KISSLAKE_BUILD_COMMIT");
    println!("cargo:rerun-if-env-changed=KISSLAKE_BUILD_DATE");
}

fn main() {
    version_info();
    let root = Path::new("eval/history");
    println!("cargo:rerun-if-changed=eval/history");
    let mut files = vec![];
    walk(root, root, &mut files);
    let src = format!("/// (path relative to eval/history, contents)\npub const HISTORY_EVAL: &[(&str, &str)] = &[\n{}\n];\n", files.join("\n"));
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("history_eval.rs"), src).unwrap();
}
