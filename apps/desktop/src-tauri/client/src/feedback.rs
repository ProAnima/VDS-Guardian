//! A message to the studio (`fb-*`): sent only when the person presses "Send", whatever they
//! answered about statistics.

use std::fmt::Write as _;

use serde::Serialize;
use serde_json::Value;

use crate::hub::{arch, os, Hub, Request, Transport};
use crate::human;

// The hub's own limits (pas-Hub, `feedback::form`).
pub const MAX_MESSAGE_CHARS: usize = 20_000;
pub const MAX_EMAIL_BYTES: usize = 254;
pub const MAX_PICTURES: usize = 6;
pub const MAX_PICTURE_BYTES: usize = 8 << 20;
pub const MAX_LOGS: usize = 4;
pub const MAX_LOG_BYTES: usize = 2 << 20;
pub const MAX_TOTAL_BYTES: usize = 15 << 20;
/// What the hub takes of each of [`About`]'s values; a longer one is cut.
const MAX_ABOUT_CHARS: usize = 100;

/// The form as the person filled it.
#[derive(Clone, Debug, Default)]
pub struct Form {
    pub message: String,
    /// Where an answer goes; may be empty.
    pub email: String,
    pub about: Option<About>,
    /// PNG, JPEG, WebP or GIF, told by their bytes.
    pub pictures: Vec<Vec<u8>>,
    pub logs: Vec<Log>,
}

/// What goes with the text besides the version, the system and the architecture. The form has to
/// list all of it (`fb-meta`); a product whose form does not leaves [`Form::about`] empty.
#[derive(Clone, Debug, Default, Serialize)]
pub struct About {
    /// The interface's language.
    pub lang: String,
    /// The screen the form was opened from.
    pub screen: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
}

/// A log or a report the person agreed to attach. Pass it through [`crate::redact()`] before it is
/// shown to them.
#[derive(Clone, Debug)]
pub struct Log {
    /// Letters, digits, `.`, `-` and `_`.
    pub name: String,
    pub text: String,
}

/// Why the form was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    MessageRequired,
    MessageTooLong,
    EmailInvalid,
    TooManyFiles,
    /// A picture of another kind, or a file name that is not plain.
    FileType,
    FileTooLarge,
    /// Everything together is over [`MAX_TOTAL_BYTES`].
    TooLarge,
    /// Too many messages; seconds to wait, when the hub said.
    RateLimited(Option<u64>),
    /// The studio does not take messages here now.
    Unavailable,
    /// The network, or an answer that is not the hub's. The message may have arrived.
    Failed,
}

impl Refused {
    /// The hub's code of it; `feedback.failed` is this crate's own.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::MessageRequired => "feedback.message_required",
            Self::MessageTooLong => "feedback.message_too_long",
            Self::EmailInvalid => "feedback.email_invalid",
            Self::TooManyFiles => "feedback.too_many_files",
            Self::FileType => "feedback.file_type",
            Self::FileTooLarge => "feedback.file_too_large",
            Self::TooLarge => "feedback.too_large",
            Self::RateLimited(_) => "feedback.rate_limited",
            Self::Unavailable => "feedback.disabled",
            Self::Failed => "feedback.failed",
        }
    }
}

/// The hub took the message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accepted {
    /// The number to show (`fb-result`). `None` if the answer did not carry a readable one.
    pub id: Option<String>,
}

fn picture_type(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("image/png", "png"))
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("image/jpeg", "jpg"))
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some(("image/webp", "webp"))
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(("image/gif", "gif"))
    } else {
        None
    }
}

/// One plain address: no name, no second one, nothing that could start a header.
fn is_email(text: &str) -> bool {
    let Some((name, domain)) = text.split_once('@') else {
        return false;
    };
    let label = |label: &str| {
        (1..=63).contains(&label.len())
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_alphanumeric() || c == '-')
    };
    text.len() <= MAX_EMAIL_BYTES
        && (1..=64).contains(&name.len())
        && name.split('.').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_alphanumeric() || "!#$%&'*+-/=?^_`{|}~".contains(c))
        })
        && domain.contains('.')
        && domain.split('.').all(label)
}

