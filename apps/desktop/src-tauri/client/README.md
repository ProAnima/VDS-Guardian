# ProAnima client core

What a ProAnima product says to ProAnima Hub, written once: usage statistics and feedback. The
rules it follows are the areas `statistics` and `feedback` of the product standard
(`standard.areas` in the brand's `tokens/tokens.json`, ids `stat-*` and `fb-*`).

| Here | In the product |
|---|---|
| what may be sent, and when | the settings file and the switch |
| the queue without a network, the session, the update | the background task that calls `beat` |
| the form's limits, its body, the hub's task, its refusals | the form, its texts, the picture and the log |
| what is cut out of a log or a report | writing the log, asking before it is sent |
| | the HTTP client (`Transport`) |

No window, no text for people, no HTTP client, no async runtime. Prices, the licence keys and the
server stay in pas-Hub. There is nothing secret here: products are public, and so is this copy.

## Copying it into a product

Products do not depend on the brand's repository: it is private, and their builds are not.

```
node scripts/client-copy.mjs ../Sketchover/src-tauri/client      # from the brand
node src-tauri/client/check.mjs                                  # in the product, in its checks
```

`BRAND.json` in the copy holds the brand's version and a hash of every file. The copy is never
edited: `check.mjs` fails, and the next copy refuses to replace it. In the product's `Cargo.toml`:

```toml
proanima-client = { path = "client" }
```

The copy is under the licence of the product it is in.

## Statistics

```rust
let hub = Hub::new("sketchover", version);               // the product's id in the brand
let statistics = Statistics::open(hub, &config_dir.join("statistics.json")).source("github");

loop {                                                    // a background task
    let pause = statistics.beat(&http, || settings.consent()).await;
    wait(pause);                                          // or until the person answers
}
statistics.erase();                                       // turned off: after the "no" is saved
statistics.finish(&settings.consent());                   // when the product closes
```

The installer's window may have asked already (`inst-statistics`). The product takes that answer once,
at its start, before the first screen and before the loop above:

```rust
if let Some(choice) = SetupChoice::read(program_dir, settings.setup_handoff) {
    let turned_off = consent.take_setup(choice.statistics); // a "yes" is dated choice.written_at
    settings.save(&consent, choice.written_at);             // setup.handoff: this file is taken
    if turned_off { statistics.erase(); }
}
if !consent.asked { ask(); }                              // the last step of the first run
```

`choice.language` and `choice.theme` are what the person changed there (`inst-handoff`); the product
takes the ones it knows. Whatever the installer said, `!consent.asked` alone decides whether the
product asks.

- Before the answer nothing is recorded, on the disk or in memory. The first `launch` is the one
  after the "yes".
- `Consent::answer` changes the install's number when statistics are turned off. Events recorded
  under one number are never sent under another.
- Offline, events wait in the file: at most 500, none older than seven days, one heartbeat an
  hour. The file exists only while statistics are on.
- 202 and 204 are the hub's "taken"; 400, 413 and 422 drop the events they are about; anything
  else, a redirect or a proxy's 200 included, leaves them waiting. `Retry-After` lengthens the pause.
- The session's length leaves with the next start: closing never waits for the network. If the
  product did not close after all (an update's installer that could not be started), call
  `resume`.
- An event leaves with the version it happened in, also after an update.
- One process owns the file: a product that can run twice opens it in one copy only.

## Feedback

```rust
let form = Form { message, email, about: Some(About { lang, screen, mode: None }), ..Form::default() };
match feedback::send(&hub, &form, &http).await {
    Ok(accepted) => show(accepted.id),
    Err(refused) => explain(refused.code()),              // the text stays in the form
}
```

- `about` adds the version, the system and the architecture too. Leave it `None` until the
  product's form lists them (`fb-meta`).
- The hub's task is always asked for and answered, so the check for a person can be turned on in
  the console for any product at any time.
- A form that may have arrived is not sent again by itself: that would mail it twice.
- `redact` goes over a log or a report before the person sees it. It cannot know the names of the
  computer and the account; give them to `redact_names`, which cuts them too.

## The transport

One function over the HTTP client the product already has. With `reqwest`:

```rust
impl Transport for Http {
    async fn send(&self, request: Request) -> Result<Reply, Unreachable> {
        let method = request.method.parse().map_err(|_| Unreachable)?;
        let mut call = self.0.request(method, &request.url).timeout(request.timeout).body(request.body);
        for (name, value) in request.headers {
            call = call.header(name, value);
        }
        let mut reply = call.send().await.map_err(|_| Unreachable)?;
        let retry_after = reply.headers().get("Retry-After").and_then(|v| v.to_str().ok()?.parse().ok());
        let mut body = Vec::new();
        while let Some(part) = reply.chunk().await.map_err(|_| Unreachable)? {
            body.extend_from_slice(&part);
            if body.len() > MAX_REPLY_BYTES {
                return Err(Unreachable);
            }
        }
        Ok(Reply { status: reply.status().as_u16(), retry_after, body })
    }
}
```

The client must not follow redirects (`redirect::Policy::none()`). A `User-Agent`, if it sends one,
names the product and nothing about the computer. Do not log its errors with the address or the body.

## Other languages

`vectors/` holds the examples every implementation checks: the hub's task (`human.json`), the
addresses and refusals of the form (`feedback.json`), what redaction leaves (`redact.json`), the
installer's file and what its answer does to the one the product has (`setup.json`).
Nearspan (Go, Dart), Arkvory (TypeScript) and Plotale (Kotlin) keep their own code and test it
against them.

## Tests

```
cd client
cargo test --locked
cargo clippy --locked --all-targets
```

These run in the brand. A copy has no `Cargo.lock` (the product's own rules there), so there the
crate is tested as a part of the product.

## Dependencies

| Crate | For | Licence |
|---|---|---|
| `serde` 1, `serde_json` 1 | the requests, the answers, the queue's file | MIT OR Apache-2.0 |
| `sha2` 0.10 | the hub's task | MIT OR Apache-2.0 |
| `uuid` 1 | the install's number, the form's boundary | Apache-2.0 OR MIT |
