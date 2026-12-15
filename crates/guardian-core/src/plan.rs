use crate::{PlanId, ProfileId, RepositoryId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FilesystemCapturePlan {
    pub plan_id: PlanId,
    pub version: u32,
    pub profile_id: ProfileId,
    pub repository_id: RepositoryId,
    pub roots: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub database_path: Option<String>,
}

impl FilesystemCapturePlan {
    pub fn validate(&self) -> Result<(), CapturePlanError> {
        let roots_valid = !self.roots.is_empty()
            && self.roots.len() <= 32
            && self.roots.iter().all(|root| valid_remote_root(root));
        let database_path_valid = self
            .database_path
            .as_deref()
            .is_none_or(|path| path != "/" && valid_remote_root(path));
        (self.version > 0 && roots_valid && database_path_valid)
            .then_some(())
            .ok_or(CapturePlanError::Invalid)
    }

    pub fn canonical_sha256(&self) -> Result<String, CapturePlanError> {
        self.validate()?;
        let bytes = serde_json::to_vec(self).map_err(|_| CapturePlanError::Serialization)?;
        Ok(hex(&Sha256::digest(bytes)))
    }
}

/// The one plan id a server and a repository share. Saving a selection for that pair replaces
/// the plan instead of adding a new one, so plans do not pile up with every backup run.
pub fn selection_plan_id(
    profile_id: &ProfileId,
    repository_id: &RepositoryId,
) -> Result<PlanId, crate::IdentifierError> {
    let mut digest = Sha256::new();
    digest.update(profile_id.as_str().as_bytes());
    digest.update([0]);
    digest.update(repository_id.as_str().as_bytes());
    PlanId::parse(format!("plan-{}", &hex(&digest.finalize())[..32]))
}

fn hex(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(char::from(ALPHABET[usize::from(byte >> 4)]));
        output.push(char::from(ALPHABET[usize::from(byte & 0x0f)]));
    }
    output
}

fn valid_remote_root(root: &str) -> bool {
    root == "/"
        || (root.starts_with('/')
            && root.len() <= 1_024
            && !root.contains(['\0', '\n', '\r', '\\'])
            && root
                .split('/')
                .skip(1)
                .all(|part| !matches!(part, "" | "." | "..")))
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CapturePlanError {
    #[error("capture plan roots or version are invalid")]
    Invalid,
    #[error("capture plan could not be serialized")]
    Serialization,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_plan_id_per_server_and_repository() -> Result<(), Box<dyn std::error::Error>> {
        let (web, db) = (
            ProfileId::parse("profile-web")?,
            ProfileId::parse("profile-db")?,
        );
        let (usb, nas) = (
            RepositoryId::parse("repo-usb")?,
            RepositoryId::parse("repo-nas")?,
        );
        let id = selection_plan_id(&web, &usb)?;
        assert_eq!(id, selection_plan_id(&web, &usb)?);
        assert!(id.as_str().starts_with("plan-") && id.as_str().len() == 37);
        assert_ne!(id, selection_plan_id(&db, &usb)?);
        assert_ne!(id, selection_plan_id(&web, &nas)?);
        Ok(())
    }

    #[test]
    fn the_separator_keeps_adjacent_ids_apart() -> Result<(), Box<dyn std::error::Error>> {
        let left = selection_plan_id(&ProfileId::parse("ab")?, &RepositoryId::parse("c")?)?;
        let right = selection_plan_id(&ProfileId::parse("a")?, &RepositoryId::parse("bc")?)?;
        assert_ne!(left, right);
        Ok(())
    }
}
