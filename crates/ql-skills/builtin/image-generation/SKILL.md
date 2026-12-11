---
name: image-generation
description: Generate or edit images with the local image service (FLUX.2 klein) via the kisslake CLI, then look at the result. Use when the user wants a picture, illustration, icon, mockup, wallpaper or concept art, or wants an existing image changed.
metadata:
  tags: image, picture, illustration, generate, edit, art, flux, icon, wallpaper, design
---

# Image generation

```sh
kisslake gen image "<prompt>" [--size 1024x1024] [--seed 42] [--negative "<what to avoid>"]
kisslake gen image "<what to change>" --image input.png     # edit; up to 3 --image (references)
```

- Prints `[artifact] <path>` for the saved PNG; the user sees it inline.
- Usually a few seconds; the first image after a pause can take up to a minute while the model
  loads. Use a shell timeout of 300 s.
- One image per call. For variations, run it again with another `--seed`.
- Sizes are multiples of 64 between 256 and 2048: `1024x1024` (default), `1344x768`
  (landscape), `768x1344` (portrait).
- Edits keep the input image's size unless you pass `--size`.
- Edit prompts: name exactly which thing changes and what stays, e.g. "replace the mouse on the
  floor with a red squirrel, keep the cat the same". A loose "change the mouse to a squirrel"
  can change the wrong subject. Edit from the best earlier image, not from a failed attempt.

## Writing prompts

Describe the subject, setting, composition, style (photo, watercolor, flat vector, 3D render),
lighting and mood, in plain sentences. Put exact words to render in quotes; keep other text out
of the image unless the user asks.

## Check the result

Look at the image before reporting: `read <path>` shows it to you. If it misses the brief, adjust
the prompt (or `--seed`) and generate again. Copy the final file where the user wants it; the
artifacts folder is per session.

If the command says the service is unavailable, tell the user and stop. Don't work around it.
