use std::path::PathBuf;

pub(crate) fn test_shop() -> bool {
    static TEST: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TEST.get_or_init(|| std::env::args_os().skip(1).any(|a| a == "--test-shop"))
}

pub(crate) fn folder() -> &'static str {
    if test_shop() { "Aster-Test" } else { "Aster" }
}

pub(crate) fn title(text: &str) -> String {
    if test_shop() {
        format!("[TEST SHOP] {text}")
    } else {
        text.into()
    }
}

/// User documents must survive an upgrade, a change of working directory or uninstall.
pub(crate) fn documents() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("Windows Local AppData is unavailable.")?;
    Ok(base.join(crate::storage::folder()).join("documents"))
}
