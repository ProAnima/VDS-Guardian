//! Settings > Assistants (ADR 0026): find the AI assistants on this computer, show what connecting
//! would change, and add or remove the bundled `guardian-mcp` and the `vds-guardian` skill.

use crate::assistant_files::{self as files, ENTRY, Json};
use indexmap::IndexMap;
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tauri::Manager;

const SKILL: &str = include_str!("../assistant/SKILL.md");

#[derive(Clone, Copy)]
enum Format {
    /// A JSON object of servers under this key; VS Code also wants `"type": "stdio"`.
    Json(&'static str, bool),
    CodexToml,
}

struct Target {
    id: &'static str,
    name: &'static str,
    /// Exists when the assistant is installed for this user.
    home: PathBuf,
    config: PathBuf,
    format: Format,
    skill: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantView {
    pub id: &'static str,
    pub name: &'static str,
    pub found: bool,
    pub connected: bool,
    /// Every file Connect writes, in the order it writes them.
    pub files: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assistants {
    /// The bundled server's path; absent where it cannot be used (missing, or an AppImage).
    pub server: Option<String>,
    pub assistants: Vec<AssistantView>,
}

#[derive(Debug, Serialize)]
pub struct AssistantFailure {
    pub code: &'static str,
}

fn targets(home: &Path, config: &Path) -> Vec<Target> {
    let skill = |dir: &str| Some(home.join(dir).join("skills").join(ENTRY).join("SKILL.md"));
    vec![
        Target {
            id: "claude-code",
            name: "Claude Code",
            home: home.join(".claude"),
            config: home.join(".claude.json"),
            format: Format::Json("mcpServers", false),
            skill: skill(".claude"),
        },
        Target {
            id: "claude-desktop",
            name: "Claude Desktop",
            home: config.join("Claude"),
            config: config.join("Claude").join("claude_desktop_config.json"),
            format: Format::Json("mcpServers", false),
            skill: None,
        },
        Target {
            id: "codex",
            name: "Codex",
            home: home.join(".codex"),
            config: home.join(".codex").join("config.toml"),
            format: Format::CodexToml,
            skill: skill(".codex"),
        },
        Target {
            id: "cursor",
            name: "Cursor",
            home: home.join(".cursor"),
            config: home.join(".cursor").join("mcp.json"),
            format: Format::Json("mcpServers", false),
            skill: None,
        },
        Target {
            id: "vscode",
            name: "VS Code",
            home: config.join("Code").join("User"),
            config: config.join("Code").join("User").join("mcp.json"),
            format: Format::Json("servers", true),
            skill: None,
        },
    ]
}

fn all(app: &tauri::AppHandle) -> Result<Vec<Target>, AssistantFailure> {
    let path = app.path();
    let failure = || AssistantFailure {
        code: "assistant_unavailable",
    };
    Ok(targets(
        &path.home_dir().map_err(|_| failure())?,
        &path.config_dir().map_err(|_| failure())?,
    ))
}

/// `guardian-mcp` beside the app's own executable, as the installer puts it.
fn server() -> Option<PathBuf> {
    if std::env::var_os("APPIMAGE").is_some() {
        return None; // an AppImage runs from a temporary mount that is gone after it exits
    }
    let name = if cfg!(windows) {
        "guardian-mcp.exe"
    } else {
        "guardian-mcp"
    };
    let path = std::env::current_exe().ok()?.parent()?.join(name);
    path.is_file().then_some(path)
}

fn read(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

fn connected(target: &Target) -> bool {
    let text = read(&target.config);
    match target.format {
        Format::Json(section, _) => files::json_has(text.as_deref(), section),
        Format::CodexToml => files::toml_has(text.as_deref()),
    }
}

pub fn list(app: &tauri::AppHandle) -> Result<Assistants, AssistantFailure> {
    let assistants = all(app)?
        .iter()
        .map(|target| AssistantView {
            id: target.id,
            name: target.name,
            found: target.home.exists() || target.config.exists(),
            connected: connected(target),
            files: target
                .skill
                .iter()
                .chain([&target.config])
                .map(|path| path.display().to_string())
                .collect(),
        })
        .collect();
    Ok(Assistants {
        server: server().map(|path| path.display().to_string()),
        assistants,
    })
}

fn find(app: &tauri::AppHandle, id: &str) -> Result<Target, AssistantFailure> {
    all(app)?
        .into_iter()
        .find(|target| target.id == id)
        .ok_or(AssistantFailure {
            code: "assistant_unavailable",
        })
}

pub fn connect(app: &tauri::AppHandle, id: &str) -> Result<Assistants, AssistantFailure> {
    let target = find(app, id)?;
    let server = server().ok_or(AssistantFailure {
        code: "assistant_server_missing",
    })?;
    let command = server.to_str().ok_or(AssistantFailure {
        code: "assistant_server_missing",
    })?;
    let text = read(&target.config);
    let updated = match target.format {
        Format::Json(section, typed) => {
            files::json_add(text.as_deref(), section, entry(command, typed))
        }
        Format::CodexToml => files::toml_add(text.as_deref(), command),
    }
    .map_err(|_| AssistantFailure {
        code: "assistant_config_unreadable",
    })?;
    let write = || AssistantFailure {
        code: "assistant_write_failed",
    };
    if let Some(skill) = &target.skill {
        fs::create_dir_all(skill.parent().ok_or_else(write)?).map_err(|_| write())?;
        fs::write(skill, SKILL).map_err(|_| write())?;
    }
    // Read again just before writing, so a change the assistant made meanwhile is not lost.
    if read(&target.config) != text {
        return Err(AssistantFailure {
            code: "assistant_config_changed",
        });
    }
    files::write_with_backup(&target.config, &updated).map_err(|_| write())?;
    list(app)
}

pub fn disconnect(app: &tauri::AppHandle, id: &str) -> Result<Assistants, AssistantFailure> {
    let target = find(app, id)?;
    if let Some(text) = read(&target.config) {
        let updated = match target.format {
            Format::Json(section, _) => {
                files::json_remove(&text, section).map_err(|_| AssistantFailure {
                    code: "assistant_config_unreadable",
                })?
            }
            Format::CodexToml => files::toml_remove(&text),
        };
        if let Some(updated) = updated {
            files::write_with_backup(&target.config, &updated).map_err(|_| AssistantFailure {
                code: "assistant_write_failed",
            })?;
        }
    }
    if let Some(skill) = &target.skill
        && read(skill).as_deref() == Some(SKILL)
    {
        let _ = fs::remove_file(skill);
        if let Some(folder) = skill.parent() {
            let _ = fs::remove_dir(folder); // only when empty
        }
    }
    list(app)
}

fn entry(command: &str, typed: bool) -> Json {
    let mut entry = IndexMap::new();
    if typed {
        entry.insert("type".to_owned(), Json::String("stdio".to_owned()));
    }
    entry.insert("command".to_owned(), Json::String(command.to_owned()));
    entry.insert("args".to_owned(), Json::Array(Vec::new()));
    Json::Object(entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_assistant_has_its_own_file_and_skills_go_where_they_are_read() {
        let home = Path::new("/home/a");
        let found = targets(home, &home.join(".config"));
        let ids: Vec<_> = found.iter().map(|target| target.id).collect();
        assert_eq!(
            ids,
            ["claude-code", "claude-desktop", "codex", "cursor", "vscode"]
        );
        assert!(
            found[0]
                .skill
                .as_ref()
                .is_some_and(|skill| skill.ends_with(".claude/skills/vds-guardian/SKILL.md"))
        );
        assert!(found[4].config.ends_with(".config/Code/User/mcp.json"));
        assert!(SKILL.starts_with("---\nname: vds-guardian\n"));
    }
}
