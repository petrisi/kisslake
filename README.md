# kisslake

A terminal agent for coding and system maintenance that runs **only on local models**: a
primary model on llama-server and supporting models on Ollama. A fork of
[qwenlake](https://github.com/petrisi/qwenlake), kept small: six built-in tools (`shell`, `read`,
`edit`, `write`, `skill`, `agent`), short prompts, and everything else as skills and CLI commands.

## Quick start

```sh
cargo build --release              # binary: target/release/kisslake
kisslake config                    # writes a commented sample config and prints its path
```

Point the endpoints at your servers in `config.toml`:

```toml
[endpoints.llama]
url = "http://gpu-host:8080/v1"
slots = 1                          # llama-server --parallel

[endpoints.ollama]
url = "http://gpu-host:11434/v1"
slots = 1
```

Then:

```sh
kisslake models                    # registry, endpoints and roles
kisslake doctor                    # endpoints and a quick request to the default model
kisslake skill sync                # skill pack (kisslake-skills; set skill_packs in config.toml)
kisslake web search "query"        # web search (serper.dev, key in SERPER_API_KEY)
kisslake                           # start a session in the current folder
kisslake --mock                    # scripted offline model, no server needed
```

## Models

The built-in registry (`crates/ql-provider/registry.toml`) maps roles to models:

| Role | Model | Endpoint |
|---|---|---|
| main, compact, subagent (with vision) | `qwen3.8-27b` | llama |
| digest, utility | `qwen3.5-9b-mid-ctx:latest` | ollama |
| embed | `bge-m3:latest` | ollama |
| image (`kisslake gen image [--image]`) | `flux2-klein-4b` | image (lake-image-service; key in `IMAGE_SERVICE_TOKEN`) |

Override or add models in `<config dir>/models.toml` (same schema; entries merge by `id`). For
Ollama, use a model whose context size (`num_ctx`) is baked in: the OpenAI-compatible API cannot
set it per request.

## Building

`cargo build --release` on Windows or Linux. On claudebuntu, every push to the `claudebuntu` remote
runs the tests and a Linux release build (`ci/claudebuntu.sh`):

```sh
git push claudebuntu main
ssh root@claudebuntu cat /srv/salvage/build/kisslake/status     # last result
# binary: /srv/salvage/exports/kisslake/latest/kisslake-x86_64-linux (+ .sha256)
```

## More

Inherited features (skills, safeguard, background jobs, subagents, memory, compaction, MCP) work
as in qwenlake; see its README. kisslake's differences and open questions:
[docs/DESIGN.md](docs/DESIGN.md).

## License

Apache-2.0 (see LICENSE).
