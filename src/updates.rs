//! GitHub release check (port of `Common/Updates/{AppUpdateService,
//! GitHubReleaseClient,UpdateChannel,UpdateCheckResult}.cs`).
//!
//! Upstream queries the original .NET repository's releases, filters drafts,
//! picks the newest tag parsing as a version on the selected channel
//! (Prerelease includes pre-releases, Release does not), and reports
//! Available / UpToDate / Unavailable. This port queries its own releases
//! repository instead — pointing at upstream would advertise the original WPF
//! application — and only reports `Available` when the newest release is
//! strictly newer than this build's `CARGO_PKG_VERSION`. The in-place
//! installer (`IUpdateInstaller`) is deliberately NOT ported — the README
//! documents that — so a result that "can install" upstream only means "a
//! newer release with a download exists" here, and the About dialog links to
//! the release page.
//!
//! The check runs off the UI thread (a worker thread + `mpsc` channel) with a
//! 10s timeout like upstream's `HttpClient`. It uses `curl.exe` on Windows
//! (always present) instead of a new HTTP crate, keeping the dependency tree
//! unchanged. Failures are soft: network errors, missing curl, bad JSON, or a
//! disabled check all surface as `Unavailable`, never as an error popup.

use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, Receiver},
    thread,
};

use eframe::egui;

use crate::settings::UpdateChannel;

/// Releases of this port. Upstream's API is deliberately not queried: its
/// 2.x tags would always compare newer than this crate's 0.x version and
/// send users off to download the original WPF application.
const RELEASES_API: &str = "https://api.github.com/repos/aufkrawall/nvoxide/releases";
const RELEASES_PAGE: &str = "https://github.com/aufkrawall/nvoxide/releases";

/// A parsed GitHub release relevant to the update check.
#[derive(Debug, Clone)]
pub struct UpdateRelease {
    pub version: [u64; 4],
    pub version_text: String,
    pub prerelease: bool,
    pub page_url: String,
    pub has_package: bool,
}

/// Outcome of one update check, mirroring `UpdateCheckResult`.
#[derive(Debug, Clone)]
pub enum UpdateStatus {
    /// A newer release exists on this channel.
    Available(UpdateRelease),
    /// Already on the newest release for this channel.
    UpToDate(UpdateRelease),
    /// No information (network off, disabled, parse failure, ...).
    Unavailable(String),
}

impl UpdateStatus {
    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available(_))
    }

    pub fn latest(&self) -> Option<&UpdateRelease> {
        match self {
            Self::Available(release) | Self::UpToDate(release) => Some(release),
            Self::Unavailable(_) => None,
        }
    }

    pub fn message(&self) -> String {
        match self {
            Self::Available(release) => {
                if release.has_package {
                    format!(
                        "Version {} is available — open the releases page to download it.",
                        release.version_text
                    )
                } else {
                    format!(
                        "Version {} is available but has no downloadable package.",
                        release.version_text
                    )
                }
            }
            Self::UpToDate(release) => {
                format!(
                    "You are on the latest version for this channel ({}).",
                    release.version_text
                )
            }
            Self::Unavailable(reason) => reason.clone(),
        }
    }
}

/// Current executable version as `[major, minor, build, revision]`.
#[allow(dead_code)] // informational helper; the check compares internally
pub fn current_version() -> [u64; 4] {
    let raw = env!("CARGO_PKG_VERSION");
    parse_version(raw).unwrap_or([0, 0, 0, 0])
}

#[allow(dead_code)] // the About dialog links per-release URLs instead
pub fn releases_page() -> &'static str {
    RELEASES_PAGE
}

/// Starts an update check on a worker thread; the result arrives on the
/// returned channel. Never blocks the caller.
pub fn check_async(channel: UpdateChannel, ctx: &egui::Context) -> Receiver<UpdateStatus> {
    run_async(ctx, move || check_blocking(channel))
}

