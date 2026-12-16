//! Enrollment suggestions from the operator's `~/.ssh` (ADR 0022): public keys and
//! `~/.ssh/config` hosts. Desktop only; nothing here is part of the MCP surface.

use guardian_ssh::{ConfigHost, LocalKey, discover_local_keys, read_ssh_config};
use serde::Serialize;
use std::path::PathBuf;
use tauri::Manager;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalKeySummary {
    path: String,
    agent: bool,
    algorithm: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    comment: Option<String>,
    fingerprint: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigHostSummary {
    alias: String,
    host: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    user: Option<String>,
    port: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    identity_file: Option<String>,
    proxied: bool,
}

/// Empty when the home folder or `~/.ssh` cannot be read: suggestions are optional.
pub async fn local_keys(app: tauri::AppHandle) -> Vec<LocalKeySummary> {
    let Some(ssh) = ssh_dir(&app) else {
        return Vec::new();
    };
    tauri::async_runtime::spawn_blocking(move || {
        discover_local_keys(&ssh)
            .into_iter()
            .filter_map(LocalKeySummary::from_key)
            .collect()
    })
    .await
    .unwrap_or_default()
}

pub async fn config_hosts(app: tauri::AppHandle) -> Vec<ConfigHostSummary> {
    let (Some(home), Some(ssh)) = (app.path().home_dir().ok(), ssh_dir(&app)) else {
        return Vec::new();
    };
    tauri::async_runtime::spawn_blocking(move || {
        read_ssh_config(&ssh.join("config"), &home)
            .into_iter()
            .filter_map(ConfigHostSummary::from_host)
            .collect()
    })
    .await
    .unwrap_or_default()
}

fn ssh_dir(app: &tauri::AppHandle) -> Option<PathBuf> {
    app.path().home_dir().ok().map(|home| home.join(".ssh"))
}

impl LocalKeySummary {
    /// Paths that are not valid UTF-8 cannot round-trip through the form, so they are left out.
    fn from_key(key: LocalKey) -> Option<Self> {
        Some(Self {
            path: key.path.to_str()?.to_owned(),
            agent: key.agent,
            algorithm: key.algorithm,
            comment: key.comment,
            fingerprint: key.fingerprint,
        })
    }
}

impl ConfigHostSummary {
    fn from_host(host: ConfigHost) -> Option<Self> {
        let identity_file = match host.identity_file {
            Some(path) => Some(path.to_str()?.to_owned()),
            None => None,
        };
        Some(Self {
            alias: host.alias,
            host: host.host,
            user: host.user,
            port: host.port,
            identity_file,
            proxied: host.proxied,
        })
    }
}