fn is_file_name(name: &str) -> bool {
    (1..=80).contains(&name.len())
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// The checks the hub makes, before anything leaves: the interface is not trusted either.
///
/// # Errors
/// The first thing that is wrong.
pub fn check(form: &Form) -> Result<(), Refused> {
    let message = form.message.trim();
    if message.is_empty() {
        return Err(Refused::MessageRequired);
    }
    if message.chars().count() > MAX_MESSAGE_CHARS {
        return Err(Refused::MessageTooLong);
    }
    let email = form.email.trim();
    if !email.is_empty() && !is_email(email) {
        return Err(Refused::EmailInvalid);
    }
    if form.pictures.len() > MAX_PICTURES || form.logs.len() > MAX_LOGS {
        return Err(Refused::TooManyFiles);
    }
    if form.pictures.iter().any(|p| p.len() > MAX_PICTURE_BYTES)
        || form.logs.iter().any(|l| l.text.len() > MAX_LOG_BYTES)
    {
        return Err(Refused::FileTooLarge);
    }
    if form.pictures.iter().any(|p| picture_type(p).is_none())
        || form.logs.iter().any(|l| !is_file_name(&l.name))
    {
        return Err(Refused::FileType);
    }
    let files = form
        .pictures
        .iter()
        .map(Vec::len)
        .chain(form.logs.iter().map(|l| l.text.len()));
    // The hub counts the fields, not the lines between them.
    if message.len() + files.sum::<usize>() > MAX_TOTAL_BYTES - (20 << 10) {
        return Err(Refused::TooLarge);
    }
    Ok(())
}

#[derive(Serialize)]
struct Meta<'a> {
    version: &'a str,
    os: &'static str,
    arch: &'static str,
    #[serde(flatten)]
    about: &'a About,
}

/// `multipart/form-data`, written here so that no product needs its HTTP client's own.
struct Multipart {
    boundary: String,
    body: Vec<u8>,
}

impl Multipart {
    fn part(&mut self, name: &str, file: Option<(&str, &str)>, content: &[u8]) {
        let mut head = format!(
            "--{}\r\nContent-Disposition: form-data; name=\"{name}\"",
            self.boundary
        );
        if let Some((file_name, content_type)) = file {
            let _ = write!(
                head,
                "; filename=\"{file_name}\"\r\nContent-Type: {content_type}"
            );
        }
        self.body.extend_from_slice(head.as_bytes());
        self.body.extend_from_slice(b"\r\n\r\n");
        self.body.extend_from_slice(content);
        self.body.extend_from_slice(b"\r\n");
    }
}

fn request(hub: &Hub, form: &Form) -> Request {
    // 122 random bits: no content can hold the boundary but by a chance of one in 2^122.
    let boundary = format!("proanima-{}", uuid::Uuid::new_v4().simple());
    let mut parts = Multipart {
        boundary,
        body: Vec::new(),
    };
    parts.part("message", None, form.message.trim().as_bytes());
    let email = form.email.trim();
    if !email.is_empty() {
        parts.part("email", None, email.as_bytes());
    }
    if let Some(about) = &form.about {
        let cut = |text: &str| text.chars().take(MAX_ABOUT_CHARS).collect();
        let about = &About {
            lang: cut(&about.lang),
            screen: cut(&about.screen),
            mode: about.mode.as_deref().map(cut),
        };
        let meta = Meta {
            version: hub.version(),
            os: os(),
            arch: arch(),
            about,
        };
        parts.part("meta", None, &serde_json::to_vec(&meta).unwrap_or_default());
    }
    for (i, picture) in form.pictures.iter().enumerate() {
        let (content_type, extension) = picture_type(picture).unwrap_or(("image/png", "png"));
        parts.part(
            "screenshot",
            Some((&format!("screenshot-{}.{extension}", i + 1), content_type)),
            picture,
        );
    }
    for log in &form.logs {
        parts.part(
            "log",
            Some((&log.name, "text/plain; charset=utf-8")),
            log.text.as_bytes(),
        );
    }
    let Multipart { boundary, mut body } = parts;
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    // A minute, and a second more for every 64 KB: the largest form still goes over a slow line.
    let seconds = 60 + (body.len() as u64 >> 16);
    let mut request = hub.request("POST", "feedback", seconds);
    request.headers.push((
        "Content-Type",
        format!("multipart/form-data; boundary={boundary}"),
    ));
    request.body = body;
    request
}