/// Wakes the window for the result, which would otherwise show only after the
/// next input.
fn run_async(
    ctx: &egui::Context,
    check: impl FnOnce() -> UpdateStatus + Send + 'static,
) -> Receiver<UpdateStatus> {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    let spawned = thread::Builder::new()
        .name("npi-update-check".into())
        .spawn(move || {
            let _ = tx.send(check());
            ctx.request_repaint();
        });
    match spawned {
        Ok(_) => rx,
        Err(_) => {
            // The spawn failure dropped the closure together with the only
            // sender, so `rx` would never yield and the About section would
            // stay on "Checking…" forever (`poll_update_check` only acts on
            // received values). Return a channel pre-loaded with
            // `Unavailable` so the UI settles immediately.
            let (tx, rx) = mpsc::channel();
            let _ = tx.send(UpdateStatus::Unavailable(
                "Could not start the update check.".into(),
            ));
            rx
        }
    }
}

fn check_blocking(channel: UpdateChannel) -> UpdateStatus {
    let body = match fetch_releases() {
        Some(body) => body,
        None => return UpdateStatus::Unavailable("Could not read release information.".into()),
    };
    decide_status(current_version(), parse_releases(&body), channel)
}

/// Picks the newest non-draft release for the channel and compares it
/// semantically against the running version: only a strictly newer release
/// reports `Available`; equal or older ones report `UpToDate`.
fn decide_status(
    current: [u64; 4],
    releases: Vec<UpdateRelease>,
    channel: UpdateChannel,
) -> UpdateStatus {
    let mut candidates: Vec<UpdateRelease> = releases
        .into_iter()
        .filter(|release| channel == UpdateChannel::Prerelease || !release.prerelease)
        .collect();
    candidates.sort_by_key(|release| std::cmp::Reverse(release.version));
    match candidates.into_iter().next() {
        None => UpdateStatus::Unavailable("No release information is available.".into()),
        Some(latest) if latest.version > current => UpdateStatus::Available(latest),
        Some(latest) => UpdateStatus::UpToDate(latest),
    }
}

/// Fetches the releases JSON with a 10s timeout. `curl.exe` ships with every
/// supported Windows; elsewhere plain `curl` is tried. Returns `None` on any
/// failure — the caller reports `Unavailable`.
fn fetch_releases() -> Option<String> {
    let mut curl = Command::new(curl_program());
    #[cfg(target_os = "windows")]
    {
        // Without it, a console window appears for a moment at every start.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(&mut curl, CREATE_NO_WINDOW);
    }
    let output = curl
        .args([
            // Must be first. curl runs with administrator rights here, so it must not
            // follow a configuration file that any program of the user can write.
            "--disable",
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--max-time",
            "10",
            "--header",
            "Accept: application/vnd.github+json",
            "--user-agent",
            &format!("nvoxide/{}", env!("CARGO_PKG_VERSION")),
            RELEASES_API,
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

/// Locates curl for the release fetch. On Windows the absolute system copy is
/// preferred: bare-name resolution would also search the working directory
/// and `PATH`, and the launch directory is deliberately carried into the
/// elevated relaunch — a planted `curl.exe` there would then run as
/// administrator when the automatic check fires. The bare name is only used
/// when the system copy cannot be located, keeping unusual setups working.
fn curl_program() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let root = std::env::var_os("SystemRoot").or_else(|| std::env::var_os("windir"));
        system_curl(root.as_deref()).unwrap_or_else(|| PathBuf::from("curl.exe"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        PathBuf::from("curl")
    }
}

/// Absolute path of the system `%SystemRoot%\System32\curl.exe`, when present.
#[cfg(target_os = "windows")]
fn system_curl(system_root: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let path = Path::new(system_root?).join(r"System32\curl.exe");
    path.is_file().then_some(path)
}

/// Minimal JSON extraction without a new dependency: finds top-level release
/// objects and pulls `tag_name`, `prerelease`, `draft`, `html_url`, and asset
/// names. The GitHub API shape is stable and the parse is deliberately
/// forgiving — anything unrecognized is skipped, never fatal.
fn parse_releases(body: &str) -> Vec<UpdateRelease> {
    let mut releases = Vec::new();
    for chunk in split_objects(body) {
        if json_bool(chunk, "draft").unwrap_or(false) {
            continue;
        }
        let Some(tag) = json_string(chunk, "tag_name") else {
            continue;
        };
        let Some(version) = parse_version(tag.trim_start_matches(['v', 'V']).trim()) else {
            continue;
        };
        let prerelease = json_bool(chunk, "prerelease").unwrap_or(false);
        let page_url = json_string(chunk, "html_url").unwrap_or_else(|| RELEASES_PAGE.to_owned());
        let version_text = tag.trim_start_matches(['v', 'V']).trim().to_owned();
        let has_package = chunk.contains(".zip\"") || chunk.contains(".exe\"");
        releases.push(UpdateRelease {
            version,
            version_text,
            prerelease,
            page_url,
            has_package,
        });
    }
    releases
}

/// Splits a JSON array body into its top-level object chunks by brace depth,
/// tolerating nested objects/arrays.
fn split_objects(body: &str) -> Vec<&str> {
    let bytes = body.as_bytes();
    let mut chunks = Vec::new();
    let mut depth = 0usize;
    let mut start = None::<usize>;
    let mut in_string = false;
    let mut escaped = false;
    for (index, byte) in bytes.iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' => {
                if depth == 0 {
                    start = Some(index);
                }
                depth += 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0
                    && let Some(begin) = start.take()
                {
                    chunks.push(&body[begin..=index]);
                }
            }
            _ => {}
        }
    }
    chunks
}

