//! What the person chose in the installer's window (`inst-handoff`, `inst-statistics`).
//!
//! ProAnima Setup leaves `setup-choice.json` beside the program. The product takes each file once,
//! at its start: before the first screen, so that it does not ask what was answered already, and
//! before the first [`Statistics::beat`](crate::Statistics::beat).

use std::fs;
use std::io::Read;
use std::path::Path;

use serde_json::Value;

const FILE: &str = "setup-choice.json";
/// The file holds a few short fields: anything larger is not the installer's.
const MAX_BYTES: u64 = 4096;

/// The fields that were there and made sense. An unknown language or palette is the product's to
/// refuse: only it knows its own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SetupChoice {
    /// A code of the brand's languages, when the person changed the language.
    pub language: Option<String>,
    /// A palette of the brand, when the person changed it.
    pub theme: Option<String>,
    /// How the tick about statistics was left; `None` when nobody saw it.
    pub statistics: Option<bool>,
    /// Unix seconds. The product keeps it as `setup.handoff`, and the date of a "yes" is this one.
    pub written_at: u64,
}

impl SetupChoice {
    /// The choice left in `dir`, the program's folder, unless it is the one taken before
    /// (`taken`, the product's `setup.handoff`).
    #[must_use]
    pub fn read(dir: &Path, taken: Option<u64>) -> Option<Self> {
        let path = dir.join(FILE);
        // A link is not followed: the installer writes a plain file.
        if !fs::symlink_metadata(&path).ok()?.is_file() {
            return None;
        }
        let mut text = Vec::new();
        let file = fs::File::open(path).ok()?;
        file.take(MAX_BYTES + 1).read_to_end(&mut text).ok()?;
        Self::parse(&text).filter(|choice| taken != Some(choice.written_at))
    }

    fn parse(text: &[u8]) -> Option<Self> {
        if text.len() as u64 > MAX_BYTES {
            return None;
        }
        let value: Value = serde_json::from_slice(text).ok()?;
        let word = |key: &str| {
            let word = value.get(key)?.as_str()?;
            let plain = word.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
            (plain && (1..=16).contains(&word.len())).then(|| word.to_owned())
        };
        Some(Self {
            language: word("language"),
            theme: word("theme"),
            statistics: value.get("statistics").and_then(Value::as_bool),
            written_at: value.get("written_at")?.as_u64().filter(|at| *at > 0)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Consent;

    #[test]
    fn the_examples_are_read_as_written() {
        let cases: Value = serde_json::from_str(include_str!("../vectors/setup.json")).unwrap();
        for case in cases["read"].as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let choice = SetupChoice::parse(text.as_bytes());
            let read = choice.map_or(Value::Null, |c| {
                serde_json::json!({"language": c.language, "theme": c.theme, "statistics": c.statistics, "written_at": c.written_at})
            });
            assert_eq!(read, case["choice"], "{text}");
        }
        for case in cases["answer"].as_array().unwrap() {
            let mut consent = Consent {
                enabled: case["before"]["enabled"].as_bool().unwrap(),
                asked: case["before"]["asked"].as_bool().unwrap(),
                install_id: "550e8400-e29b-41d4-a716-446655440000".into(),
                channel: "stable".into(),
            };
            let turned_off = consent.take_setup(case["statistics"].as_bool());
            let after = serde_json::json!({"enabled": consent.enabled, "asked": consent.asked});
            assert_eq!(after, case["after"], "{case}");
            assert_eq!(turned_off, case["erase"], "{case}");
            assert_eq!(!consent.asked, case["ask"], "{case}");
        }
    }

    #[test]
    fn a_choice_is_taken_once() {
        let dir =
            std::env::temp_dir().join(format!("proanima-client-setup-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(SetupChoice::read(&dir, None), None, "no file");
        fs::write(
            dir.join(FILE),
            r#"{"statistics": true, "written_at": 1798500000}"#,
        )
        .unwrap();
        let choice = SetupChoice::read(&dir, Some(1_766_200_000)).unwrap();
        assert_eq!(
            (choice.statistics, choice.written_at),
            (Some(true), 1_798_500_000)
        );
        assert_eq!(
            SetupChoice::read(&dir, Some(1_798_500_000)),
            None,
            "taken before"
        );
        let long = format!(r#"{{"written_at": 5, "pad": "{}"}}"#, "x".repeat(5000));
        fs::write(dir.join(FILE), long).unwrap();
        assert_eq!(SetupChoice::read(&dir, None), None, "too large");
        fs::remove_dir_all(dir).unwrap();
    }
}
