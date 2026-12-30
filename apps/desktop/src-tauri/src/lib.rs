mod app_commands;
mod app_settings;
mod assistant_files;
mod assistants;
mod capture_progress;
mod data_move;
mod deploy_commands;
mod docker_commands;
mod event_queue;
mod file_commands;
mod history_commands;
mod host_key_commands;
mod hub;
mod hub_commands;
mod ids;
mod job_commands;
mod lifecycle;
mod local_ssh_commands;
mod plan_commands;
mod profile_commands;
mod profile_delete;
mod remote_browser_commands;
mod replacement_commands;
mod report_commands;
mod repository_commands;
mod restore_commands;
mod setup_choice;
mod signing_commands;
mod status_commands;
mod transfer_commands;
mod update_commands;
mod usage;

use guardian_core::{FoundationStatus, JobRegistry};
use guardian_signing::{SigningIdentityEnrollment, SigningIdentityFailure, SigningIdentityStatus};
use tauri::Manager;

#[tauri::command]
fn get_foundation_status() -> FoundationStatus {
    FoundationStatus::current()
}

#[tauri::command]
async fn get_signing_identity_status(
    app: tauri::AppHandle,
) -> Result<SigningIdentityStatus, SigningIdentityFailure> {
    signing_commands::status(app).await
}

#[tauri::command]
async fn enroll_signing_identity(
    app: tauri::AppHandle,
) -> Result<SigningIdentityEnrollment, SigningIdentityFailure> {
    signing_commands::enroll(app).await
}

#[tauri::command]
async fn enroll_ssh_profile(
    app: tauri::AppHandle,
    request: profile_commands::EnrollSshProfileRequest,
) -> Result<profile_commands::ProfileSummary, profile_commands::ProfileCommandFailure> {
    profile_commands::enroll(app, request).await
}

#[tauri::command]
async fn list_ssh_profiles(
    app: tauri::AppHandle,
) -> Result<Vec<profile_commands::ProfileSummary>, profile_commands::ProfileCommandFailure> {
    profile_commands::list(app).await
}

#[tauri::command]
async fn delete_ssh_profile(
    app: tauri::AppHandle,
    request: profile_delete::DeleteProfileRequest,
) -> Result<(), profile_delete::DeleteProfileFailure> {
    profile_delete::delete(app, request).await
}

#[tauri::command]
async fn scan_host_key(
    request: host_key_commands::ScanHostKeyRequest,
) -> Result<host_key_commands::HostKeySummary, host_key_commands::HostKeyFailure> {
    host_key_commands::scan(request).await
}

#[tauri::command]
async fn register_repository(
    app: tauri::AppHandle,
    request: repository_commands::RegisterRepositoryRequest,
) -> Result<repository_commands::RepositorySummary, repository_commands::RepositoryCommandFailure> {
    repository_commands::register(app, request).await
}

#[tauri::command]
async fn list_repositories(
    app: tauri::AppHandle,
) -> Result<
    Vec<repository_commands::RepositorySummary>,
    repository_commands::RepositoryCommandFailure,
> {
    repository_commands::list(app).await
}

#[tauri::command]
async fn update_repository_path(
    app: tauri::AppHandle,
    request: repository_commands::UpdateRepositoryPathRequest,
) -> Result<repository_commands::RepositorySummary, repository_commands::RepositoryCommandFailure> {
    repository_commands::update_path(app, request).await
}

#[tauri::command]
async fn delete_repository(
    app: tauri::AppHandle,
    request: repository_commands::DeleteRepositoryRequest,
) -> Result<(), repository_commands::RepositoryCommandFailure> {
    repository_commands::delete(app, request).await
}

#[tauri::command]
async fn initialize_repository_recovery(
    app: tauri::AppHandle,
    repository_id: String,
) -> Result<(), repository_commands::RepositoryCommandFailure> {
    repository_commands::initialize_recovery(app, repository_id).await
}

#[tauri::command]
async fn export_recovery_bundle(
    app: tauri::AppHandle,
    request: repository_commands::ExportRecoveryBundleRequest,
) -> Result<(), repository_commands::RepositoryCommandFailure> {
    repository_commands::export_recovery_bundle_file(app, request).await
}

#[tauri::command]
async fn import_recovery_bundle(
    app: tauri::AppHandle,
    request: repository_commands::ImportRecoveryBundleRequest,
) -> Result<repository_commands::RepositorySummary, repository_commands::RepositoryCommandFailure> {
    repository_commands::import_recovery_bundle_file(app, request).await
}

#[tauri::command]
async fn preview_capture_selection(
    app: tauri::AppHandle,
    request: guardian_core::BackupSelection,
) -> Result<guardian_core::CaptureSelectionPreview, plan_commands::PlanFailure> {
    plan_commands::preview(app, request).await
}