/// Extracts a `"key": "value"` string field from a JSON object chunk.
fn json_string(chunk: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut search = chunk;
    while let Some(pos) = search.find(&needle) {
        let mut rest = search[pos + needle.len()..].trim_start();
        if !rest.starts_with(':') {
            search = &search[pos + needle.len()..];
            continue;
        }
        rest = rest[1..].trim_start();
        if !rest.starts_with('"') {
            return None;
        }
        let mut out = String::new();
        let mut chars = rest[1..].chars();
        loop {
            let ch = chars.next()?;
            match ch {
                '\\' => out.push(chars.next()?),
                '"' => return Some(out),
                _ => out.push(ch),
            }
        }
    }
    None
}

/// Extracts a `"key": true|false` boolean field from a JSON object chunk.
fn json_bool(chunk: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{key}\"");
    let mut search = chunk;
    while let Some(pos) = search.find(&needle) {
        let mut rest = search[pos + needle.len()..].trim_start();
        if !rest.starts_with(':') {
            search = &search[pos + needle.len()..];
            continue;
        }
        rest = rest[1..].trim_start();
        if let Some(tail) = rest.strip_prefix("true") {
            let _ = tail;
            return Some(true);
        }
        if let Some(tail) = rest.strip_prefix("false") {
            let _ = tail;
            return Some(false);
        }
        return None;
    }
    None
}

