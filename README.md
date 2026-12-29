# [kisslake](https://www.simol.in/kisslake/)

A terminal agent for coding and system maintenance, **optimized for open-weight models on your own
hardware**: llama-server, Ollama or any other OpenAI-compatible server on your machine or network,
so your code and prompts stay with you. One binary for Linux and Windows. It reads and edits your files, runs commands
behind a safeguard, loads skills when a task needs them, and remembers what it learned across
sessions.

kisslake is the small sibling of [qwenlake](https://github.com/petrisi/qwenlake): six built-in
tools, short prompts, and everything else as skills and CLI commands.

![kisslake tracing three failing tests to float rounding of money, fixing it with Decimal, rerunning the tests and committing; the diff in the side pane](docs/images/fix.webp)

- **Six tools, that's all**: `shell`, `read`, `edit`, `write`, `skill`, `agent`. A session
  starts at under 2,000 tokens of context. Streaming reasoning and diffs in a side pane.
- **Built for local models**: a small context keeps prefill short and decoding fast on your own
  GPU. Each model's quirks live in a small registry, not in code.
- **Skills on demand**: a local semantic search finds the right skill, and the agent loads it only
  for the task.
- **A safeguard** checks every command before it runs: catastrophic deletes are blocked, risky ones
  ask you first.
- **Background jobs, subagents, memory**: long commands run in the background and report back;
  subagents work in parallel with their own context; session digests and learnings carry over to
  later sessions.
- **Vision and images**: the agent can look at screenshots and photos, and generate or edit images
  on a local image service.
- **MCP servers as a command**, connected only while a task needs them, with approval per call.

## Quick start

1. Download the release for your system from
   [Releases](https://github.com/petrisi/kisslake/releases) (Linux x86_64 tarball or Windows x64
   zip), check its `.sha256`, unpack, and put `kisslake` on your PATH. Or build it:
   `cargo install --git https://github.com/petrisi/kisslake --locked`.
2. Run `kisslake config` once. It writes a commented `config.toml` and prints its path. Point the
   endpoints at your servers (one server is enough: see [Requirements](#requirements)):

   ```toml
   [endpoints.llama]
   url = "http://gpu-host:8080/v1"
   slots = 3                          # requests in flight (llama-server --parallel)

   [endpoints.ollama]
   url = "http://gpu-host:11434/v1"   # optional: embeddings for skill and history search
   ```

3. `kisslake doctor` checks the servers, then run `kisslake` in your project folder.

Optional: `kisslake skill sync` fetches the [skill pack](https://github.com/petrisi/kisslake-skills).
Try it with no servers at all: `kisslake --mock` runs a scripted model.

## Requirements

**Minimum:** one OpenAI-compatible server with a model that streams and calls tools, with at
least 32K tokens of context. A single Ollama server is enough, with no embedding model and no
image service. kisslake has been run this way with a 9B Qwen model on Ollama. Point the `llama`
endpoint at it and name the model:

```toml
model = "qwen3.5-9b-high-ctx:latest"   # an Ollama tag with its context size (num_ctx) baked in

[endpoints.llama]
url = "http://gpu-host:11434/v1"
slots = 1
```

and give the model its context size in `models.toml` (see [Models](#models)):

```toml
[[model]]
id = "qwen3.5-9b-high-ctx:latest"
context = 262144
```

Without an embedding model, skill and history search use keywords only; without an image service,
`kisslake gen image` is unavailable. Everything else works. Larger models follow long tasks better.

**Recommended setup** (the author's, and what the built-in registry is set up for): one PC with
two GPUs and 62 GB of RAM.

| GPU | Server | Model | Used for |
|---|---|---|---|
| Intel Arc Pro B70, 32 GB | llama-server (llama.cpp, SYCL), 4 slots | Qwen4-35B-A3B (MoE, ~3B active), UD-Q4_K_XL, 262K context | the agent, subagents, vision, compaction, digests |
| NVIDIA RTX 3090, 24 GB | Ollama | `bge-m3` | embeddings for skill and history search |
| the same RTX 3090 | image service ([API](docs/image-service.md)) | FLUX.2-klein-4B | image generation and edits |

On this setup one request reads about 2,700 tokens/s and writes about 78 tokens/s, and a
1024×1024 image takes about 3 s. kisslake uses 3 of llama-server's 4 slots (`slots = 3`), which
leaves one for other clients.

## Contents

[Requirements](#requirements) · [Models](#models) · [Usage](#usage) · [Keys](#keys) · [Configuration](#configuration) ·
[Skills](#skills) · [Safeguard](#safeguard) · [Background jobs](#background-jobs) ·
[Subagents](#subagents) · [Memory across sessions](#memory-across-sessions) ·
[Compaction](#compaction) · [MCP servers](#mcp-servers) · [Vision and images](#vision-and-images) ·
[Web search](#web-search) · [Building from source](#building-from-source) ·
[Development](#development) · [Disclaimer and license](#disclaimer-and-license)

## Models

The built-in registry (`crates/ql-provider/registry.toml`) maps roles to models:

| Role | Model | Server |
|---|---|---|
| main, subagents, compaction, digests, vision | `qwen4-35b-a3b` (Qwen4-35B-A3B, MoE) | llama-server (`llama`) |
| embeddings (optional) | `bge-m3:latest` | Ollama (`ollama`) |
| images (optional) | `flux2-klein-4b` | image service (`image`) |

Only the main model is required. Without the embedding model, skill and history search fall back
to keyword search (BM25); without the image service, `kisslake gen image` is unavailable.
llama-server serves whatever model it loaded, so another model there works as is; give it its
own registry entry when its reasoning switches or context size differ.

To add a model, put it to `<config dir>/models.toml` (same schema; entries merge by `id`)
and pick it with `-m` or `model = ` in `config.toml`. A registry entry records what the model
needs: context size, reasoning switches and efforts, vision. `kisslake doctor --probe` tests
streaming, reasoning, tool calls and efforts for each model. For Ollama, use a model with its
context size (`num_ctx`) baked in: the OpenAI-compatible API can't set it per request.

## Usage

```sh
kisslake                                # start in the current folder
kisslake -m <model-id> --effort medium  # another model, reasoning effort
kisslake -c                             # continue the last session in this folder
kisslake -r 17853b                      # resume a session by id prefix
kisslake --mock                         # offline, scripted model
kisslake doctor [--probe]               # check the servers; --probe tests every model
kisslake sessions [--here] [--all]      # earlier sessions (--all includes subagents')
kisslake config | models                # sample config.toml | effective registry and endpoints
kisslake skill list | search <q> | show <name> | validate [dir] | paths | sync | eject <name>
kisslake history search <q> | show <id> | digest <id>|--missing | reindex | paths
kisslake learn add "<fact>"|- --subject a,b | search | list | proposed | accept | reject | verify | rm
kisslake mcp servers | tools <server> | schema <server> <tool> | call <server> <tool> '<json>'
kisslake web search "<query>" | scrape <url> | images "<query>"
kisslake gen image "<prompt>" [--image ref.png] [--size 1024x1024]
```

## Keys

| Key | Action |
|---|---|
| Enter | send (queued if the agent is busy) |
| Shift+Enter / Alt+Enter / Ctrl+J | newline |
| Esc | cancel the current step |
| ↑ on empty input | pull the last queued message back for editing |
| PgUp / PgDn / mouse wheel | scroll |
| F2 | side pane: the selected tool call, file diffs |
| Alt+↑ / Alt+↓, Ctrl+O | browse tool calls, expand one inline |
| Ctrl+R | show / hide reasoning |
| F3, `/jobs` | background jobs |
| `!cmd` | run `cmd` yourself; its output is added to the agent's context |
| Alt+V / `/paste`, `@path` | attach an image from the clipboard or a file |
| `/sessions`, `/learnings` | browse earlier sessions; review proposed learnings |
| `/model [id]`, `/compact [focus]`, `/clear`, `/help`, `/quit` | commands |
| Ctrl+C | clear input → cancel → quit (press twice) |

## Configuration

`kisslake config` writes a commented sample with every setting. Model overrides go in
`models.toml`. Sessions are logged as JSONL (`--no-save` to disable).

| | Linux | Windows |
|---|---|---|
| config (`config.toml`, `models.toml`, `mcp.json`, `skills/`) | `~/.config/kisslake` | `%APPDATA%\kisslake` |
| data (sessions, skill packs, artifacts, knowledge) | `~/.local/share/kisslake` | `%LOCALAPPDATA%\kisslake` |
| cache (embeddings, search index) | `~/.cache/kisslake` | `%LOCALAPPDATA%\kisslake` |

`KISSLAKE_HOME=<dir>` moves all three under one folder (handy for tests and portable setups).

## Skills

![With the Godot skill, the agent playtests the small game it built and checks the screenshot before reporting](docs/images/game.webp)

Skills use the [Agent Skills](https://agentskills.io/specification) format: a folder with a
`SKILL.md` (frontmatter `name`, `description`, optional `metadata`) plus optional `references/`,
`scripts/` and `platform/linux.md` / `platform/windows.md`. The agent has one `skill` tool:
`search`, `load`, `unload`, `list`. Sources, later wins: built-in → skill packs → your own
(`<config dir>/skills`) → the project's `.kisslake/skills`. Search combines local embeddings with
BM25; at the start of a turn kisslake may suggest a clearly matching skill to the agent.

## Safeguard

![A Windows skill loaded, and the safeguard asking before a recursive delete outside the project folder](docs/images/guard.png)

Every command the agent wants to run is parsed (pipes, `&&`, `$(…)`, `sudo`, `bash -c`,
PowerShell's `-EncodedCommand` and more) and checked first:

- **block**: `rm -rf /`, `~` or system folders, `mkfs`, `dd` to a disk, fork bombs, formatting or
  wiping disks in PowerShell. Not run.
- **confirm**: recursive deletes outside the project, force-pushing main, `git reset --hard` with
  uncommitted changes, `DROP DATABASE`, reboots. You answer **y** once, **a** for the session,
  **n** no.
- **allow**: everything else, including cleaning `target/` or `node_modules/` inside the project.

`safety = "strict" | "off"`, `safety_allow` and `safety_confirm` tune it. It guards against
accidents; it is not a sandbox, so git and snapshots remain the real safety net.

## Background jobs

Long commands (builds, test suites, servers) run as background jobs. The agent keeps working, and
the result arrives as a message when the job ends, with no polling. F3 shows live output.

## Subagents

![Three subagents reviewing three files of a Godot game in parallel; the main session stays at 3,000 tokens](docs/images/subagents.webp)

The `agent` tool hands a self-contained task to a child agent with a fresh context. Only its final
report comes back, so exploration and long logs stay out of the parent's context. Several run in
parallel, up to the endpoint's `slots`.

## Memory across sessions

When a session ends, the agent writes a short digest of it (what was done, what was learned); Ctrl+C
skips it, and `kisslake history digest --missing` writes any that are missing. Durable facts become
**learnings**, recorded by the agent or proposed from digests for you to accept (`/learnings`).
On the first message of a session, matching learnings and past sessions are offered to the agent.
Point `knowledge_dir` at a private git repo to share memory between machines. Secrets are masked
before anything is saved there or indexed.

## Compaction

When the context nears `compact_at` (default 160K tokens, at most 75% of the model's window), the
model summarizes older steps into fixed sections (goal, state, next steps, decisions, dead ends…).
It keeps your messages and the most recent steps verbatim and continues. `/compact [focus]` runs
it by hand. The full history stays in the session log.

## MCP servers

[MCP](https://modelcontextprotocol.io) servers are used through `kisslake mcp` and the built-in
`mcp` skill, not as permanent tools: no server's tool list sits in the context. Servers go in
`mcp.json` (the Claude Desktop / VS Code format). Each call needs your approval until you trust the
server, and a changed tool definition is shown for approval again.

## Vision and images

![Game art generated on the local image service and checked by the agent: a fish sprite and an underwater lake background](docs/images/imagegen.webp)

With a vision model (`vision = true` in the registry; on llama-server, `--mmproj`), the agent can
`read` images, and you can attach them with `@path`, drag and drop or Alt+V. `kisslake gen image` generates and edits images on a
local image service (FLUX.2 klein 4B by default; any server with the small
[image service API](docs/image-service.md) works); the built-in `image-generation` skill teaches the
agent to use it and to check the result.

## Web search

`kisslake web search | scrape | images` use [serper.dev](https://serper.dev) (`SERPER_API_KEY`;
free queries on signup). It is the only network service kisslake talks to besides your own servers,
and only when you or the agent run it.

## Building from source

Rust stable (edition 2024); no system libraries needed. On Windows, the MSVC toolchain. On
Windows the shell tool uses PowerShell 7 (`winget install Microsoft.PowerShell`).

```sh
cargo install --path . --locked
kisslake --version
```

## Development

```sh
cargo test --workspace
# live tests against your servers (KL_LLAMA_URL, KL_OLLAMA_URL)
cargo test -p ql-core --test live -- --ignored --nocapture
```

Pushing a tag `vX.Y.Z` makes `.github/workflows/release.yml` test, build and publish the Linux
tarball and the Windows zip.

## Disclaimer and license

kisslake is an independent project, not made or endorsed by the makers of the models it runs;
product and model names belong to their owners.

Licensed under the [Apache License, Version 2.0](LICENSE).
