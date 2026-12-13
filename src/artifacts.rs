//! Files produced by commands (web scrapes, images): where they go and how they are named.

use std::path::{Path, PathBuf};

/// Where generated files go: `KISSLAKE_ARTIFACTS` (set per session by kisslake), else a dated CLI folder.
pub fn artifacts_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("KISSLAKE_ARTIFACTS") {
        return PathBuf::from(d);
    }
    ql_dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("kisslake")
        .join("artifacts")
        .join(format!("cli-{}", chrono::Local::now().format("%Y%m%d")))
}

/// File stem from a prompt: `20261211-1432-lighthouse-at-dusk`.
pub fn stem(prompt: &str) -> String {
    let mut slug = String::new();
    for c in prompt.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
        if slug.len() >= 40 {
            break;
        }
    }
    format!("{}-{}", chrono::Local::now().format("%Y%m%d-%H%M%S"), slug.trim_end_matches('-'))
}

/// Write `bytes` to a NEW file `dir/<stem>.<ext>`, or `<stem>-2.<ext>`, `-3`, … if that name is
/// taken: never overwrites, so parallel runs with the same name each keep their file.
pub fn write_new(dir: &Path, stem: &str, ext: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    for n in 1..10_000 {
        let name = if n == 1 { format!("{stem}.{ext}") } else { format!("{stem}-{n}.{ext}") };
        let path = dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                f.write_all(bytes)?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other(format!("no free file name for {stem}.{ext} in {}", dir.display())))
}
