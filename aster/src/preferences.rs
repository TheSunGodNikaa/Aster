use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Preferences {
    pub compact_density: bool,
    pub reduced_motion: bool,
    pub show_tooltips: bool,
    pub split_purchases: bool,
    pub status_bar: bool,
    pub split_sales: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            compact_density: false,
            reduced_motion: false,
            show_tooltips: true,
            split_purchases: true,
            status_bar: true,
            split_sales: true,
        }
    }
}

impl Preferences {
    fn path() -> io::Result<PathBuf> {
        Ok(PathBuf::from(
            std::env::var_os("LOCALAPPDATA")
                .ok_or_else(|| io::Error::other("Missing local app data directory"))?,
        )
        .join(crate::storage::folder())
        .join("preferences.json"))
    }

    pub fn load() -> Self {
        match Self::path()
            .and_then(fs::read)
            .and_then(|bytes| Ok(serde_json::from_slice(&bytes)?))
        {
            Ok(value) => value,
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    crate::logging::log_message("WARN", &format!("Reading preferences: {error}"));
                }
                Self::default()
            }
        }
    }

    pub fn save(&self) -> io::Result<()> {
        let path = Self::path()?;
        fs::create_dir_all(path.parent().unwrap())?;
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(temp, path)
    }
}
