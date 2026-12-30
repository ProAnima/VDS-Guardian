//! What is cut out of a log or a crash report.

use std::net::{IpAddr, SocketAddr};

const USER_FOLDERS: [&str; 2] = ["users", "home"];
/// As a path writes them, as JSON and `{:?}` do, and percent-encoded.
const SEPARATORS: [&str; 5] = ["\\\\", "\\", "/", "%5c", "%2f"];
/// The last part of a name, so `access_token` and `X-Api-Token` too. `key` is one only with a word
/// before it or as `key=…`: alone it is too common (`key: Enter`).
const SECRET_NAMES: [&str; 8] = [
    "token",
    "apikey",
    "secret",
    "password",
    "passwd",
    "passkey",
    "authorization",
    "cookie",
];
const SCHEMES: [&str; 4] = ["bearer", "basic", "digest", "token"];

/// Cuts out what could name the person or open something of theirs: the names of user folders,
/// mail and network addresses, links past their host, magnet links, what follows the name of a
/// password or a token, and long runs that look like keys. Places in the code stay readable.
///
/// It does not know the names of the computer and the account: see [`redact_names`].
#[must_use]
pub fn redact(text: &str) -> String {
    text.split_inclusive('\n').map(line).collect()
}

/// [`redact`], and also the names only the product can tell: the computer's, the account's.
/// They are found as whole words in any case; one of a letter or two is not looked for.
#[must_use]
pub fn redact_names(text: &str, names: &[&str]) -> String {
    let mut out = redact(text);
    for name in names.iter().map(|name| name.trim()) {
        // `user` and `name` are this module's own marks, and nobody's name.
        let common = ["user", "name"].contains(&name.to_ascii_lowercase().as_str());
        if name.chars().count() > 2 && !common {
            out = without(&out, name);
        }
    }
    out
}