#[tauri::command]
async fn run_capture_selection(
    app: tauri::AppHandle,
    request: job_commands::RunCaptureSelectionRequest,
) -> Result<job_commands::CaptureJobSummary, job_commands::CaptureJobFailure> {
    job_commands::run_selection(app, request).await
}

#[tauri::command]
async fn backup_status(
    app: tauri::AppHandle,
) -> Result<guardian_core::FleetBackupStatus, status_commands::StatusFailure> {
    status_commands::backup_status(app).await
}

#[tauri::command]
async fn server_report(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<guardian_core::ServerReport, report_commands::ReportFailure> {
    report_commands::server_report(app, profile_id).await
}

#[tauri::command]
async fn run_history(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<Vec<guardian_core::CaptureRun>, history_commands::HistoryFailure> {
    history_commands::run_history(app, profile_id).await
}

#[tauri::command]
async fn capture_warnings(
    app: tauri::AppHandle,
    repository_id: String,
    backup_id: String,
) -> Result<guardian_core::CaptureWarnings, history_commands::HistoryFailure> {
    history_commands::capture_warnings(app, repository_id, backup_id).await
}

#[tauri::command]
async fn list_backups(
    app: tauri::AppHandle,
    repository_id: String,
) -> Result<Vec<restore_commands::BackupSummary>, restore_commands::RestoreFailure> {
    restore_commands::list(app, repository_id).await
}

#[tauri::command]
async fn inspect_restore_backup(
    app: tauri::AppHandle,
    request: restore_commands::InspectBackupRequest,
) -> Result<restore_commands::BackupRestoreDescription, restore_commands::RestoreFailure> {
    restore_commands::inspect_backup(app, request).await
}

#[tauri::command]
async fn local_ssh_keys(app: tauri::AppHandle) -> Vec<local_ssh_commands::LocalKeySummary> {
    local_ssh_commands::local_keys(app).await
}

#[tauri::command]
async fn ssh_config_hosts(app: tauri::AppHandle) -> Vec<local_ssh_commands::ConfigHostSummary> {
    local_ssh_commands::config_hosts(app).await
}

#[tauri::command]
async fn create_remote_folder(
    app: tauri::AppHandle,
    profile_id: String,
    folder: String,
    name: String,
) -> Result<(), file_commands::FileFailure> {
    let root = file_commands::config_root(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        file_commands::create_folder(&root, &profile_id, &folder, &name)
    })
    .await
    .map_err(|_| file_commands::FileFailure::new("file_refused"))?
}

#[tauri::command]
async fn rename_remote_item(
    app: tauri::AppHandle,
    profile_id: String,
    path: String,
    new_name: String,
) -> Result<(), file_commands::FileFailure> {
    let root = file_commands::config_root(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        file_commands::rename(&root, &profile_id, &path, &new_name)
    })
    .await
    .map_err(|_| file_commands::FileFailure::new("file_refused"))?
}

#[tauri::command]
async fn preview_remote_delete(
    app: tauri::AppHandle,
    profile_id: String,
    path: String,
) -> Result<guardian_core::DeletePreview, file_commands::FileFailure> {
    let root = file_commands::config_root(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        file_commands::delete_preview(&root, &profile_id, &path)
    })
    .await
    .map_err(|_| file_commands::FileFailure::new("file_refused"))?
}

#[tauri::command]
async fn delete_remote_item(
    app: tauri::AppHandle,
    profile_id: String,
    path: String,
    confirmed: guardian_core::DeletePreview,
) -> Result<(), file_commands::FileFailure> {
    let root = file_commands::config_root(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        file_commands::delete(&root, &profile_id, &path, confirmed)
    })
    .await
    .map_err(|_| file_commands::FileFailure::new("file_refused"))?
}

#[tauri::command]
async fn download_remote_items(
    app: tauri::AppHandle,
    request: transfer_commands::TransferRequest,
) -> Result<transfer_commands::TransferSummary, file_commands::FileFailure> {
    transfer_commands::download(app, request).await
}

#[tauri::command]
async fn upload_local_items(
    app: tauri::AppHandle,
    request: transfer_commands::TransferRequest,
) -> Result<transfer_commands::TransferSummary, file_commands::FileFailure> {
    transfer_commands::upload(app, request).await
}

