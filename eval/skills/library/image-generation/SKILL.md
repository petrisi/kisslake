---
name: image-generation
description: "Generate and edit images on the local image service (FLUX.2 klein) through the kisslake CLI; choose size, seed and prompts."
metadata:
  tags: image, generation, picture, flux, art
---

# Image generation

## Generate
`kisslake gen image "a lighthouse at dusk, watercolor" --size 1024x1024`
## Edit
Pass a reference image: `--image input.png "make the sky stormy"`
## Tips
Be concrete about style, lighting and composition; fix `--seed` to iterate.
