---
name: image-generation
description: Generate images from a text prompt with the local image service (FLUX.1-schnell) via the kisslake CLI, then look at the result. Use when the user wants a picture, illustration, icon, mockup, wallpaper or concept art.
metadata:
  tags: image, picture, illustration, generate, art, flux, icon, wallpaper, design
---

# Image generation

```sh
kisslake gen image "<prompt>" [--size 1024x1024] [--seed 42] [--negative "<what to avoid>"]
```

- Prints `[artifact] <path>` for the saved PNG; the user sees it inline.
- Takes 30-60 s per image (measured 2026-12-11). Use a shell timeout of 300 s, and tell the user
  it is working when you start it.
- One image per call. For variations, run it again with another `--seed`.
- Sizes are multiples of 64 between 256 and 2048: `1024x1024` (default), `1344x768`
  (landscape), `768x1344` (portrait).
- Text-to-image only: it cannot edit an existing image.

## Writing prompts

Describe the subject, setting, composition, style (photo, watercolor, flat vector, 3D render),
lighting and mood, in plain sentences. The model renders short text poorly; keep words out of
the image unless the user asks.

## Check the result

Look at the image before reporting: `read <path>` shows it to you. If it misses the brief, adjust
the prompt (or `--seed`) and generate again. Copy the final file where the user wants it; the
artifacts folder is per session.

If the command says the service is unavailable, tell the user and stop. Don't work around it.
