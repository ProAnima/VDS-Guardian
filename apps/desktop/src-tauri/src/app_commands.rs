//! The window's commands for settings, statistics, feedback, updates and About (ADR 0025).

use crate::app_settings::{Channel, SettingsStore};
use crate::assistants::{self, AssistantFailure, Assistants};
use crate::hub_commands::{self as hub, AppView, HubFailure};
use crate::setup_choice;
use crate::update_commands::{self as updates, UpdateFailure, UpdateInfo};
use crate::usage::Usage;
use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

const REPOSITORY: &str = "https://github.com/ProAnima/VDS-Guardian";

fn with_updates(app: &AppHandle, mut view: AppView) -> AppView {
    view.updates_available = updates::release_key(app).is_some();
    view
}

#[tauri::command]
pub fn app_settings(
    app: AppHandle,
    store: State<'_, Arc<SettingsStore>>,
    setup: State<'_, setup_choice::SetupLanguage>,
) -> AppView {
    AppView {
        setup_language: setup.0.clone(),
        ..with_updates(&app, hub::view(&store))
    }
}

#[tauri::command]
pub fn set_statistics(
    app: AppHandle,
    store: State<'_, Arc<SettingsStore>>,
    usage: State<'_, Arc<Usage>>,
    enabled: bool,
) -> Result<AppView, HubFailure> {
    hub::statistics(&store, &usage, enabled).map(|view| with_updates(&app, view))
}

/// The person closed the message about a previous install number (`stat-number-old`).
#[tauri::command]
pub fn close_previous_install_id(
    app: AppHandle,
    store: State<'_, Arc<SettingsStore>>,
    id: String,
) -> AppView {
    store.forget_previous_install_id(&id);
    with_updates(&app, hub::view(&store))
}

#[tauri::command]
pub fn set_updates(
    app: AppHandle,
    store: State<'_, Arc<SettingsStore>>,
    auto: bool,
    channel: Channel,
) -> Result<AppView, HubFailure> {
    hub::updates(&store, auto, channel).map(|view| with_updates(&app, view))
}

#[tauri::command]
pub fn set_tours(
    app: AppHandle,
    store: State<'_, Arc<SettingsStore>>,
    enabled: bool,
) -> Result<AppView, HubFailure> {
    hub::tours(&store, enabled).map(|view| with_updates(&app, view))
}

#[tauri::command]
pub fn finish_first_run(
    app: AppHandle,
    store: State<'_, Arc<SettingsStore>>,
) -> Result<AppView, HubFailure> {
    hub::first_run_done(&store).map(|view| with_updates(&app, view))
}

#[tauri::command]
pub async fn send_feedback(
    message: String,
    email: Option<String>,
    lang: String,
    screen: String,
) -> Result<String, HubFailure> {
    hub::feedback(message, email, lang, screen).await
}

#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<Option<UpdateInfo>, UpdateFailure> {
    updates::check(&app).await
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), UpdateFailure> {
    updates::install(&app).await
}

/// Opens one of About's fixed pages in the browser; nothing else can be opened.
#[tauri::command]
pub fn open_link(app: AppHandle, link: String, lang: String, version: String) -> bool {
    let Some(url) = link_url(&link, &lang, &version) else {
        return false;
    };
    app.opener().open_url(url, None::<&str>).is_ok()
}

#[tauri::command]
pub async fn list_assistants(app: AppHandle) -> Result<Assistants, AssistantFailure> {
    tauri::async_runtime::spawn_blocking(move || assistants::list(&app))
        .await
        .map_err(|_| AssistantFailure {
            code: "assistant_unavailable",
        })?
}

#[tauri::command]
pub async fn connect_assistant(app: AppHandle, id: String) -> Result<Assistants, AssistantFailure> {
    tauri::async_runtime::spawn_blocking(move || assistants::connect(&app, &id))
        .await
        .map_err(|_| AssistantFailure {
            code: "assistant_unavailable",
        })?
}

#[tauri::command]
pub async fn disconnect_assistant(
    app: AppHandle,
    id: String,
) -> Result<Assistants, AssistantFailure> {
    tauri::async_runtime::spawn_blocking(move || assistants::disconnect(&app, &id))
        .await
        .map_err(|_| AssistantFailure {
            code: "assistant_unavailable",
        })?
}

fn link_url(link: &str, lang: &str, version: &str) -> Option<String> {
    // The studio's site has every language of the set, under its own codes.
    let site = match lang {
        "pt-BR" => "pt-br",
        "zh-Hans" => "zh",
        "ru" | "de" | "fr" | "es" | "ja" | "ko" | "hi" | "ar" => lang,
        _ => "en",
    };
    let version_ok = !version.is_empty()
        && version.len() <= 32
        && version
            .chars()
            .all(|char| char.is_ascii_alphanumeric() || matches!(char, '.' | '-' | '+'));
    Some(match link {
        "site" => format!("https://proanima.net/{site}/products/vds-guardian/"),
        "source" => REPOSITORY.to_owned(),
        "notes" if version_ok => format!("{REPOSITORY}/releases/tag/v{version}"),
        "licences" => format!("{REPOSITORY}/blob/main/THIRD-PARTY-NOTICES.md"),
        "privacy" => format!("{REPOSITORY}/blob/main/docs/PRIVACY.md"),
        "license" => format!("{REPOSITORY}/blob/main/LICENSE"),
        "legal" => format!("https://proanima.net/{site}/terms/"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::link_url;

    #[test]
    fn only_fixed_pages_open() {
        assert_eq!(
            link_url("site", "ru", "0.1.0").as_deref(),
            Some("https://proanima.net/ru/products/vds-guardian/")
        );
        assert_eq!(
            link_url("site", "de", "").as_deref(),
            Some("https://proanima.net/de/products/vds-guardian/")
        );
        assert_eq!(
            link_url("legal", "pt-BR", "").as_deref(),
            Some("https://proanima.net/pt-br/terms/")
        );
        assert_eq!(
            link_url("legal", "x-unknown", "").as_deref(),
            Some("https://proanima.net/en/terms/")
        );
        assert!(link_url("notes", "en", "0.1.0/../../x").is_none());
        assert!(link_url("https://evil.example", "en", "0.1.0").is_none());
    }
}
