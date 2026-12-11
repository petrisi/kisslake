//! Embeddings from a model server (Ollama or any OpenAI-compatible `/v1/embeddings`), plus a
//! content-hash cache. Synchronous on purpose: callers run it from both blocking and async code.

pub mod cache;

use std::time::Duration;

pub type Result<T> = std::result::Result<T, String>;

pub struct Embedder {
    /// Model id on the server (also the cache key).
    pub name: String,
    pub dim: usize,
    url: String,
    agent: ureq::Agent,
}

impl std::fmt::Debug for Embedder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Embedder({} @ {})", self.name, self.url)
    }
}

impl Embedder {
    /// Connect to `base_url` (ending in `/v1`) and learn the vector size with one request.
    pub fn connect(base_url: &str, model: &str) -> Result<Self> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(5)))
            // First use may load the model into the server.
            .timeout_global(Some(Duration::from_secs(120)))
            .build()
            .into();
        let mut e = Self { name: model.to_string(), dim: 0, url: format!("{}/embeddings", base_url.trim_end_matches('/')), agent };
        e.dim = e.embed(&["dimension probe"])?.first().map(Vec::len).filter(|d| *d > 0).ok_or("server returned an empty embedding")?;
        Ok(e)
    }

    /// Embed texts (L2-normalized), in batches of 32.
    pub fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        let mut out = Vec::with_capacity(texts.len());
        for chunk in texts.chunks(32) {
            let body = serde_json::json!({ "model": self.name, "input": chunk });
            let mut resp = self.agent.post(&self.url).send_json(&body).map_err(|e| format!("{}: {e}", self.url))?;
            let v: serde_json::Value = resp.body_mut().read_json().map_err(|e| format!("{}: {e}", self.url))?;
            out.extend(parse(&v, chunk.len())?);
        }
        Ok(out)
    }
}

/// Vectors from an OpenAI-style response (`data[].embedding`, ordered by `index`).
fn parse(v: &serde_json::Value, expect: usize) -> Result<Vec<Vec<f32>>> {
    let mut data: Vec<&serde_json::Value> = v.get("data").and_then(|d| d.as_array()).ok_or_else(|| format!("unexpected response: {v}"))?.iter().collect();
    data.sort_by_key(|d| d.get("index").and_then(|i| i.as_u64()).unwrap_or(0));
    let vecs: Vec<Vec<f32>> = data
        .iter()
        .map(|d| {
            let mut e: Vec<f32> = d.get("embedding").and_then(|e| e.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect()).unwrap_or_default();
            normalize(&mut e);
            e
        })
        .collect();
    if vecs.len() != expect {
        return Err(format!("asked for {expect} embeddings, got {}", vecs.len()));
    }
    Ok(vecs)
}

fn normalize(v: &mut [f32]) {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    v.iter_mut().for_each(|x| *x /= n);
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Embed texts, reusing (and extending) the on-disk cache for this model.
pub fn embed_cached(emb: &Embedder, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
    let mut cache = cache::EmbeddingCache::open(&emb.name, emb.dim);
    let keys: Vec<u64> = texts.iter().map(|t| cache::key(&emb.name, t)).collect();
    let missing: Vec<usize> = (0..texts.len()).filter(|&i| cache.get(keys[i]).is_none()).collect();
    for batch in missing.chunks(32) {
        let b: Vec<&str> = batch.iter().map(|&i| texts[i]).collect();
        for (&i, v) in batch.iter().zip(emb.embed(&b)?) {
            cache.insert(keys[i], v);
        }
        let _ = cache.flush(); // keep progress if interrupted
    }
    Ok(keys.iter().map(|k| cache.get(*k).cloned().unwrap_or_default()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_in_index_order_and_normalizes() {
        let v = serde_json::json!({"data": [
            {"index": 1, "embedding": [0.0, 2.0]},
            {"index": 0, "embedding": [3.0, 4.0]}
        ]});
        let out = parse(&v, 2).unwrap();
        assert_eq!(out[0], vec![0.6, 0.8]);
        assert_eq!(out[1], vec![0.0, 1.0]);
        assert!(parse(&v, 3).is_err());
        assert!(parse(&serde_json::json!({"error": "x"}), 1).is_err());
    }
}
