---
name: kisslake-config
description: Inspect and change kisslake's own configuration - model servers (endpoints), default model, reasoning effort, compaction thresholds, shell, skill library paths, model registry and role choices. Use when the user wants kisslake to behave differently, add or adjust a model, or check its setup.
metadata:
  tags: kisslake, config, settings, models, registry, roles, endpoints, ollama, llama-server, compaction
  pinned: "true"
---

# Configuring kisslake

## Files

| File | Purpose |
|---|---|
| `<config dir>/config.toml` | main settings (create a commented sample with `kisslake config`) |
| `<config dir>/models.toml` | model registry overrides and additions (wins over the built-in registry) |
| `<config dir>/skills/` | default user skill library |

`<config dir>` is `~/.config/kisslake` on Linux and `%APPDATA%\kisslake` on Windows.
`kisslake config` prints the config path. Changes apply to new sessions (restart kisslake).

## config.toml keys

```toml
model = "inkling-2-mini"          # default model (else registry role "main")
effort = "medium"            # reasoning effort, sent only if the model supports it
shell = "bash"               # bash | pwsh
sessions_dir = "/path"       # session logs
compact_at = 160000          # auto-compaction threshold (tokens)
keep_recent_tokens = 20000   # recent context kept verbatim after compaction
skill_dirs = ["~/src/my-skills"]   # extra user skill libraries
skill_hints = true           # suggest matching skills when a turn starts

[endpoints.llama]            # OpenAI-compatible model servers; models name one by `endpoint`
url = "http://host:8080/v1"
slots = 1                    # requests in flight at once (llama-server --parallel)

[endpoints.ollama]
url = "http://host:11434/v1"
slots = 1
```

Unknown keys are rejected, so check spelling after editing. Edit with the `edit` tool; keep
comments intact.

## Model registry

`kisslake models` prints the effective registry (built-in < `models.toml`) and roles.
Entries in `models.toml` merge field by field with the built-in entry of the same `id`:

```toml
[[model]]
id = "inkling-2-mini"
context = 131072           # changes one field of the built-in entry

[[model]]
id = "gemma4-26b-high-ctx:latest"   # adds a model; for Ollama the id is the model tag
endpoint = "ollama"
vision = true
context = 245760           # Ollama: the num_ctx baked into the model (not settable per request)
thinking = "toggle"        # toggle | always | none
efforts = ["low", "medium", "high"]

[roles]
subagent = "gemma4-26b-high-ctx:latest"
```

`compact`, `subagent` and `digest` use the main model unless set. Other roles: `main` (`model` in
`config.toml` wins), `embed`, `image` (`kisslake gen image`;
endpoint `image` is an image service, token in the variable named by `api_key_env`, default `KISSLAKE_IMAGE_TOKEN`).
List what Ollama has with `curl <ollama url without /v1>/api/tags`.

## Verifying changes

```sh
kisslake models                    # registry and roles parse and look right
kisslake doctor                    # endpoints and a quick request to the default model
kisslake doctor --probe --models some-model   # streaming, reasoning, tools, effort
```
