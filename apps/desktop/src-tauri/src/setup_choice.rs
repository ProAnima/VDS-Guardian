//! What the person chose in the installer's window (brand rules `inst-handoff` and
//! `inst-statistics`): the language, when they changed it there, and the answer about usage
//! statistics. ProAnima Setup leaves both in `setup-choice.json` beside the app; the app takes
//! each file once, by its `written_at`, and remembers it as `setup.handoff`. The studio's shared
//! core (`client/`) reads and checks the file.

use crate::app_settings::SettingsStore;
use proanima_client::SetupChoice;
use std::path::Path;

/// The app's languages, as the installer writes them.
const LANGUAGES: [&str; 11] = [
    "en", "ru", "de", "fr", "es", "pt-BR", "zh-Hans", "ja", "ko", "hi", "ar",
];

/// Takes a new choice: the answer about statistics goes into the settings, the language to
/// switch to is returned. The choice is recorded before it is returned: one that cannot be
/// recorded is not applied, so it never overrides a later change in the settings.
pub fn take(store: &SettingsStore, dir: &Path) -> Option<String> {
    let choice = SetupChoice::read(dir, store.get().setup_handoff)?;
    store
        .update(|settings| {
            settings.setup_handoff = Some(choice.written_at);
            settings.take_setup_statistics(choice.statistics, choice.written_at);
        })
        .ok()?;
    choice
        .language
        .filter(|language| LANGUAGES.contains(&language.as_str()))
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
    use std::fs;

    const FILE: &str = "setup-choice.json";
    const WRITTEN_AT: u64 = 1_798_500_000;
    const DATE: &str = "2026-12-28T23:20:00Z";
    type Checked = Result<(), Box<dyn std::error::Error>>;

    /// Whether statistics are on, and when the person answered: with no date the tour asks.
    fn answer(store: &SettingsStore) -> (bool, Option<String>) {
        let settings = store.get();
        (settings.statistics_on(), settings.statistics_asked)
    }

    #[test]
    fn a_choice_is_taken_once_and_a_new_one_again() -> Checked {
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
        assert_eq!(answer(&store), (false, None), "no answer: the app asks");

        fs::write(
            app.path().join(FILE),
            r#"{"language":"ar","written_at":1766300000}"#,
        )?;
        assert_eq!(take(&store, app.path()).as_deref(), Some("ar"));
        Ok(())
    }

    #[test]
    fn a_tick_left_on_is_the_yes_and_nothing_is_asked() -> Checked {
        let app = tempfile::tempdir()?;
        let config = tempfile::tempdir()?;
        let store = SettingsStore::open(config.path());
        // The language was not changed: the file holds the answer alone.
        fs::write(
            app.path().join(FILE),
            format!(r#"{{"statistics": true, "written_at": {WRITTEN_AT}}}"#),
        )?;
        assert_eq!(take(&store, app.path()), None);
        let kept = SettingsStore::open(config.path());
        assert_eq!(answer(&kept), (true, Some(DATE.to_owned())));
        assert!(kept.get().install_id.is_some(), "an id to send under");

        // Turned off in the settings: the same file does not turn it on again.
        kept.update(|settings| settings.statistics_enabled = false)?;
        assert_eq!(take(&kept, app.path()), None);
        assert_eq!(answer(&kept), (false, Some(DATE.to_owned())));
        Ok(())
    }

    #[test]
    fn a_tick_taken_off_sends_nothing_and_the_app_may_ask() -> Checked {
        let app = tempfile::tempdir()?;
        let config = tempfile::tempdir()?;
        let store = SettingsStore::open(config.path());
        fs::write(
            app.path().join(FILE),
            format!(r#"{{"language": "de", "statistics": false, "written_at": {WRITTEN_AT}}}"#),
        )?;
        assert_eq!(take(&store, app.path()).as_deref(), Some("de"));
        assert_eq!(answer(&store), (false, None));
        assert_eq!(store.previous_install_id(), None);

        // An earlier yes is turned off, under a new install id; the window shows the old one.
        let config = tempfile::tempdir()?;
        let agreed = SettingsStore::open(config.path());
        let before = agreed.update(|settings| {
            settings.statistics_enabled = true;
            settings.statistics_asked = Some("2026-12-17T10:00:00Z".to_owned());
            settings.install_id();
        })?;
        take(&agreed, app.path());
        assert_eq!(
            answer(&agreed),
            (false, Some("2026-12-17T10:00:00Z".to_owned()))
        );
        assert_ne!(agreed.get().install_id, before.install_id);
        assert_eq!(agreed.previous_install_id(), before.install_id);
        Ok(())
    }

    #[test]
    fn an_earlier_no_stays_a_no() -> Checked {
        let app = tempfile::tempdir()?;
        let config = tempfile::tempdir()?;
        let store = SettingsStore::open(config.path());
        let refused = Some("2026-12-17T10:00:00Z".to_owned());
        store.update(|settings| settings.statistics_asked.clone_from(&refused))?;
        fs::write(
            app.path().join(FILE),
            format!(r#"{{"statistics": true, "written_at": {WRITTEN_AT}}}"#),
        )?;
        take(&store, app.path());
        assert_eq!(answer(&store), (false, refused));
        assert_eq!(store.get().setup_handoff, Some(WRITTEN_AT));
        Ok(())
    }

    #[test]
    fn anything_else_is_ignored() -> Checked {
        let app = tempfile::tempdir()?;
        let config = tempfile::tempdir()?;
        let store = SettingsStore::open(config.path());
        for text in [
            r#"{"language":"ru"}"#.to_owned(),
            r#"{"statistics":true}"#.to_owned(),
            "not json".to_owned(),
            format!(
                r#"{{"language":"ru","statistics":true,"written_at":1,"pad":"{}"}}"#,
                "x".repeat(5000)
            ),
        ] {
            fs::write(app.path().join(FILE), text)?;
            assert_eq!(take(&store, app.path()), None);
        }
        assert_eq!(store.get().setup_handoff, None);

        // A language the app does not have is passed over; the file is the installer's.
        fs::write(app.path().join(FILE), r#"{"language":"xx","written_at":1}"#)?;
        assert_eq!(take(&store, app.path()), None);
        assert_eq!(store.get().setup_handoff, Some(1));
        assert_eq!(answer(&store), (false, None));
        Ok(())
    }
}
