//! Routes each request to the endpoint that serves its model (registry `endpoint`).

use crate::{ChatRequest, Provider, ProviderError, StreamEvent};
use std::collections::BTreeMap;
use std::sync::Arc;
use tokio::sync::mpsc;

pub struct Router {
    endpoints: BTreeMap<String, Arc<dyn Provider>>,
    /// Endpoint for models the registry does not know.
    default: String,
}

impl Router {
    pub fn new(endpoints: BTreeMap<String, Arc<dyn Provider>>, default: impl Into<String>) -> Self {
        Self { endpoints, default: default.into() }
    }

    fn endpoint_for(&self, model: &str) -> &str {
        crate::models::lookup(model).map(|m| m.endpoint.as_str()).unwrap_or(&self.default)
    }
}

impl Provider for Router {
    fn name(&self) -> &str {
        "local"
    }

    fn stream_chat(&self, req: ChatRequest) -> mpsc::Receiver<Result<StreamEvent, ProviderError>> {
        let ep = self.endpoint_for(&req.model);
        match self.endpoints.get(ep) {
            Some(p) => p.stream_chat(req),
            None => {
                let (tx, rx) = mpsc::channel(1);
                let msg = format!("model {} uses endpoint '{ep}', which is not configured", req.model);
                let _ = tx.try_send(Err(ProviderError::Config(msg)));
                rx
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockProvider;

    #[tokio::test]
    async fn unknown_endpoint_is_a_config_error() {
        let r = Router::new(BTreeMap::new(), "llama");
        let req = ChatRequest { model: "x".into(), messages: vec![], tools: vec![], extra: Default::default(), replay_reasoning: false };
        let mut rx = r.stream_chat(req);
        assert!(matches!(rx.recv().await, Some(Err(ProviderError::Config(_)))));
    }

    #[tokio::test]
    async fn routes_by_registry_endpoint() {
        let mut eps: BTreeMap<String, Arc<dyn Provider>> = BTreeMap::new();
        eps.insert("ollama".into(), Arc::new(MockProvider::default()));
        let r = Router::new(eps, "llama");
        assert_eq!(r.endpoint_for("qwen3-vl-8b-mid-ctx:latest"), "ollama");
        assert_eq!(r.endpoint_for("unknown-model"), "llama");
    }
}
