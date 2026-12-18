//! `kisslake gen image`: text-to-image and image editing on a local image service
//! (API in docs/image-service.md).
//! Prints `[artifact] <path>` for the saved file (the UI shows it inline).

use clap::Subcommand;
use std::time::Duration;

#[derive(Subcommand)]
pub enum GenCmd {
    /// Generate an image from a text prompt, or edit images (--image) (local image service; model: registry role "image").
    Image {
        prompt: String,
        /// Image to edit or use as a reference (path); repeat for up to 3. The prompt says what to change.
        #[arg(long = "image")]
        images: Vec<String>,
        /// Width x height in pixels, multiples of 64, e.g. 1024x1024, 1344x768, 768x1344.
        /// Default: 1024x1024, or for edits (--image) the size of the first image.
        #[arg(long)]
        size: Option<String>,
        /// Same seed + prompt + size = same image.
        #[arg(long)]
        seed: Option<u64>,
        /// What to keep out of the picture.
        #[arg(long)]
        negative: Option<String>,
        /// Model on the image service (default: registry role "image").
        #[arg(long)]
        model: Option<String>,
    },
}

/// Message for the agent when the service can't take the job now. Deliberately generic: an
/// actionable hint about other services or hardware here gets acted on (lake's experience).
const BUSY: &str = "image service temporarily unavailable. Retry in a few minutes; an immediate retry will likely fail the same way.";

pub async fn run(cmd: GenCmd, cfg: &crate::config::Config) -> anyhow::Result<()> {
    let GenCmd::Image { prompt, images, size, seed, negative, model } = cmd;
    if images.len() > 3 {
        anyhow::bail!("at most 3 --image files");
    }
    // Edits without --size send no size: the service keeps the reference image's size.
    let size = match (size, images.is_empty()) {
        (Some(s), _) => Some(parse_size(&s)?),
        (None, true) => Some((1024, 1024)),
        (None, false) => None,
    };
    let reg = ql_provider::models::registry();
    let model = model.or_else(|| reg.role("image").map(String::from)).ok_or_else(|| anyhow::anyhow!("no `image` role in the model registry"))?;
    let ep_name = reg.lookup(&model).map(|m| m.endpoint.clone()).unwrap_or_else(|| "image".into());
    let ep = crate::config::endpoints(cfg).get(&ep_name).cloned().ok_or_else(|| anyhow::anyhow!("endpoint `{ep_name}` is not configured"))?;
    // The token is optional: a service on localhost may need none.
    let token = ep.api_key_env.as_deref().and_then(|var| std::env::var(var).ok()).filter(|t| !t.trim().is_empty());

    let mut body = serde_json::json!({ "model": model, "prompt": prompt });
    if let Some((w, h)) = size {
        body["width"] = w.into();
        body["height"] = h.into();
    }
    if let Some(s) = seed {
        body["seed"] = s.into();
    }
    if let Some(n) = negative {
        body["negative_prompt"] = n.into();
    }
    if !images.is_empty() {
        use base64::Engine;
        let mut enc = vec![];
        for p in &images {
            let bytes = std::fs::read(p).map_err(|e| anyhow::anyhow!("--image {p}: {e}"))?;
            enc.push(serde_json::Value::String(base64::engine::general_purpose::STANDARD.encode(bytes)));
        }
        body["images_b64"] = enc.into();
    }
    let client = reqwest::Client::builder().connect_timeout(Duration::from_secs(10)).timeout(Duration::from_secs(300)).build()?;
    let t = std::time::Instant::now();
    let url = format!("{}/generate", ep.url.trim_end_matches('/'));
    let mut req = client.post(&url).json(&body);
    if let Some(t) = &token {
        req = req.bearer_auth(t.trim());
    }
    let resp = req.send().await.map_err(|e| anyhow::anyhow!("image service: {e}"))?;
    let status = resp.status();
    let v: serde_json::Value = resp.json().await.unwrap_or_default();
    if status.as_u16() == 503 {
        anyhow::bail!(BUSY);
    }
    if status.as_u16() == 401 && token.is_none() {
        anyhow::bail!("image service: HTTP 401: set the token in the variable named by api_key_env in [endpoints.image] (default KISSLAKE_IMAGE_TOKEN)");
    }
    if !status.is_success() {
        let msg = v.get("error").and_then(|e| e.as_str()).unwrap_or("request failed");
        anyhow::bail!("image service: HTTP {}: {msg}", status.as_u16());
    }
    let b64 = v.get("image_b64").and_then(|x| x.as_str()).ok_or_else(|| anyhow::anyhow!("image service: no image in the response"))?;
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| anyhow::anyhow!("image service: bad image data: {e}"))?;
    let ext = match v.get("mime").and_then(|x| x.as_str()) {
        Some("image/jpeg") => "jpg",
        Some("image/webp") => "webp",
        _ => "png",
    };
    let path = crate::artifacts::write_new(&crate::artifacts::artifacts_dir(), &crate::artifacts::stem(&prompt), ext, &bytes)?;
    println!("[artifact] {}", path.display());
    let used = v.get("model_used").and_then(|x| x.as_str()).unwrap_or(&model);
    let seed_used = v.get("seed_used").map(|s| format!(", seed {s}")).unwrap_or_default();
    let dims = image::image_dimensions(&path).map(|(w, h)| format!("{w}x{h}")).unwrap_or_else(|_| "?".into());
    println!("1 image ({dims}) from {used} in {:.1?}{seed_used}", t.elapsed());
    Ok(())
}

fn parse_size(s: &str) -> anyhow::Result<(u32, u32)> {
    let (w, h) = s.split_once(['x', 'X', '*']).ok_or_else(|| anyhow::anyhow!("--size must look like 1024x1024"))?;
    let (w, h): (u32, u32) = (w.trim().parse()?, h.trim().parse()?);
    if !(256..=2048).contains(&w) || !(256..=2048).contains(&h) || w % 64 != 0 || h % 64 != 0 {
        anyhow::bail!("--size: width and height must be multiples of 64 between 256 and 2048");
    }
    Ok((w, h))
}

#[cfg(test)]
mod tests {
    #[test]
    fn sizes() {
        assert_eq!(super::parse_size("1024x1024").unwrap(), (1024, 1024));
        assert_eq!(super::parse_size("1344*768").unwrap(), (1344, 768));
        assert!(super::parse_size("1000x1000").is_err());
        assert!(super::parse_size("big").is_err());
    }
}
