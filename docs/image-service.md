# Image service API

`kisslake gen image` talks to a small HTTP service that runs an image model on your own GPU. Any
server that implements this one endpoint works. Configure it in `config.toml`:

```toml
[endpoints.image]
url = "http://gpu-host:11445"
api_key_env = "KISSLAKE_IMAGE_TOKEN"   # optional: the variable holding a bearer token
```

The model id sent is the registry role `image` (default `flux2-klein-4b`), or `--model`.

## `POST /generate`

Request (JSON):

| Field | Type | Notes |
|---|---|---|
| `model` | string | model id |
| `prompt` | string | |
| `width`, `height` | integer | multiples of 64, 256–2048. Left out for edits without `--size`: the service keeps the first reference image's size |
| `seed` | integer | optional; same seed, prompt and size give the same image |
| `negative_prompt` | string | optional; models that don't support it may ignore it |
| `images_b64` | array of strings | optional, 1–3 base64-encoded reference images: the request is then an edit |

If the token variable is set, the request carries `Authorization: Bearer <token>`.

Response (JSON), HTTP 200:

| Field | Type | Notes |
|---|---|---|
| `image_b64` | string | the image, base64 |
| `mime` | string | `image/png` (default), `image/jpeg` or `image/webp` |
| `model_used` | string | optional |
| `seed_used` | integer | optional |

Errors: any other status with `{"error": "<message>"}`. Status 503 means busy: kisslake tells the
agent to retry later. The client waits up to 300 s for a response.

## Example

```sh
curl -s http://gpu-host:11445/generate -H 'Content-Type: application/json' \
  -d '{"model":"flux2-klein-4b","prompt":"a lighthouse at dusk, watercolor","width":1024,"height":1024}' \
  | jq -r .image_b64 | base64 -d > lighthouse.png
```

The image is saved to the session's artifacts folder, and the command prints its path, size, model
and seed.

## Example setup

The author's image service, behind the [recommended setup](../README.md#requirements):

- **Hardware:** an NVIDIA RTX 3090 (24 GB) that also runs Ollama, in a PC whose other GPU runs
  llama-server. The PC has 62 GB of RAM, shared by both.
- **Software:** a small FastAPI app on [diffusers](https://github.com/huggingface/diffusers), run
  as a systemd service on port 11445. It reads its bearer token from an environment file that only
  the service can read; clients set the same token in the variable named by `api_key_env`.
- **Model:** FLUX.2-klein-4B (Apache-2.0), 4 steps. With the model in VRAM a 1024×1024 image takes
  about 2.5 s, an edit about 5 s; the first image after a pause about 10 s. Next to a large Ollama
  model it falls back to CPU offload and takes 12–16 s. It ignores `negative_prompt`.
- **Sharing the GPU with Ollama:**
  - One generation runs at a time.
  - After 60 s idle the model is unloaded, so Ollama gets the VRAM back.
  - It never evicts Ollama's models. If there isn't enough free VRAM for any placement, it answers
    503 with the free memory, and kisslake tells the agent to try again later.
- **Extra endpoints** (not used by kisslake): `GET /health` (loaded model, idle time, free VRAM) and
  `POST /unload` (free the GPU now).
