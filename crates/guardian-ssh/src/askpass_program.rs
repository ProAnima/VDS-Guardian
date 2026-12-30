//! How OpenSSH is told to start the password helper.
//!
//! Windows' own OpenSSH reads `SSH_ASKPASS` in the ANSI code page and starts the program as if
//! the value were UTF-8, so a path with any non-ASCII character (a Windows user name in Cyrillic
//! is enough) names a file that does not exist and the login fails without one attempt. Such a
//! helper is named relative to the working directory of `ssh` instead: the directory is handed to
//! Windows in UTF-16 and only the ASCII file name goes through the environment.

use crate::SshError;
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

/// The value of `SSH_ASKPASS`, and the working directory `ssh` needs for it to name the helper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AskpassProgram {
    pub(crate) value: OsString,
    pub(crate) directory: Option<PathBuf>,
}

impl AskpassProgram {
    pub(crate) fn for_helper(helper: &Path) -> Result<Self, SshError> {
        if cfg!(windows) && !helper.as_os_str().is_ascii() {
            return Self::beside_working_directory(helper);
        }
        Ok(Self {
            value: helper.as_os_str().to_owned(),
            directory: None,
        })
    }

    /// The file name itself still travels through the environment, so it has to be ASCII.
    fn beside_working_directory(helper: &Path) -> Result<Self, SshError> {
        let (Some(directory), Some(name)) = (helper.parent(), helper.file_name()) else {
            return Err(SshError::AskpassNameUnsupported);
        };
        if !helper.is_absolute() || !name.is_ascii() {
            return Err(SshError::AskpassNameUnsupported);
        }
        // With a separator the name is only ever looked up in the working directory, never in PATH.
        let mut value = OsString::from(".\\");
        value.push(name);
        Ok(Self {
            value,
            directory: Some(directory.to_owned()),
        })
    }
}

#[cfg(test)]
mod tests;
