//! Edits of assistants' configuration files (ADR 0026): one `vds-guardian` entry added or removed,
//! everything else kept in its order; the previous file kept as a backup; atomic writes.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

pub const ENTRY: &str = "vds-guardian";
const TOML_HEADER: &str = "[mcp_servers.vds-guardian]";
const TOML_START: &str = "# Added by VDS Guardian (Settings > Assistants); Disconnect removes it.";
const TOML_END: &str = "# End of VDS Guardian.";

/// JSON with its object keys in file order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Json {
    Null(()),
    Bool(bool),
    Number(serde_json::Number),
    String(String),
    Array(Vec<Json>),
    Object(IndexMap<String, Json>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum EditError {
    /// The file is not what it should be (not JSON, not an object, an entry we did not write).
    Unreadable,
}

fn parse(text: Option<&str>) -> Result<IndexMap<String, Json>, EditError> {
    match text.map(str::trim).filter(|text| !text.is_empty()) {
        None => Ok(IndexMap::new()),
        Some(text) => match serde_json::from_str(text) {
            Ok(Json::Object(map)) => Ok(map),
            _ => Err(EditError::Unreadable),
        },
    }
}

fn render(map: &IndexMap<String, Json>) -> Result<String, EditError> {
    serde_json::to_string_pretty(map)
        .map(|text| text + "\n")
        .map_err(|_| EditError::Unreadable)
}

pub fn json_has(text: Option<&str>, section: &str) -> bool {
    parse(text).ok().and_then(|map| match map.get(section) {
        Some(Json::Object(servers)) => Some(servers.contains_key(ENTRY)),
        _ => None,
    }) == Some(true)
}

/// Adds (or replaces) the entry under `section`, creating the section if needed.
pub fn json_add(text: Option<&str>, section: &str, entry: Json) -> Result<String, EditError> {
    let mut map = parse(text)?;
    let servers = map
        .entry(section.to_owned())
        .or_insert_with(|| Json::Object(IndexMap::new()));
    let Json::Object(servers) = servers else {
        return Err(EditError::Unreadable);
    };
    servers.insert(ENTRY.to_owned(), entry);
    render(&map)
}

/// Removes the entry; `None` when there was nothing to remove.
pub fn json_remove(text: &str, section: &str) -> Result<Option<String>, EditError> {
    let mut map = parse(Some(text))?;
    let Some(Json::Object(servers)) = map.get_mut(section) else {
        return Ok(None);
    };
    if servers.shift_remove(ENTRY).is_none() {
        return Ok(None);
    }
    render(&map).map(Some)
}

pub fn toml_has(text: Option<&str>) -> bool {
    text.is_some_and(|text| text.lines().any(|line| line.trim() == TOML_HEADER))
}

fn ours(text: &str) -> Option<(usize, usize)> {
    let start = text.find(TOML_START)?;
    let end = start + text[start..].find(TOML_END)? + TOML_END.len();
    Some((start, end))
}

/// Codex's `config.toml`: our own marked table, appended; a table by that name we did not write
/// is left alone and reported.
pub fn toml_add(text: Option<&str>, command: &str) -> Result<String, EditError> {
    if command.contains(['\'', '\n', '\r']) {
        return Err(EditError::Unreadable);
    }
    let block =
        format!("{TOML_START}\n{TOML_HEADER}\ncommand = '{command}'\nargs = []\n{TOML_END}");
    let text = text.unwrap_or_default();
    if let Some((start, end)) = ours(text) {
        return Ok(format!("{}{block}{}", &text[..start], &text[end..]));
    }
    if toml_has(Some(text)) {
        return Err(EditError::Unreadable);
    }
    let separator = if text.is_empty() || text.ends_with("\n\n") {
        ""
    } else if text.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    Ok(format!("{text}{separator}{block}\n"))
}

pub fn toml_remove(text: &str) -> Option<String> {
    let (start, end) = ours(text)?;
    let before = text[..start].trim_end_matches('\n');
    let after = text[end..].trim_start_matches('\n');
    Some(match (before.is_empty(), after.is_empty()) {
        (true, _) => after.to_owned(),
        (false, true) => format!("{before}\n"),
        (false, false) => format!("{before}\n\n{after}"),
    })
}

/// Writes `text` over `path` atomically, keeping what was there as `<name>.vds-guardian.bak`.
pub fn write_with_backup(path: &Path, text: &str) -> io::Result<()> {
    let parent = path.parent().ok_or_else(|| io::Error::other("no folder"))?;
    fs::create_dir_all(parent)?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| io::Error::other("no name"))?;
    if path.exists() {
        fs::copy(path, parent.join(format!("{name}.vds-guardian.bak")))?;
    }
    let temporary = parent.join(format!(".{name}.vds-guardian.tmp"));
    fs::write(&temporary, text)?;
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> Json {
        Json::Object(IndexMap::from([(
            "command".to_owned(),
            Json::String("C:\\guardian-mcp.exe".to_owned()),
        )]))
    }

    #[test]
    fn json_keeps_every_other_key_in_its_place() -> Result<(), Box<dyn std::error::Error>> {
        let before =
            r#"{"zeta": 1, "mcpServers": {"other": {"command": "x"}}, "alpha": [true, null, 2.5]}"#;
        let added = json_add(Some(before), "mcpServers", entry()).map_err(|_| "add")?;
        assert!(
            added.find("zeta") < added.find("mcpServers")
                && added.find("mcpServers") < added.find("alpha")
        );
        assert!(added.find("\"other\"") < added.find("\"vds-guardian\""));
        assert!(json_has(Some(&added), "mcpServers"));
        let removed = json_remove(&added, "mcpServers")
            .map_err(|_| "remove")?
            .ok_or("nothing removed")?;
        let original: serde_json::Value = serde_json::from_str(before)?;
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&removed)?,
            original
        );
        assert_eq!(json_remove(&removed, "mcpServers"), Ok(None));
        Ok(())
    }

    #[test]
    fn json_that_is_not_an_object_is_left_alone() {
        assert_eq!(
            json_add(Some("[1]"), "servers", entry()),
            Err(EditError::Unreadable)
        );
        assert_eq!(
            json_add(Some("{ broken"), "servers", entry()),
            Err(EditError::Unreadable)
        );
        assert_eq!(
            json_add(Some(r#"{"servers": 3}"#), "servers", entry()),
            Err(EditError::Unreadable)
        );
        assert!(json_add(None, "servers", entry()).is_ok_and(|text| text.contains("vds-guardian")));
    }

    #[test]
    fn toml_adds_its_own_block_and_removes_exactly_it() -> Result<(), Box<dyn std::error::Error>> {
        let before = "model = \"o4\"\n\n[mcp_servers.other]\ncommand = \"x\"\n";
        let added = toml_add(
            Some(before),
            "C:\\Program Files\\VDS Guardian\\guardian-mcp.exe",
        )
        .map_err(|_| "add")?;
        assert!(
            toml_has(Some(&added))
                && added.contains("command = 'C:\\Program Files\\VDS Guardian\\guardian-mcp.exe'")
        );
        let again = toml_add(Some(&added), "/usr/bin/guardian-mcp").map_err(|_| "re-add")?;
        assert_eq!(again.matches(TOML_HEADER).count(), 1);
        assert_eq!(toml_remove(&again).as_deref(), Some(before));
        assert_eq!(
            toml_add(Some("[mcp_servers.vds-guardian]\ncommand = 'mine'\n"), "/x"),
            Err(EditError::Unreadable)
        );
        assert_eq!(toml_add(None, "/it's"), Err(EditError::Unreadable));
        Ok(())
    }

    #[test]
    fn a_write_keeps_the_previous_file() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("mcp.json");
        fs::write(&path, "{}")?;
        write_with_backup(&path, "{\"a\": 1}\n")?;
        assert_eq!(
            fs::read_to_string(dir.path().join("mcp.json.vds-guardian.bak"))?,
            "{}"
        );
        assert_eq!(fs::read_to_string(&path)?, "{\"a\": 1}\n");
        Ok(())
    }
}
