use super::{LoginProblem, require};
use crate::report_commands::ReportFailure;
use guardian_core::{
    AuthKind, CredentialId, HostPin, ProfileId, SecretStore, SecretStoreError, SecretValue,
    SshEndpoint, VdsProfile,
};
use guardian_ssh::{SshError, SshIdentity};
use std::error::Error;

struct Stored(Option<Vec<u8>>);

impl SecretStore for Stored {
    fn load(&self, _: &CredentialId) -> Result<Option<SecretValue>, SecretStoreError> {
        Ok(self.0.clone().map(SecretValue::new))
    }
    fn store(&self, _: &CredentialId, _: &SecretValue) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn delete(&self, _: &CredentialId) -> Result<(), SecretStoreError> {
        Ok(())
    }
}

fn profile(auth_kind: Option<AuthKind>) -> Result<VdsProfile, Box<dyn Error>> {
    Ok(VdsProfile {
        profile_id: ProfileId::parse("profile-a")?,
        label: "VDS".to_owned(),
        endpoint: SshEndpoint {
            host: "vds.example".to_owned(),
            port: 22,
            user: "root".to_owned(),
            host_pin: HostPin::parse(
                "ssh-ed25519",
                "AAAAC3NzaC1lZDI1NTE5AAAAIAEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEB",
            )?,
        },
        auth_kind,
        credential_id: CredentialId::parse("credential-a")?,
    })
}

fn code(result: Result<(), LoginProblem>) -> Option<&'static str> {
    result
        .err()
        .map(|problem| ReportFailure::from(problem).code)
}

#[test]
fn a_password_login_is_refused_with_the_reason_it_cannot_work() -> Result<(), Box<dyn Error>> {
    let password = profile(Some(AuthKind::Password))?;
    for (error, expected) in [
        (
            SshError::AskpassNameUnsupported,
            "password_helper_name_unsupported",
        ),
        (SshError::AskpassUnavailable, "password_login_unavailable"),
    ] {
        assert_eq!(
            code(require(&password, &Stored(None), Err(error))),
            Some(expected)
        );
    }
    assert_eq!(code(require(&password, &Stored(None), Ok(()))), None);
    Ok(())
}

#[test]
fn key_logins_never_depend_on_the_password_helper() -> Result<(), Box<dyn Error>> {
    for kind in [AuthKind::SshKey, AuthKind::SshAgent] {
        let support = Err(SshError::AskpassNameUnsupported);
        assert_eq!(
            code(require(&profile(Some(kind))?, &Stored(None), support)),
            None
        );
    }
    Ok(())
}

#[test]
fn a_profile_without_a_recorded_kind_is_judged_by_its_credential() -> Result<(), Box<dyn Error>> {
    let unrecorded = profile(None)?;
    let password = Stored(Some(SshIdentity::encode_password("S3cret-Pass!")?));
    assert_eq!(
        code(require(
            &unrecorded,
            &password,
            Err(SshError::AskpassNameUnsupported)
        )),
        Some("password_helper_name_unsupported")
    );
    let missing = Stored(None);
    assert_eq!(
        code(require(
            &unrecorded,
            &missing,
            Err(SshError::AskpassNameUnsupported)
        )),
        None
    );
    Ok(())
}
