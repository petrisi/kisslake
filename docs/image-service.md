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
