//! Embeddings for skill and history search (hybrid: dense-led fusion with BM25), served by the
//! registry's `embed` role model.

use ql_embed::Embedder;
use ql_search::hybrid::VectorIndex;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct EmbedConfig {
    /// Embedding model id on the server.
    pub model: String,
    /// OpenAI-compatible base URL of the server (ending in `/v1`).
    pub url: String,
    /// Cosine similarity needed for turn-start skill hints.
    pub skill_hint_similarity: f32,
    /// Cosine similarity needed for session-start history hints.
    pub history_hint_similarity: f32,
}

/// Fusion weight of the keyword ranking relative to the dense ranking (chosen by `kisslake eval`).
pub const KEYWORD_WEIGHT: f32 = 0.5;

pub fn load(cfg: &EmbedConfig, _notice: impl FnMut(String)) -> Result<Arc<Embedder>, String> {
    Embedder::connect(&cfg.url, &cfg.model).map(Arc::new)
}

pub fn skill_vectors(lib: &ql_skills::Library, emb: &Embedder) -> Result<VectorIndex, String> {
    let chunks = lib.chunks();
    let texts: Vec<&str> = chunks.iter().map(|(_, t)| t.as_str()).collect();
    let vecs = ql_embed::embed_cached(emb, &texts)?;
    let mut vi = VectorIndex::new(emb.dim);
    for ((p, t), v) in chunks.iter().zip(vecs) {
        vi.push(p, t, &v);
    }
    Ok(vi)
}

pub fn attach_memory(mem: &mut ql_memory::Memory, emb: &Embedder) -> Result<usize, String> {
    let chunks = mem.semantic_chunks();
    let texts: Vec<&str> = chunks.iter().map(|c| c.text.as_str()).collect();
    let vecs = ql_embed::embed_cached(emb, &texts)?;
    let n = chunks.len();
    mem.attach_vectors(&chunks, &vecs.into_iter().map(Some).collect::<Vec<_>>(), emb.dim);
    Ok(n)
}

pub fn query_vec(emb: &Embedder, q: &str) -> Option<Vec<f32>> {
    emb.embed(&[q]).ok().and_then(|mut v| v.pop())
}

/// An already-loaded embedder handed to subagents (avoids loading the model twice).
#[derive(Clone)]
pub struct Shared(pub Arc<Embedder>);

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Embedder({})", self.0.name)
    }
}
