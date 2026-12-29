//! The person's answer about statistics and the install's number.

use uuid::Uuid;

/// What the product's settings say now. The product stores it under the brand's names:
/// `statistics.enabled`, `statistics.asked`, `install_id`, `updates.channel`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Consent {
    pub enabled: bool,
    /// The question was answered. Until then nothing is sent, whatever `enabled` says.
    pub asked: bool,
    pub install_id: String,
    /// `stable` or `beta`.
    pub channel: String,
}

impl Consent {
    /// Whether statistics may be sent: only after a "yes", and only under a real number.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.asked && self.enabled && is_install_id(&self.install_id)
    }

    /// The answer to the question, or the switch in the settings. Turning statistics off gives
    /// the install a new number: the hub cannot join what comes later with what came before.
    pub fn answer(&mut self, yes: bool) {
        if (self.asked && self.enabled && !yes) || !is_install_id(&self.install_id) {
            self.install_id = new_install_id();
        }
        self.enabled = yes;
        self.asked = true;
    }

    /// How the tick about statistics was left in the installer's window
    /// ([`SetupChoice::statistics`](crate::SetupChoice), `inst-statistics`). Left on, it is a
    /// "yes" and the product asks nothing; it never overrules a "no" given in the product. Taken
    /// off, it turns statistics off, and a product that has no answer yet may ask its own question.
    /// True when statistics were on and are off now: call `Statistics::erase` after saving.
    pub fn take_setup(&mut self, statistics: Option<bool>) -> bool {
        match statistics {
            Some(true) if !self.asked => self.answer(true),
            Some(false) if self.asked && self.enabled => {
                self.answer(false);
                return true;
            }
            _ => {}
        }
        false
    }

    /// Settings as they were read from a file: a broken number is replaced, an unasked "yes" is
    /// not a "yes".
    pub fn repair(&mut self) {
        if !is_install_id(&self.install_id) {
            self.install_id = new_install_id();
        }
        if !self.asked {
            self.enabled = false;
        }
    }
}

/// A random number for this install (UUID v4): not made from the hardware, the account or the
/// licence.
#[must_use]
pub fn new_install_id() -> String {
    Uuid::new_v4().to_string()
}

/// The nil UUID is refused: every broken install would share it. So are `{…}` and `urn:uuid:…`,
/// which the hub does not take.
#[must_use]
pub fn is_install_id(text: &str) -> bool {
    matches!(text.len(), 32 | 36) && Uuid::parse_str(text).is_ok_and(|id| !id.is_nil())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> Consent {
        let mut consent = Consent {
            enabled: true,
            asked: false,
            install_id: String::new(),
            channel: "stable".into(),
        };
        assert!(!consent.is_on(), "enabled, but never asked");
        consent.repair();
        consent
    }

    #[test]
    fn nothing_is_on_before_an_answer() {
        let consent = fresh();
        assert!(!consent.enabled && !consent.is_on());
        assert!(is_install_id(&consent.install_id));
        for refused in [
            "00000000-0000-0000-0000-000000000000",
            "{550e8400-e29b-41d4-a716-446655440000}",
            "urn:uuid:550e8400-e29b-41d4-a716-446655440000",
        ] {
            assert!(!is_install_id(refused), "{refused}");
        }
        assert!(is_install_id("550e8400-e29b-41d4-a716-446655440000"));
        assert!(is_install_id("550e8400e29b41d4a716446655440000"));
    }

    #[test]
    fn a_yes_without_a_number_gets_one() {
        let mut consent = Consent {
            enabled: false,
            asked: false,
            install_id: String::new(),
            channel: "stable".into(),
        };
        consent.answer(true);
        assert!(consent.is_on());
    }

    #[test]
    fn only_turning_it_off_changes_the_number() {
        let mut consent = fresh();
        let first = consent.install_id.clone();
        consent.answer(true);
        assert!(consent.is_on());
        assert_eq!(consent.install_id, first);
        consent.answer(false);
        assert!(!consent.is_on() && consent.asked);
        let second = consent.install_id.clone();
        assert_ne!(second, first);
        consent.answer(false);
        assert_eq!(consent.install_id, second, "a second no changes nothing");
    }
}