#[tauri::command]
async fn list_docker_containers(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<Vec<docker_commands::DockerContainerSummary>, docker_commands::DockerCommandFailure> {
    docker_commands::list_containers(app, profile_id).await
}

#[tauri::command]
async fn browse_remote_directory(
    app: tauri::AppHandle,
    request: remote_browser_commands::BrowseDirectoryRequest,
) -> Result<guardian_core::RemoteBrowsePage, remote_browser_commands::BrowseDirectoryFailure> {
    remote_browser_commands::browse(app, request).await
}

#[tauri::command]
async fn preview_deploy(
    app: tauri::AppHandle,
    request: deploy_commands::DeployRequest,
) -> Result<deploy_commands::DeploymentPreview, deploy_commands::DeployFailure> {
    deploy_commands::preview(app, request).await
}

#[tauri::command]
async fn execute_deploy(
    app: tauri::AppHandle,
    request: deploy_commands::DeployRequest,
) -> Result<deploy_commands::DeploymentPreview, deploy_commands::DeployFailure> {
    deploy_commands::execute(app, request).await
}

#[tauri::command]
async fn preview_source_replacement(
    app: tauri::AppHandle,
    request: replacement_commands::ReplacementRequest,
) -> Result<replacement_commands::ReplacementResult, replacement_commands::ReplacementFailure> {
    replacement_commands::preview(app, request).await
}

#[tauri::command]
async fn execute_source_replacement(
    app: tauri::AppHandle,
    request: replacement_commands::ReplacementRequest,
) -> Result<replacement_commands::ReplacementResult, replacement_commands::ReplacementFailure> {
    replacement_commands::execute(app, request).await
}

/// Signals cancellation for a still-running capture, deploy, or source-replacement job, if one is
/// registered under this run id. Synchronous and near-instant (a lock plus a
/// flag store) — no `spawn_blocking` needed, unlike the long-running jobs it
/// cancels. Returns whether a matching job was found, not whether it has
/// actually stopped yet — cancellation is cooperative, checked on the job's
/// own next poll tick.
#[tauri::command]
fn cancel_all_and_exit(app: tauri::AppHandle) {
    lifecycle::cancel_all_and_exit(app);
}

#[tauri::command]
fn cancel_job(app: tauri::AppHandle, run_id: String) -> bool {
    let Ok(run_id) = guardian_core::RunId::parse(run_id) else {
        return false;
    };
    app.state::<JobRegistry>().cancel(&run_id)
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    data_move::move_old_folders();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .manage(JobRegistry::default())
        .manage(update_commands::Updates::default())
        .setup(|app| {
            lifecycle::recover_interrupted_runs(app.handle());
            let config_dir = app.path().app_config_dir()?;
            let settings = std::sync::Arc::new(app_settings::SettingsStore::open(&config_dir));
            let usage = std::sync::Arc::new(usage::Usage::new(
                std::sync::Arc::clone(&settings),
                &config_dir,
            ));
            // Before the first event: a tick left on in the installer counts this launch, a tick
            // taken off erases what an earlier copy left waiting (`inst-statistics`).
            app.manage(setup_choice::SetupLanguage::take(&settings));
            usage.start();
            app.manage(settings);
            app.manage(usage);
            update_commands::schedule(app.handle());
            Ok(())
        })
        .on_window_event(lifecycle::on_window_event)
        .invoke_handler(tauri::generate_handler![
            get_foundation_status,
            get_signing_identity_status,
            enroll_signing_identity,
            enroll_ssh_profile,
            list_ssh_profiles,
            delete_ssh_profile,
            scan_host_key,
            register_repository,
            list_repositories,
            update_repository_path,
            delete_repository,
            initialize_repository_recovery,
            export_recovery_bundle,
            import_recovery_bundle,
            preview_capture_selection,
            run_capture_selection,
            backup_status,
            server_report,
            run_history,
            capture_warnings,
            list_backups,
            inspect_restore_backup,
            preview_deploy,
            execute_deploy,
            preview_source_replacement,
            execute_source_replacement,
            cancel_job,
            cancel_all_and_exit,
            list_docker_containers,
            create_remote_folder,
            rename_remote_item,
            preview_remote_delete,
            delete_remote_item,
            download_remote_items,
            upload_local_items,
            local_ssh_keys,
            ssh_config_hosts,
            browse_remote_directory,
            app_commands::app_settings,
            app_commands::set_statistics,
            app_commands::close_previous_install_id,
            app_commands::set_updates,
            app_commands::set_tours,
            app_commands::finish_first_run,
            app_commands::send_feedback,
            app_commands::check_for_update,
            app_commands::install_update,
            app_commands::open_link,
            app_commands::list_assistants,
            app_commands::connect_assistant,
            app_commands::disconnect_assistant
        ])
        .build(tauri::generate_context!())?
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                app.state::<std::sync::Arc<usage::Usage>>().finish();
            }
        });
    Ok(())
}
