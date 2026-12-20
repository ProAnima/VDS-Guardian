use std::process::Command;

/// One line of `git` output, or nothing when git or the repository is not there.
fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let line = text.trim();
    (output.status.success() && !line.is_empty()).then(|| line.to_owned())
}

/// The build number shown beside the version (`about-version`): the commit's short hash.
fn build_number() -> String {
    let commit = std::env::var("GITHUB_SHA")
        .ok()
        .or_else(|| git(&["rev-parse", "HEAD"]))
        .unwrap_or_default();
    commit
        .chars()
        .filter(char::is_ascii_hexdigit)
        .take(7)
        .collect()
}

fn main() {
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    // HEAD's log grows with every commit, checkout and reset, so the number follows the commit.
    if let Some(dir) = git(&["rev-parse", "--absolute-git-dir"]) {
        println!("cargo:rerun-if-changed={dir}/logs/HEAD");
    }
    println!("cargo:rustc-env=VDS_GUARDIAN_BUILD={}", build_number());
    tauri_build::build();
}
