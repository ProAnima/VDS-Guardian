//! The language picked in the installer (brand rule `inst-handoff`). ProAnima Setup leaves
//! `setup-choice.json` beside the app only when the person changed the language there; the
//! app takes each choice once, by its `written_at`, and remembers it as `setup.handoff`.

use crate::app_settings::SettingsStore;
use serde::Deserialize;
use std::{fs, path::Path};

const FILE: &str = "setup-choice.json";
/// The file holds two short fields; anything larger is not the installer's.
const MAX_BYTES: u64 = 4096;
/// The app's languages, as the installer writes them.
const LANGUAGES: [&str; 11] = [
    "en", "ru", "de", "fr", "es", "pt-BR", "zh-Hans", "ja", "ko", "hi", "ar",
];

#[derive(Deserialize)]
struct Choice {
    language: String,
    written_at: u64,
}

fn read(dir: &Path) -> Option<Choice> {
    let path = dir.join(FILE);
    let meta = fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    let choice: Choice = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    LANGUAGES
        .contains(&choice.language.as_str())
        .then_some(choice)
}

/// The language to switch to, or nothing when there is no new choice. The choice is
/// recorded before it is returned: one that cannot be recorded is not applied, so it never
/// overrides a later change in the settings.
pub fn take(store: &SettingsStore, dir: &Path) -> Option<String> {
    let choice = read(dir)?;
    if store.get().setup_handoff == Some(choice.written_at) {
        return None;
    }
    store
        .update(|settings| settings.setup_handoff = Some(choice.written_at))
        .ok()?;
    Some(choice.language)
}

/// The language taken at startup, given to the window for the whole run: however often the
/// window asks, the choice is taken from the file once.
pub struct SetupLanguage(pub Option<String>);

impl SetupLanguage {
    pub fn take(store: &SettingsStore) -> Self {
        let dir = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf));
        Self(dir.and_then(|dir| take(store, &dir)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_is_taken_once_and_a_new_one_again() -> Result<(), Box<dyn std::error::Error>> {
        let app = tempfile::tempdir()?;
        let config = tempfile::tempdir()?;
        let store = SettingsStore::open(config.path());
        assert_eq!(take(&store, app.path()), None);

        fs::write(
            app.path().join(FILE),
            r#"{"language":"pt-BR","written_at":1766200000}"#,
        )?;
        assert_eq!(take(&store, app.path()).as_deref(), Some("pt-BR"));
        assert_eq!(take(&store, app.path()), None);
        assert_eq!(
            SettingsStore::open(config.path()).get().setup_handoff,
            Some(1_766_200_000)
        );

        fs::write(
            app.path().join(FILE),
            r#"{"language":"ar","written_at":1766300000}"#,
        )?;
        assert_eq!(take(&store, app.path()).as_deref(), Some("ar"));
        Ok(())
    }

    #[test]
    fn anything_else_is_ignored() -> Result<(), Box<dyn std::error::Error>> {
        let app = tempfile::tempdir()?;
        let config = tempfile::tempdir()?;
        let store = SettingsStore::open(config.path());
        for text in [
            r#"{"language":"xx","written_at":1}"#.to_owned(),
            r#"{"language":"ru"}"#.to_owned(),
            "not json".to_owned(),
            format!(
                r#"{{"language":"ru","written_at":1,"pad":"{}"}}"#,
                "x".repeat(5000)
            ),
        ] {
            fs::write(app.path().join(FILE), text)?;
            assert_eq!(take(&store, app.path()), None);
        }
        assert_eq!(store.get().setup_handoff, None);
        Ok(())
    }
}