/// Sends the form. It is sent once more only when the hub refused the answer to its task, which it
/// does before reading the message: a form that may have arrived is never repeated.
///
/// # Errors
/// Why the form was not taken; the product keeps the text and offers to try again.
pub async fn send<T: Transport>(
    hub: &Hub,
    form: &Form,
    transport: &T,
) -> Result<Accepted, Refused> {
    check(form)?;
    let form = request(hub, form);
    let mut again = true;
    loop {
        let mut request = form.clone();
        // Asked every time: a form refused for the lack of an answer may be cut off half sent,
        // and then the refusal itself is lost.
        let task = transport.send(hub.request("GET", "challenge", 20)).await;
        let task = task.unwrap_or_default();
        if task.status == 200 {
            if let Some(answer) = human::answer(&task.body).await {
                request.headers.push(("X-Human", answer));
            }
        }
        let reply = transport.send(request).await.map_err(|_| Refused::Failed)?;
        let body: Value = serde_json::from_slice(&reply.body).unwrap_or_default();
        if reply.status == 202 {
            let id = body["id"].as_str().filter(|id| {
                (1..=64).contains(&id.len())
                    && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            });
            return Ok(Accepted {
                id: id.map(str::to_owned),
            });
        }
        let code = body["error"]["code"].as_str().unwrap_or_default();
        if code == "human.invalid" && std::mem::take(&mut again) {
            continue;
        }
        // The hub wants an answer and gave no task: that is about the task, not the studio.
        if code == "human.required" && task.status != 200 {
            return Err(match task.status {
                429 => Refused::RateLimited(task.retry_after),
                _ => Refused::Failed,
            });
        }
        return Err(refusal(reply.status, code, reply.retry_after));
    }
}