fn without(text: &str, name: &str) -> String {
    let same = |rest: &str| {
        let mut chars = rest.chars();
        let mut length = 0;
        for wanted in name.chars() {
            let c = chars.next()?;
            if !c.to_lowercase().eq(wanted.to_lowercase()) {
                return None;
            }
            length += c.len_utf8();
        }
        let whole = !chars.next().is_some_and(char::is_alphanumeric);
        whole.then_some(length)
    };
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut inside = false;
    while let Some(c) = rest.chars().next() {
        if let Some(length) = (!inside).then(|| same(rest)).flatten() {
            out.push_str("<name>");
            rest = &rest[length..];
        } else {
            out.push(c);
            inside = c.is_alphanumeric();
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// What the words so far say of the next one.
#[derive(Clone, Copy, PartialEq)]
enum Next {
    Plain,
    /// A secret's name; its `:` or `=` has not come yet.
    Named,
    Secret,
    /// `Bearer` or `Basic` without a name before it: a secret, if it looks like one.
    Credential,
}

fn line(line: &str) -> String {
    let line = user_folders(line);
    let mut out = String::with_capacity(line.len());
    let (mut from, mut next) = (0, Next::Plain);
    for (at, c) in line.char_indices() {
        if at < from {
            continue; // inside a quoted secret
        }
        if c.is_whitespace() || matches!(c, '"' | '\'' | '(' | ')' | '<' | '>' | ',') {
            next = words(&mut out, &line[from..at], next);
            out.push(c);
            from = at + c.len_utf8();
            if next == Next::Secret && matches!(c, '"' | '\'') {
                // A quoted secret may hold spaces: it goes up to its closing quote.
                if let Some(length) = line[from..].find(c).filter(|length| *length > 0) {
                    out.push('…');
                    from += length;
                    next = Next::Plain;
                }
            }
        }
    }
    words(&mut out, &line[from..], next);
    out
}

/// A query without its host is several words; a link is one.
fn words(out: &mut String, text: &str, mut next: Next) -> Next {
    if text.contains("://") || text.starts_with("magnet:") {
        return push(out, text, next);
    }
    for part in text.split_inclusive(['?', '&', ';']) {
        let body = part.trim_end_matches(['?', '&', ';']);
        let secret = next == Next::Secret;
        next = push(out, body, next);
        let end = &part[body.len()..];
        out.push_str(end);
        if secret && end.starts_with(';') {
            // `Cookie: a=1; b=2`: the next pair belongs to the same header.
            next = Next::Secret;
        }
    }
    next
}

fn is_secret(name: &str) -> bool {
    let name = name
        .trim_matches(|c: char| !c.is_ascii_alphanumeric())
        .to_ascii_lowercase();
    let last = name.rsplit(['_', '-', '.']).next().unwrap_or_default();
    SECRET_NAMES.contains(&last) || (last == "key" && last != name)
}

fn push(out: &mut String, text: &str, next: Next) -> Next {
    if text.is_empty() {
        return next;
    }
    let lower = text.to_ascii_lowercase();
    match next {
        Next::Named | Next::Secret if text.trim_matches([':', '=', '\\']).is_empty() => {
            out.push_str(text);
            return Next::Secret;
        }
        Next::Secret if SCHEMES.contains(&lower.as_str()) => {
            out.push_str(text);
            return next;
        }
        Next::Secret => {
            out.push('…');
            return Next::Plain;
        }
        Next::Credential if text.len() > 7 && text.bytes().any(|b| b.is_ascii_digit()) => {
            out.push('…');
            return Next::Plain;
        }
        _ => {}
    }
    if lower == "bearer" || lower == "basic" {
        out.push_str(text);
        return Next::Credential;
    }
    if let Some((name, value)) = text.split_once(['=', ':']) {
        let key = text[name.len()..].starts_with('=')
            && name.trim_start_matches('-').eq_ignore_ascii_case("key");
        // `Token::new` and `token:/path` are code and a place.
        if (key || is_secret(name)) && !value.starts_with([':', '/']) {
            out.push_str(&text[..=name.len()]);
            if value.is_empty() {
                return Next::Secret;
            }
            out.push('…');
            return Next::Plain;
        }
    }
    // `address=203.0.113.7`, as a log writes its fields.
    match text.split_once('=') {
        Some((name, value)) if is_network_address(value) => {
            out.push_str(name);
            out.push_str("=<ip>");
        }
        _ => out.push_str(&word(text)),
    }
    if is_secret(text) {
        Next::Named
    } else {
        Next::Plain
    }
}

/// The length of the separator `text` starts with, or 0.
fn separator(text: &str) -> usize {
    SEPARATORS
        .iter()
        .find(|separator| text.starts_with(**separator))
        .map_or(0, |separator| separator.len())
}

/// The length of `\Users\` or `/home/` at the start of `text`, which is in lower case.
fn folder(text: &str) -> Option<usize> {
    let first = separator(text);
    let word = USER_FOLDERS
        .iter()
        .find(|word| first > 0 && text[first..].starts_with(**word))?;
    let second = separator(&text[first + word.len()..]);
    (second > 0).then_some(first + word.len() + second)
}

/// `C:\Users\<name>\…`, `/home/<name>/…`, `/Users/<name>/…`, in any case.
fn user_folders(line: &str) -> String {
    // ASCII only, so every byte stays where it was.
    let lower = line.to_ascii_lowercase();
    let mut out = String::with_capacity(line.len());
    let (mut copied, mut at) = (0, 0);
    while let Some(i) = lower[at..].find(['\\', '/', '%']) {
        at += i;
        let Some(length) = folder(&lower[at..]) else {
            at += 1;
            continue;
        };
        at += length;
        out.push_str(&line[copied..at]);
        let end = name_end(&lower[at..]);
        if end > 0 {
            out.push_str("<user>");
        }
        at += end;
        copied = at;
    }
    out.push_str(&line[copied..]);
    out
}

/// Where the name at the start of `rest` ends. A name may hold spaces and an apostrophe: it ends
/// at the next separator or quote, unless that is far off or belongs to another path; then at the
/// next space or colon.
fn name_end(rest: &str) -> usize {
    if rest.starts_with("<user>") {
        return "<user>".len();
    }
    let ends = |at: usize, c: char| {
        matches!(c, '"' | '\r' | '\n')
            || separator(&rest[at..]) > 0
            || (c == '\'' && !rest[at + 1..].starts_with(char::is_alphanumeric))
    };
    let end = rest
        .char_indices()
        .take(65)
        .find(|(at, c)| ends(*at, *c))
        .map(|(at, _)| at);
    let end = end.or_else(|| (rest.chars().take(65).count() < 65).then_some(rest.len()));
    match end {
        Some(end) if !rest[..end].contains(':') => end,
        _ => rest.find([' ', ':', '\r', '\n', ')']).unwrap_or(rest.len()),
    }
}

fn is_network_address(word: &str) -> bool {
    let word = word.trim_end_matches(['.', ':']);
    let bare = word.trim_start_matches('[').trim_end_matches(']');
    let ip = bare
        .parse::<IpAddr>()
        .ok()
        .or_else(|| word.parse::<SocketAddr>().ok().map(|address| address.ip()));
    // This computer's own is nobody's.
    ip.is_some_and(|ip| !ip.is_loopback() && !ip.is_unspecified())
}

fn word(word: &str) -> String {
    if word.to_ascii_lowercase().starts_with("magnet:") {
        return "magnet:…".into();
    }
    if let Some((scheme, rest)) = word.split_once("://") {
        let host = rest.split(['/', '?', '#', '\\']).next().unwrap_or_default();
        let host = host.rsplit('@').next().unwrap_or_default();
        return format!("{scheme}://{host}/…");
    }
    if is_network_address(word) {
        return "<ip>".into();
    }
    if word.contains('@') && word.contains('.') && !word.starts_with('@') {
        return "…@…".into();
    }
    // A JWT and a bot's token have `.` and `:` between their parts.
    let run = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    let is_key = |part: &str| {
        part.len() >= 24
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_=+/".contains(&b))
            && part.bytes().any(|b| b.is_ascii_digit())
            && part.bytes().any(|b| b.is_ascii_alphabetic())
    };
    if !run.contains("::") && run.split(['.', ':']).any(is_key) {
        return word.replace(run, "…");
    }
    word.to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    #[test]
    fn nothing_personal_survives_and_code_stays_readable() {
        let cases: Vec<Value> =
            serde_json::from_str(include_str!("../vectors/redact.json")).unwrap();
        assert!(!cases.is_empty());
        for case in cases {
            let given = case["text"].as_str().unwrap();
            let clean = redact(given);
            assert_eq!(clean, case["clean"].as_str().unwrap(), "{given}");
            assert_eq!(redact(&clean), clean, "twice: {given}");
        }
    }

    #[test]
    fn names_the_product_tells_are_cut_as_whole_words() {
        let names = ["DESKTOP-IVANP", "Яна", "user", "me"];
        let given = "host desktop-ivanp, \\\\DESKTOP-IVANP\\share, ЯНА, Янаул, C:\\Users\\x\\me";
        let clean = redact_names(given, &names);
        assert_eq!(
            clean,
            "host <name>, \\\\<name>\\share, <name>, Янаул, C:\\Users\\<user>\\me"
        );
        assert_eq!(redact_names(&clean, &names), clean);
    }

    /// One line of a JSON log may be the whole file.
    #[test]
    fn a_long_line_takes_no_longer_than_many_short_ones() {
        let path = r"C:\Users\olga\Videos\film.mkv ";
        let line = path.repeat((2 << 20) / path.len());
        let started = std::time::Instant::now();
        assert!(!redact(&line).contains("olga"));
        // Quadratic, it took a minute.
        assert!(started.elapsed().as_secs() < 10);
    }
}
