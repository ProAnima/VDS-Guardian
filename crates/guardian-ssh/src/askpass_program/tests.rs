use super::AskpassProgram;
use std::path::Path;

#[test]
fn an_ascii_helper_keeps_its_full_path() -> Result<(), Box<dyn std::error::Error>> {
    let path = Path::new("C:/Program Files/VDS Guardian/vds-guardian.exe");
    let program = AskpassProgram::for_helper(path)?;
    assert_eq!(program.value, path.as_os_str());
    assert_eq!(program.directory, None);
    Ok(())
}

#[cfg(not(windows))]
#[test]
fn a_non_ascii_helper_keeps_its_full_path_where_openssh_reads_bytes()
-> Result<(), Box<dyn std::error::Error>> {
    let path = Path::new("/home/Ян/Страж");
    let program = AskpassProgram::for_helper(path)?;
    assert_eq!(program.value, path.as_os_str());
    assert_eq!(program.directory, None);
    Ok(())
}

#[cfg(windows)]
mod windows {
    use super::super::AskpassProgram;
    use crate::{SshError, SshIdentity, SystemOpenSsh};
    use std::{
        error::Error,
        path::{Path, PathBuf},
        process::Stdio,
    };

    const PASSPHRASE: &str = "Fixture-Phrase-1";

    #[test]
    fn a_helper_in_a_non_ascii_directory_is_named_from_that_directory() -> Result<(), Box<dyn Error>>
    {
        for directory in [r"C:\Users\Ян\VDS Guardian", r"\\сервер\общая\日本"] {
            let program =
                AskpassProgram::for_helper(&Path::new(directory).join("vds-guardian.exe"))?;
            assert_eq!(program.value, r".\vds-guardian.exe");
            assert_eq!(program.directory.as_deref(), Some(Path::new(directory)));
        }
        Ok(())
    }

    #[test]
    fn a_helper_whose_own_name_is_not_ascii_is_a_typed_refusal() {
        for helper in [r"C:\Apps\Страж.exe", r"C:\Users\Ян\Страж.exe", r"Ян\a.exe"] {
            assert_eq!(
                AskpassProgram::for_helper(Path::new(helper)),
                Err(SshError::AskpassNameUnsupported),
                "{helper}"
            );
        }
    }

    /// Windows' own OpenSSH starts the helper through the command this crate prepares. The
    /// passphrase prompt of `ssh-keygen` runs the same askpass code as the password prompt of
    /// `ssh`, so no server is needed; the drill covers the login itself.
    #[test]
    fn windows_openssh_starts_a_helper_from_a_non_ascii_directory() -> Result<(), Box<dyn Error>> {
        let root = tempfile::tempdir()?;
        let key = root.path().join("key");
        let created = std::process::Command::new(ssh_keygen())
            .args(["-q", "-t", "ed25519", "-C", "", "-N", PASSPHRASE, "-f"])
            .arg(&key)
            .status()?;
        assert!(created.success());
        for directory in ["ascii", "Имя пользователя", "ユーザー & 日本"] {
            let directory = root.path().join(directory);
            std::fs::create_dir(&directory)?;
            let helper = directory.join("helper.cmd");
            std::fs::write(&helper, format!("@echo {PASSPHRASE}\r\n"))?;
            let identity = SshIdentity::password_with_helper(b"unused", helper)?;
            let mut command = SystemOpenSsh::with_binary(ssh_keygen()).new_command(&identity)?;
            let output = command
                .args(["-y", "-f"])
                .arg(&key)
                .stdin(Stdio::null())
                .output()?;
            assert!(
                output.status.success() && output.stdout.starts_with(b"ssh-ed25519 "),
                "{}: {}",
                directory.display(),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        Ok(())
    }

    fn ssh_keygen() -> PathBuf {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        PathBuf::from(root).join(r"System32\OpenSSH\ssh-keygen.exe")
    }
}
