use guardian_configuration::CapturePlanStore;
use guardian_core::ProfileId;
use guardian_os_keyring::OsCredentialStore;
use guardian_profile_store::{ProfileDeletionError, ProfileStore};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::Manager;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteProfileRequest {
    profile_id: String,
    confirmed: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteProfileFailure {
    pub code: &'static str,
    pub message: &'static str,
    pub remediation: &'static str,
}

pub async fn delete(
    app: tauri::AppHandle,
    request: DeleteProfileRequest,
) -> Result<(), DeleteProfileFailure> {
    let root = app
        .path()
        .app_config_dir()
        .map_err(|_| DeleteProfileFailure::storage())?;
    tauri::async_runtime::spawn_blocking(move || delete_blocking(root, request))
        .await
        .map_err(|_| DeleteProfileFailure::internal())?
}

fn delete_blocking(
    root: PathBuf,
    request: DeleteProfileRequest,
) -> Result<(), DeleteProfileFailure> {
    if !request.confirmed {
        return Err(DeleteProfileFailure::confirmation());
    }
    let profile_id =
        ProfileId::parse(request.profile_id).map_err(|_| DeleteProfileFailure::not_found())?;
    remove_profile_plans(&root, &profile_id)?;
    ProfileStore::at(root.join("profiles"))
        .remove_with_secret(&profile_id, &OsCredentialStore)
        .map_err(map_deletion_error)?
        .then_some(())
        .ok_or_else(DeleteProfileFailure::not_found)
}

/// A server's saved selections go with it. They are removed first: if the profile removal then
/// fails, the server stays and only its selection has to be confirmed again. Backups already
/// sealed for the server are untouched.
fn remove_profile_plans(
    root: &std::path::Path,
    profile_id: &ProfileId,
) -> Result<(), DeleteProfileFailure> {
    CapturePlanStore::at(root.join("plans"))
        .remove_for_profile(profile_id)
        .map(|_| ())
        .map_err(|_| DeleteProfileFailure::storage())
}

fn map_deletion_error(error: ProfileDeletionError) -> DeleteProfileFailure {
    match error {
        ProfileDeletionError::Store(_) => DeleteProfileFailure::storage(),
        ProfileDeletionError::Secret(_) | ProfileDeletionError::Rollback => {
            DeleteProfileFailure::credential_store()
        }
    }
}

impl DeleteProfileFailure {
    fn confirmation() -> Self {
        Self {
            code: "profile_deletion_not_confirmed",
            message: "Server deletion was not confirmed.",
            remediation: "Review the selected server and confirm deletion explicitly.",
        }
    }
    fn not_found() -> Self {
        Self {
            code: "profile_not_found",
            message: "The server profile was not found.",
            remediation: "Refresh the server list; it may already have been deleted.",
        }
    }
    fn credential_store() -> Self {
        Self {
            code: "credential_cleanup_failed",
            message: "The server key could not be removed from secure storage.",
            remediation: "Unlock the operating-system credential store and try again; the server profile was kept.",
        }
    }
    fn storage() -> Self {
        Self {
            code: "profile_storage_unavailable",
            message: "The server profile could not be deleted.",
            remediation: "Check local application storage and try again.",
        }
    }
    fn internal() -> Self {
        Self {
            code: "internal_error",
            message: "The desktop command did not complete.",
            remediation: "Try again and export redacted diagnostics if the problem persists.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::remove_profile_plans;
    use guardian_configuration::{CapturePlanStore, StoredCapturePlan};
    use guardian_core::{FilesystemCapturePlan, PlanId, ProfileId, RepositoryId};

    #[test]
    fn deleting_a_server_removes_its_saved_selections() -> Result<(), Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        let store = CapturePlanStore::at(root.path().join("plans"));
        for (plan, profile) in [("plan-001", "profile-001"), ("plan-002", "profile-002")] {
            store.upsert(StoredCapturePlan::new(FilesystemCapturePlan {
                plan_id: PlanId::parse(plan)?,
                version: 1,
                profile_id: ProfileId::parse(profile)?,
                repository_id: RepositoryId::parse("repository-001")?,
                roots: vec!["/srv/app".to_owned()],
                database_path: None,
            })?)?;
        }
        remove_profile_plans(root.path(), &ProfileId::parse("profile-001")?)
            .map_err(|failure| failure.code)?;
        let remaining = store.list()?;
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].plan.profile_id.as_str(), "profile-002");
        Ok(())
    }
}
