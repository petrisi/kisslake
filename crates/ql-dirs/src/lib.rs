//! Base folders for kisslake's config, data and cache. Callers append `kisslake/...`.
//!
//! `KISSLAKE_HOME` moves all three under one folder (`config/`, `data/`, `cache/`), for tests and
//! portable setups. The platform lookups can't be redirected by environment on Windows.

use std::path::PathBuf;

fn home(sub: &str) -> Option<PathBuf> {
    std::env::var_os("KISSLAKE_HOME").filter(|v| !v.is_empty()).map(|h| PathBuf::from(h).join(sub))
}

pub fn config_dir() -> Option<PathBuf> {
    home("config").or_else(dirs::config_dir)
}

pub fn data_local_dir() -> Option<PathBuf> {
    home("data").or_else(dirs::data_local_dir)
}

pub fn cache_dir() -> Option<PathBuf> {
    home("cache").or_else(dirs::cache_dir)
}
