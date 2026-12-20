//! The package id became the studio's `net.proanima.vdsguardian` before the first release
//! (`about-id`). Folders an earlier build left under the old id move to the new one once, at start,
//! before the window or any command opens them; nothing is merged or overwritten.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// The id the desktop is built with; `tauri.conf.json` and `guardian-mcp` name the same folder.
pub const IDENTIFIER: &str = "net.proanima.vdsguardian";
const OLD_IDENTIFIER: &str = "studio.proanima.vdsguardian";

/// Moves the old configuration and local data folders, where they exist and the new ones do not.
/// A failure leaves both in place; the app then starts with an empty new folder.
pub fn move_old_folders() {
    for base in bases() {
        let _ = move_folder(&base);
    }
}

/// Where the app keeps its folders: configuration (servers, storages, settings) and local data
/// (the webview's storage), as Tauri resolves them.
fn bases() -> Vec<PathBuf> {
    let absolute = |dir: PathBuf| dir.is_absolute().then_some(dir);
    let variable = |name: &str| std::env::var_os(name).map(PathBuf::from).and_then(absolute);
    if cfg!(windows) {
        ["APPDATA", "LOCALAPPDATA"]
            .into_iter()
            .filter_map(variable)
            .collect()
    } else {
        let home = variable("HOME");
        [
            variable("XDG_CONFIG_HOME").or_else(|| home.as_ref().map(|home| home.join(".config"))),
            variable("XDG_DATA_HOME")
                .or_else(|| home.as_ref().map(|home| home.join(".local").join("share"))),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// True when the old folder was moved to the new name.
fn move_folder(base: &Path) -> std::io::Result<bool> {
    let old = base.join(OLD_IDENTIFIER);
    let new = base.join(IDENTIFIER);
    let old_is_folder = fs::symlink_metadata(&old).is_ok_and(|metadata| metadata.is_dir());
    if !old_is_folder || fs::symlink_metadata(&new).is_ok() {
        return Ok(false);
    }
    fs::rename(&old, &new)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_folder_moves_once_and_never_over_a_new_one() -> Result<(), Box<dyn std::error::Error>>
    {
        let base = tempfile::tempdir()?;
        assert!(!move_folder(base.path())?);
        fs::create_dir_all(base.path().join(OLD_IDENTIFIER).join("profiles"))?;
        fs::write(base.path().join(OLD_IDENTIFIER).join("settings.json"), "{}")?;
        assert!(move_folder(base.path())?);
        assert!(base.path().join(IDENTIFIER).join("profiles").is_dir());
        assert!(base.path().join(IDENTIFIER).join("settings.json").is_file());
        assert!(!base.path().join(OLD_IDENTIFIER).exists());
        fs::create_dir(base.path().join(OLD_IDENTIFIER))?;
        assert!(!move_folder(base.path())?);
        assert!(base.path().join(OLD_IDENTIFIER).is_dir());
        Ok(())
    }

    #[test]
    fn the_built_app_uses_the_same_id() -> Result<(), Box<dyn std::error::Error>> {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json"))?;
        assert_eq!(config["identifier"], IDENTIFIER);
        Ok(())
    }
}
