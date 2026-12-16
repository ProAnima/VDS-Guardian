//! GNU `tar` stderr (C locale) turned into capture warnings (ADR 0023). The text is untrusted:
//! only fixed suffixes are recognised, and `CaptureWarning::new` strips and caps what is kept.

use guardian_core::{CaptureWarning, CaptureWarningKind, CaptureWarnings};

/// Lines that say nothing about the data: path rewriting, skipped sockets, the closing summary.
const NOISE: [&str; 4] = [
    "Removing leading",
    "socket ignored",
    "Exiting with failure status",
    "door ignored",
];

#[must_use]
pub fn parse_tar_diagnostics(stderr: &str) -> CaptureWarnings {
    let mut warnings = CaptureWarnings::default();
    for line in stderr.lines() {
        let Some(message) = line.trim().strip_prefix("tar: ") else {
            continue;
        };
        if NOISE.iter().any(|noise| message.contains(noise)) {
            continue;
        }
        warnings.push(classify(message));
    }
    warnings
}

fn classify(message: &str) -> CaptureWarning {
    if let Some(path) = message.strip_suffix(": file changed as we read it") {
        return CaptureWarning::new(CaptureWarningKind::Changed, Some(path), None);
    }
    if let Some(path) = message.strip_suffix(": File removed before we read it") {
        return CaptureWarning::new(CaptureWarningKind::Vanished, Some(path), None);
    }
    for action in [
        ": Cannot open: ",
        ": Cannot stat: ",
        ": Cannot savedir: ",
        ": Cannot readlink: ",
        ": Read error at byte ",
    ] {
        if let Some((path, reason)) = message.split_once(action) {
            // With --ignore-failed-read, GNU tar reports "<path>: Warning: Cannot open: ...".
            let path = path.strip_suffix(": Warning").unwrap_or(path);
            let kind = if reason.contains("No such file") {
                CaptureWarningKind::Vanished
            } else {
                CaptureWarningKind::Unreadable
            };
            return CaptureWarning::new(kind, Some(path), Some(reason));
        }
    }
    CaptureWarning::new(CaptureWarningKind::Other, None, Some(message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gnu_tar_messages_become_typed_warnings() {
        let stderr = "tar: Removing leading `/' from member names\n\
tar: /srv/app/log/app.log: file changed as we read it\n\
tar: /srv/app/secret.key: Warning: Cannot open: Permission denied\n\
tar: /srv/app/cache: Cannot savedir: Permission denied\n\
tar: /srv/gone: Warning: Cannot stat: No such file or directory\n\
tar: /srv/app/tmp.1: File removed before we read it\n\
tar: /run/app.sock: socket ignored\n\
tar: something odd: happened\n\
not tar at all\n\
tar: Exiting with failure status due to previous errors\n";
        let warnings = parse_tar_diagnostics(stderr);
        let kinds: Vec<_> = warnings
            .warnings
            .iter()
            .map(|warning| (warning.kind, warning.path.as_deref()))
            .collect();
        assert_eq!(
            kinds,
            [
                (CaptureWarningKind::Changed, Some("/srv/app/log/app.log")),
                (CaptureWarningKind::Unreadable, Some("/srv/app/secret.key")),
                (CaptureWarningKind::Unreadable, Some("/srv/app/cache")),
                (CaptureWarningKind::Vanished, Some("/srv/gone")),
                (CaptureWarningKind::Vanished, Some("/srv/app/tmp.1")),
                (CaptureWarningKind::Other, None),
            ]
        );
        assert_eq!(
            warnings.warnings[1].reason.as_deref(),
            Some("Permission denied")
        );
        assert!(warnings.covers_every_root(&["/srv/gone".to_owned()]));
        assert!(!warnings.covers_every_root(&["/srv/gone".to_owned(), "/srv/app".to_owned()]));
    }
}