/// Parses `major.minor[.build[.revision]]` like upstream's `Version.TryParse`
/// + `NormalizeVersion` (missing components become 0).
fn parse_version(raw: &str) -> Option<[u64; 4]> {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    if cleaned.is_empty() {
        return None;
    }
    let mut parts = [0u64; 4];
    let mut count = 0usize;
    for piece in cleaned.split('.') {
        if count >= 4 {
            return None;
        }
        // Upstream tags are plain numbers; anything else is not a version.
        let digits: String = piece.chars().take_while(|ch| ch.is_ascii_digit()).collect();
        if digits.is_empty() || digits.len() != piece.trim().len() {
            return None;
        }
        parts[count] = digits.parse().ok()?;
        count += 1;
    }
    (count > 0).then_some(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_upstream_version_shapes() {
        assert_eq!(parse_version("3.0.2.0"), Some([3, 0, 2, 0]));
        assert_eq!(parse_version("v3.0"), Some([3, 0, 0, 0]));
        assert_eq!(parse_version("V10.1"), Some([10, 1, 0, 0]));
        assert_eq!(parse_version(""), None);
        assert_eq!(parse_version("nightly"), None);
    }

    #[test]
    fn picks_newest_per_channel_like_upstream() {
        let body = r#"[
            {"tag_name":"v3.0.2.0","prerelease":false,"draft":false,"html_url":"https://example/r1","assets":[{"name":"npi.zip"}]},
            {"tag_name":"v3.1.0.0","prerelease":true,"draft":false,"html_url":"https://example/r2","assets":[]},
            {"tag_name":"v9.9.9.9","prerelease":false,"draft":true,"html_url":"https://example/r3","assets":[]}
        ]"#;
        let mut all = parse_releases(body);
        all.sort_by_key(|release| std::cmp::Reverse(release.version));
        assert_eq!(all.len(), 2, "drafts are excluded");
        assert!(all.iter().any(|r| r.has_package));

        // Release channel ignores the pre-release.
        let release_pick = all.iter().find(|r| !r.prerelease).unwrap();
        assert_eq!(release_pick.version, [3, 0, 2, 0]);
        // Prerelease channel takes the newest overall.
        assert_eq!(all[0].version, [3, 1, 0, 0]);
        assert!(all[0].prerelease);
    }

    #[test]
    fn status_messages_cover_all_cases() {
        let release = UpdateRelease {
            version: [3, 0, 2, 0],
            version_text: "3.0.2.0".into(),
            prerelease: false,
            page_url: RELEASES_PAGE.into(),
            has_package: true,
        };
        assert!(UpdateStatus::Available(release.clone()).is_available());
        assert!(UpdateStatus::Available(release.clone()).latest().is_some());
        assert!(!UpdateStatus::UpToDate(release).is_available());
        assert!(UpdateStatus::Unavailable("x".into()).latest().is_none());
    }

    /// This port's version (0.1.0) as `[major, minor, build, revision]`.
    const CURRENT: [u64; 4] = [0, 1, 0, 0];

    fn status_for(body: &str) -> UpdateStatus {
        decide_status(CURRENT, parse_releases(body), UpdateChannel::Release)
    }

    fn release_body(tag: &str) -> String {
        format!(
            r#"[{{"tag_name":"{tag}","prerelease":false,"draft":false,"html_url":"https://example/r1","assets":[]}}]"#
        )
    }

    /// Regression: the result showed only after the next input.
    #[test]
    fn the_result_wakes_the_window() {
        let ctx = egui::Context::default();
        let (woken_tx, woken) = mpsc::channel();
        ctx.set_request_repaint_callback(move |_| woken_tx.send(()).unwrap_or_default());
        let result = run_async(&ctx, || UpdateStatus::Unavailable("done".into()));
        let timeout = std::time::Duration::from_secs(10);
        woken.recv_timeout(timeout).expect("repaint");
        // It must be there already when the window looks for it.
        assert_eq!(result.try_recv().expect("result").message(), "done");
    }

    #[test]
    fn strictly_newer_release_is_available() {
        let status = status_for(&release_body("v0.2.0"));
        assert!(status.is_available());
        assert_eq!(status.latest().unwrap().version, [0, 2, 0, 0]);
    }

    #[test]
    fn equal_or_older_releases_are_up_to_date() {
        // v-prefixed and bare tags must both compare semantically, never
        // report an update when equal to or older than the running version.
        for tag in ["v0.1.0", "0.1.0", "V0.1", "0.0.9"] {
            let status = status_for(&release_body(tag));
            assert!(!status.is_available(), "{tag} must not be offered");
            assert!(
                matches!(status, UpdateStatus::UpToDate(_)),
                "{tag} must be UpToDate"
            );
        }
    }

    #[test]
    fn malformed_tags_never_report_an_update() {
        let status = status_for(
            r#"[{"tag_name":"nightly","prerelease":false,"draft":false,"html_url":"https://example/r1","assets":[]},
                {"tag_name":"2026-09-24","prerelease":false,"draft":false,"html_url":"https://example/r2","assets":[]}]"#,
        );
        assert!(!status.is_available());
        assert!(matches!(status, UpdateStatus::Unavailable(_)));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn curl_resolves_to_the_absolute_system_copy() {
        let root = std::env::var_os("SystemRoot").expect("SystemRoot is set on Windows");
        if let Some(system) = system_curl(Some(root.as_os_str())) {
            assert!(
                system.is_absolute(),
                "system curl must be absolute: {system:?}"
            );
            assert_eq!(
                curl_program(),
                system,
                "the system copy must win when present"
            );
        }
        // Without a usable system root nothing may resolve.
        assert_eq!(system_curl(None), None);
        let missing = std::env::temp_dir().join("npi-no-such-curl-root");
        assert_eq!(system_curl(Some(missing.as_os_str())), None);
    }
}
