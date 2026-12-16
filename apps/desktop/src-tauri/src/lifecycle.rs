//! The app's own start and close around running backups (ADR 0023): interrupted runs are cleaned
//! up once at start, and closing the window while a backup runs asks first.

use guardian_configuration::RepositoryStore;
use guardian_core::JobRegistry;
use guardian_local_repository::LocalRepository;
use guardian_os_keyring::OsCredentialStore;
use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager};

/// How long a cancelled backup may take to stop before the app closes anyway.
const CLOSE_GRACE: Duration = Duration::from_secs(60);

/// Closes what earlier runs left behind in every registered storage that can be opened now.
pub fn recover_interrupted_runs(app: &tauri::AppHandle) {
    let Ok(root) = app.path().app_config_dir() else {
        return;
    };
    thread::spawn(move || recover_in(&root));
}

fn recover_in(root: &Path) {
    let Ok(registrations) = RepositoryStore::at(root.join("repositories")).list() else {
        return;
    };
    for registration in registrations {
        if let Ok(repository) =
            LocalRepository::open(&registration.path, registration.repository_id)
        {
            let _ = repository.recover_interrupted_runs(&OsCredentialStore);
        }
    }
}

/// Keeps the window open while a backup runs and asks the page what to do.
pub fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    if let tauri::WindowEvent::CloseRequested { api, .. } = event
        && !window.state::<JobRegistry>().is_idle()
    {
        api.prevent_close();
        let _ = window.emit("close-while-running", ());
    }
}

/// The operator chose to cancel and close: every job is cancelled, and the app exits once they
/// have ended (journaled as cancelled) or after [`CLOSE_GRACE`].
pub fn cancel_all_and_exit(app: tauri::AppHandle) {
    app.state::<JobRegistry>().cancel_all();
    thread::spawn(move || {
        let deadline = Instant::now() + CLOSE_GRACE;
        while !app.state::<JobRegistry>().is_idle() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(200));
        }
        app.exit(0);
    });
}