/// The hub's codes and nothing else of its answer: the rest may be a proxy's.
fn refusal(status: u16, code: &str, retry_after: Option<u64>) -> Refused {
    match (status, code) {
        (_, "feedback.message_required") => Refused::MessageRequired,
        (_, "feedback.message_too_long") => Refused::MessageTooLong,
        (_, "feedback.email_invalid") => Refused::EmailInvalid,
        (_, "feedback.too_many_files") => Refused::TooManyFiles,
        (_, "feedback.file_type") => Refused::FileType,
        (_, "feedback.file_too_large") => Refused::FileTooLarge,
        (_, "feedback.too_large") => Refused::TooLarge,
        (429, _) => Refused::RateLimited(retry_after),
        (403 | 404 | 503, _) | (_, "feedback.disabled" | "feedback.send_failed") => {
            Refused::Unavailable
        }
        _ => Refused::Failed,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use serde_json::json;

    use super::*;
    use crate::hub::{Reply, Unreachable};

    fn form(message: &str) -> Form {
        Form {
            message: message.into(),
            ..Form::default()
        }
    }

    fn png() -> Vec<u8> {
        b"\x89PNG\r\n\x1a\nrest".to_vec()
    }

    #[test]
    fn the_examples_every_language_checks() {
        let cases: Value = serde_json::from_str(include_str!("../vectors/feedback.json")).unwrap();
        for case in cases["email"].as_array().unwrap() {
            let given = case["email"].as_str().unwrap();
            assert_eq!(json!(is_email(given)), case["ok"], "{given}");
        }
        for case in cases["refusals"].as_array().unwrap() {
            let status = u16::try_from(case["status"].as_u64().unwrap()).unwrap();
            let refused = refusal(status, case["code"].as_str().unwrap(), None);
            assert_eq!(json!(refused.code()), case["means"], "{case}");
        }
    }

    #[test]
    fn the_limits_are_the_hubs() {
        assert_eq!(check(&form(" \n ")), Err(Refused::MessageRequired));
        assert_eq!(check(&form(&"я".repeat(MAX_MESSAGE_CHARS))), Ok(()));
        assert_eq!(
            check(&form(&"я".repeat(MAX_MESSAGE_CHARS + 1))),
            Err(Refused::MessageTooLong)
        );
        let with = |pictures: Vec<Vec<u8>>| {
            check(&Form {
                pictures,
                ..form("x")
            })
        };
        assert_eq!(with(vec![png(); 6]), Ok(()));
        assert_eq!(with(vec![png(); 7]), Err(Refused::TooManyFiles));
        assert_eq!(with(vec![b"<svg/>".to_vec()]), Err(Refused::FileType));
        let mut large = png();
        large.resize(MAX_PICTURE_BYTES, 0);
        assert_eq!(with(vec![large.clone()]), Ok(()));
        assert_eq!(
            with(vec![large.clone(), large.clone()]),
            Err(Refused::TooLarge)
        );
        large.push(0);
        assert_eq!(with(vec![large]), Err(Refused::FileTooLarge));
        for name in ["", ".env", "a/b.txt", "a\"b.txt", "a\r\nX: y"] {
            let logs = vec![Log {
                name: name.into(),
                text: "x".into(),
            }];
            assert_eq!(
                check(&Form { logs, ..form("x") }),
                Err(Refused::FileType),
                "{name:?}"
            );
        }
    }

    #[test]
    fn the_body_has_what_the_person_gave_and_what_the_form_lists() {
        let hub = Hub::new("demo", "1.2.3");
        let text = |form: &Form| String::from_utf8_lossy(&request(&hub, form).body).into_owned();
        let bare = text(&form("  Стрелка  "));
        assert_eq!(
            bare.matches("Content-Disposition").count(),
            1,
            "no meta unless asked"
        );
        assert!(bare.contains("name=\"message\"\r\n\r\nСтрелка\r\n"));
        let full = text(&Form {
            email: " me@example.com ".into(),
            about: Some(About {
                lang: "ru".into(),
                screen: "about".into(),
                mode: None,
            }),
            pictures: vec![png()],
            logs: vec![Log {
                name: "app.log".into(),
                text: "line".into(),
            }],
            ..form("x")
        });
        assert!(full.contains("name=\"email\"\r\n\r\nme@example.com\r\n"));
        assert!(full.contains("\"version\":\"1.2.3\"") && full.contains("\"screen\":\"about\""));
        assert!(!full.contains("mode"));
        assert!(full.contains("filename=\"screenshot-1.png\"\r\nContent-Type: image/png\r\n\r\n"));
        assert!(full.contains("filename=\"app.log\""));
        assert!(full.ends_with("--\r\n"));
        let long = text(&Form {
            about: Some(About {
                screen: "щ".repeat(20_000),
                ..About::default()
            }),
            ..form("x")
        });
        assert_eq!(long.matches('щ').count(), MAX_ABOUT_CHARS);
    }

    #[test]
    fn a_large_form_has_the_time_to_leave() {
        let hub = Hub::new("demo", "1");
        assert_eq!(request(&hub, &form("x")).timeout.as_secs(), 60);
        let mut picture = png();
        picture.resize(MAX_PICTURE_BYTES, 0);
        let form = Form {
            pictures: vec![picture],
            ..form("x")
        };
        // 8 MiB over a line of 1 Mbit/s take 67 seconds.
        assert!(request(&hub, &form).timeout.as_secs() > 120);
    }

    /// Answers the task and then each form in turn.
    struct FakeHub {
        task: u16,
        answers: Mutex<Vec<(u16, Value)>>,
        human: Mutex<Vec<bool>>,
    }

    impl FakeHub {
        fn new(task: u16, answers: &[(u16, Value)]) -> Self {
            let answers = Mutex::new(answers.iter().rev().cloned().collect());
            Self {
                task,
                answers,
                human: Mutex::new(Vec::new()),
            }
        }
        fn send(&self) -> Result<Accepted, Refused> {
            let (hub, form) = (Hub::new("demo", "1"), form("x"));
            crate::tests::run(send(&hub, &form, self))
        }
    }

    impl Transport for FakeHub {
        async fn send(&self, request: Request) -> Result<Reply, Unreachable> {
            if request.method == "GET" {
                assert!(request.url.ends_with("/v1/demo/challenge"));
                let cases: Value =
                    serde_json::from_str(include_str!("../vectors/human.json")).unwrap();
                let body = serde_json::to_vec(&cases[0]["task"]).unwrap();
                return Ok(Reply {
                    status: self.task,
                    body,
                    ..Reply::default()
                });
            }
            self.human
                .lock()
                .unwrap()
                .push(request.headers.iter().any(|(name, _)| *name == "X-Human"));
            let (status, body) = self.answers.lock().unwrap().pop().ok_or(Unreachable)?;
            Ok(Reply {
                status,
                body: serde_json::to_vec(&body).unwrap(),
                ..Reply::default()
            })
        }
    }

    fn error(code: &str) -> Value {
        json!({ "error": { "code": code, "params": {} } })
    }

    #[test]
    fn the_answer_to_the_task_goes_with_the_form() {
        let taken = (202, json!({ "id": "f-12" }));
        let hub = FakeHub::new(200, std::slice::from_ref(&taken));
        assert_eq!(
            hub.send(),
            Ok(Accepted {
                id: Some("f-12".into())
            })
        );
        assert_eq!(*hub.human.lock().unwrap(), [true]);
        // A project without tasks still takes the form.
        let hub = FakeHub::new(404, std::slice::from_ref(&taken));
        assert!(hub.send().is_ok());
        assert_eq!(*hub.human.lock().unwrap(), [false]);
        // A used or late answer: one more, with a new task.
        let late = (403, error("human.invalid"));
        assert!(FakeHub::new(200, &[late.clone(), taken]).send().is_ok());
        let hub = FakeHub::new(200, &[late.clone(), late.clone(), late]);
        assert_eq!(hub.send(), Err(Refused::Unavailable));
        assert_eq!(hub.human.lock().unwrap().len(), 2, "and no more than one");
        // No task to be had: too many forms from this address, or the network.
        let required = (403, error("human.required"));
        for (task, refused) in [
            (429, Refused::RateLimited(None)),
            (503, Refused::Failed),
            (200, Refused::Unavailable),
        ] {
            let hub = FakeHub::new(task, std::slice::from_ref(&required));
            assert_eq!(hub.send(), Err(refused), "{task}");
        }
    }

    #[test]
    fn a_form_that_may_have_arrived_is_not_repeated() {
        for answers in [
            vec![],
            vec![(502, Value::Null)],
            vec![(200, Value::Null)],
            vec![(302, Value::Null)],
        ] {
            let hub = FakeHub::new(200, &answers);
            assert_eq!(hub.send(), Err(Refused::Failed));
            assert_eq!(hub.human.lock().unwrap().len(), 1);
        }
        let hub = FakeHub::new(200, &[(202, json!({ "id": "<script>" }))]);
        assert_eq!(
            hub.send(),
            Ok(Accepted { id: None }),
            "taken, only the number is unreadable"
        );
    }
}
