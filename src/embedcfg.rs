//! CLI-side embedding helpers.

use ql_core::embeddings::{self, EmbedConfig};
use ql_embed::Embedder;
use std::sync::Arc;

/// The registry's `embed` role model and its endpoint URL; None when embeddings are off.
pub fn config(cfg: &crate::config::Config) -> Option<EmbedConfig> {
    if !cfg.embeddings.unwrap_or(true) {
        return None;
    }
    let reg = ql_provider::models::registry();
    let model = reg.role("embed")?.to_string();
    let endpoint = reg.lookup(&model).map(|m| m.endpoint.clone()).unwrap_or_else(|| "ollama".into());
    let url = crate::config::endpoints(cfg).get(&endpoint)?.url.clone();
    Some(EmbedConfig {
        model,
        url,
        skill_hint_similarity: cfg.skill_hint_min_similarity.unwrap_or(ql_core::hints::HintConfig::default().min_similarity),
        history_hint_similarity: cfg.history_hint_min_similarity.unwrap_or(ql_core::HISTORY_HINT_SIMILARITY),
    })
}

/// Connect to the configured embedder; None (keyword search) when it is off or unreachable.
pub fn installed(cfg: &crate::config::Config) -> Option<Arc<Embedder>> {
    embeddings::load(&config(cfg)?, |_| {}).ok()
}

pub fn vectors(emb: &Embedder, chunks: &[(String, String)]) -> anyhow::Result<ql_search::hybrid::VectorIndex> {
    let texts: Vec<&str> = chunks.iter().map(|(_, t)| t.as_str()).collect();
    let vecs = ql_embed::embed_cached(emb, &texts).map_err(|e| anyhow::anyhow!(e))?;
    let mut vi = ql_search::hybrid::VectorIndex::new(emb.dim);
    for ((p, t), v) in chunks.iter().zip(vecs) {
        vi.push(p, t, &v);
    }
    Ok(vi)
}
