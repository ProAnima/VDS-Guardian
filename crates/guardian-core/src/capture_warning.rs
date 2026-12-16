//! What a capture could not read cleanly (ADR 0023): files that changed while read, could not be
//! read, or vanished. A backup with warnings is sealed and verified as usual, but never presented
//! as clean.

use serde::{Deserialize, Serialize};

pub const MAX_CAPTURE_WARNINGS: usize = 200;
const MAX_WARNING_TEXT: usize = 1_024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureWarningKind {
    /// The file changed while it was read; the copy may be inconsistent.
    Changed,
    /// The file or folder could not be read (usually permissions); it is not in the backup.
    Unreadable,
    /// The file disappeared before it was read; it is not in the backup.
    Vanished,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CaptureWarning {
    pub kind: CaptureWarningKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl CaptureWarning {
    /// A warning built from untrusted text: control characters dropped, length capped.
    #[must_use]
    pub fn new(kind: CaptureWarningKind, path: Option<&str>, reason: Option<&str>) -> Self {
        Self {
            kind,
            path: path.and_then(clean),
            reason: reason.and_then(clean),
        }
    }
}

/// At most [`MAX_CAPTURE_WARNINGS`] warnings, and how many there were in all.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CaptureWarnings {
    pub total: u32,
    pub warnings: Vec<CaptureWarning>,
}

impl CaptureWarnings {
    pub fn push(&mut self, warning: CaptureWarning) {
        self.total = self.total.saturating_add(1);
        if self.warnings.len() < MAX_CAPTURE_WARNINGS {
            self.warnings.push(warning);
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.total == 0
    }

    /// Whether every selected root itself could not be read or vanished: nothing was captured.
    #[must_use]
    pub fn covers_every_root(&self, roots: &[String]) -> bool {
        !roots.is_empty()
            && roots.iter().all(|root| {
                self.warnings.iter().any(|warning| {
                    matches!(
                        warning.kind,
                        CaptureWarningKind::Unreadable | CaptureWarningKind::Vanished
                    ) && warning
                        .path
                        .as_deref()
                        .is_some_and(|path| same_path(path, root))
                })
            })
    }
}

/// `tar` reports members without the leading slash.
fn same_path(reported: &str, root: &str) -> bool {
    reported.trim_start_matches('/') == root.trim_start_matches('/')
}

fn clean(value: &str) -> Option<String> {
    let text: String = value
        .chars()
        .filter(|char| !char.is_control())
        .take(MAX_WARNING_TEXT)
        .collect();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}
