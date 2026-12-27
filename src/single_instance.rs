//! Single-instance behavior (port of App.xaml.cs single-instance logic).
//!
//! Instead of a Win32 mutex plus WM_COPYDATA messages, this uses a loopback TCP
//! listener bound to a fixed port. Binding succeeds for the first instance and acts
//! as the mutex; later instances connect and send their command line payload, which
//! the running application receives and turns into normal import commands. Pure
//! safe-Rust (`std::net`), cross-platform, and testable.
//!
//! A loopback port is reachable by *every* process of every user on the machine,
//! and the primary instance normally runs elevated (it has to, to write legacy
//! driver settings). An unauthenticated channel would therefore let any local
//! process make the elevated instance rewrite driver profiles. Two independent
//! guards prevent that:
//!
//! 1. a random per-session token, written to a file inside the current user's
//!    private `%LOCALAPPDATA%` product directory, must prefix every payload; and
//! 2. accepted payloads are validated (existing `.nip` files only, bounded count)
//!    and still go through the same import confirmation prompt the local command
//!    line and drag&drop paths use, so nothing is ever applied without consent.

use std::{
    hash::{BuildHasher, Hash, Hasher},
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{OnceLock, mpsc},
    thread,
    time::Duration,
};

const PORT: u16 = 45_917;
/// Refuse absurd payloads outright instead of queueing thousands of prompts.
const MAX_FORWARDED_FILES: usize = 64;
/// A forwarding peer that never finishes its line must not pin the accept loop.
const PEER_TIMEOUT: Duration = Duration::from_secs(5);
/// A single payload line is a few hundred bytes even with 64 paths; anything
/// beyond that is a hostile or broken peer, so the connection is dropped
/// instead of letting a local process stream unbounded bytes into memory.
const MAX_PAYLOAD_LINE: u64 = 64 * 1024;

/// The egui context of the running primary instance, registered by the UI on
/// its first frame. The listener thread uses it to wake the (reactive) winit
/// event loop when a forwarded payload arrives while the window sits idle —
/// without it, an imported `.nip` would wait in the channel until the next
/// natural repaint, i.e. potentially forever.
static UI_CONTEXT: OnceLock<eframe::egui::Context> = OnceLock::new();

/// Registers the UI context so the IPC listener can request repaints. Called
/// from the UI thread every frame; repeats are free (`OnceLock`).
pub fn set_ui_context(ctx: eframe::egui::Context) {
    let _ = UI_CONTEXT.set(ctx);
}

#[derive(Debug, Clone)]
pub struct ForwardedPayload {
    pub nip_files: Vec<PathBuf>,
    pub merge: bool,
    pub replace: bool,
    pub silent: bool,
}

/// Path of the per-session token file. It lives in the user's own
/// `%LOCALAPPDATA%` tree, which is not readable by other (non-admin) users.
fn token_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share"))
        })?;
    Some(base.join("nvoxide").join("instance.token"))
}

/// 128 bits of OS-seeded randomness without pulling in a dependency:
/// `RandomState` derives its keys from the operating system RNG.
fn random_token() -> String {
    let mut token = String::with_capacity(32);
    for round in 0u64..2 {
        let state = std::collections::hash_map::RandomState::new();
        let mut hasher = state.build_hasher();
        round.hash(&mut hasher);
        std::time::SystemTime::now().hash(&mut hasher);
        std::process::id().hash(&mut hasher);
        token.push_str(&format!("{:016x}", hasher.finish()));
    }
    token
}

fn publish_token(token: &str) -> std::io::Result<()> {
    let Some(path) = token_path() else {
        return Ok(()); // no per-user directory: the listener simply stays unusable
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, token)
}

fn read_token() -> Option<String> {
    let raw = std::fs::read_to_string(token_path()?).ok()?;
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

fn encode_payload(token: &str, payload: &ForwardedPayload) -> String {
    let mut tokens = vec![
        String::from("import"),
        token.to_owned(),
        u8::from(payload.merge).to_string(),
        u8::from(payload.replace).to_string(),
        u8::from(payload.silent).to_string(),
    ];
    tokens.extend(
        payload
            .nip_files
            .iter()
            .map(|path| path.display().to_string()),
    );
    tokens.join("\u{1}")
}

/// Pure codec. `expected_token` must match the token embedded in the line;
/// `None` (tests only) skips the check.
fn decode_payload(line: &str, expected_token: Option<&str>) -> Option<ForwardedPayload> {
    // Strip the line terminator in either order so a CRLF peer does not leave a
    // stray '\r' glued to the last path.
    let trimmed = line.trim_end_matches(['\r', '\n']);
    let tokens: Vec<&str> = trimmed.split('\u{1}').collect();
    if tokens.first().copied() != Some("import") {
        return None;
    }
    let presented = tokens.get(1).copied().unwrap_or_default();
    if let Some(expected) = expected_token
        && !constant_time_eq(presented, expected)
    {
        return None;
    }
    let flag = |index: usize| tokens.get(index).copied() == Some("1");
    Some(ForwardedPayload {
        merge: flag(2),
        replace: flag(3),
        silent: flag(4),
        // Existence and extension are validated by the receiver, never trusted
        // from the wire.
        nip_files: tokens
            .iter()
            .skip(5)
            .map(|token| PathBuf::from(*token))
            .collect(),
    })
}

/// Length-independent comparison so a peer cannot recover the token byte by byte.
fn constant_time_eq(left: &str, right: &str) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.bytes()
        .zip(right.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

/// Drops anything the primary instance must not act on: non-`.nip` paths,
/// files that do not exist, and oversized batches.
fn sanitize(payload: ForwardedPayload) -> Option<ForwardedPayload> {
    let files: Vec<PathBuf> = payload
        .nip_files
        .into_iter()
        .filter(|path| is_nip_file(path))
        .take(MAX_FORWARDED_FILES)
        .collect();
    (!files.is_empty()).then_some(ForwardedPayload {
        nip_files: files,
        ..payload
    })
}

fn is_nip_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("nip"))
        && path.is_file()
}

/// Every legitimate payload ends in '\n'. A line without one means the peer
/// hit the read timeout, was truncated at the size cap, or closed the
/// connection mid-payload: the connection is dropped either way.
fn payload_line_is_complete(line: &str) -> bool {
    line.contains('\n')
}

/// Joins the single-instance protocol as the primary owner of the port.
fn acquire() -> std::io::Result<mpsc::Receiver<ForwardedPayload>> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, PORT))?;
    // A failed token publish must not tear down an already-bound listener: the
    // `?` here used to release the port while the process kept running, leaving
    // it alive with no IPC at all. Continue without forwarding capability
    // instead — secondaries then fail to forward and act like there is no
    // primary, which degrades gracefully.
    let token = random_token();
    if let Err(error) = publish_token(&token) {
        eprintln!(
            "nvoxide: could not publish the single-instance token ({error}); \
             .nip forwarding from secondary instances is unavailable"
        );
    }
    let (tx, rx) = mpsc::channel();

    // Receiver lives for the whole application lifetime; messages are optional.
    thread::Builder::new()
        .name("npi-single-instance".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(PEER_TIMEOUT));
                // Cap the read so a hostile peer cannot exhaust the elevated
                // process's memory by streaming bytes without a newline.
                let mut reader = BufReader::new(stream.take(MAX_PAYLOAD_LINE));
                let mut line = String::new();
                // A missing terminator (timeout, truncation at the cap, or a
                // peer that just closes) drops the connection silently; every
                // legitimate payload ends in '\n'.
                if reader.read_line(&mut line).is_err() || !payload_line_is_complete(&line) {
                    continue;
                }
                let Some(payload) = decode_payload(&line, Some(&token)).and_then(sanitize) else {
                    continue;
                };
                if tx.send(payload).is_err() {
                    break;
                }
                // The event loop runs in reactive mode: without an explicit
                // wake-up the payload would sit in the channel until the next
                // natural repaint.
                if let Some(ctx) = UI_CONTEXT.get() {
                    ctx.request_repaint();
                }
            }
        })
        .ok();
    Ok(rx)
}

/// Sends a payload to a running primary instance. Returns false when no instance
/// accepted the connection (caller may then act headlessly).
pub fn forward_to_running(payload: &ForwardedPayload) -> bool {
    let Some(token) = read_token() else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect((Ipv4Addr::LOCALHOST, PORT)) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(PEER_TIMEOUT));
    // Forward absolute paths: the receiving instance has its own working
    // directory (and, after the UAC relaunch, usually not the caller's).
    let absolute = ForwardedPayload {
        nip_files: payload
            .nip_files
            .iter()
            .map(|path| std::fs::canonicalize(path).unwrap_or_else(|_| path.clone()))
            .collect(),
        ..payload.clone()
    };
    let mut encoded = encode_payload(&token, &absolute);
    encoded.push('\n');
    stream.write_all(encoded.as_bytes()).is_ok()
}

/// Encapsulated resolution used by main(): becomes the primary instance and
/// returns the receiver forwarded payloads arrive on.
pub fn startup_role() -> std::io::Result<Option<mpsc::Receiver<ForwardedPayload>>> {
    acquire().map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_encoding_round_trips() {
        let payload = ForwardedPayload {
            nip_files: vec![PathBuf::from("C:/a b/game.nip"), PathBuf::from("x.nip")],
            merge: true,
            replace: false,
            silent: true,
        };
        let encoded = format!("{}\n", encode_payload("secret", &payload));
        let decoded = decode_payload(&encoded, Some("secret")).expect("payload decodes");
        assert_eq!(decoded.nip_files.len(), 2);
        assert!(decoded.merge);
        assert!(decoded.silent);
        assert!(!decoded.replace);
    }

    #[test]
    fn decode_rejects_unknown_kinds_and_strips_crlf_fully() {
        assert!(decode_payload("bogus\n", None).is_none());
        let decoded = decode_payload(
            "import\u{1}t\u{1}0\u{1}0\u{1}0\u{1}C:/missing.nip\r\n",
            None,
        )
        .expect("well-formed line decodes");
        // The trailing CR must not survive into the path.
        assert_eq!(decoded.nip_files, vec![PathBuf::from("C:/missing.nip")]);
    }

    #[test]
    fn decode_rejects_a_wrong_or_missing_token() {
        let line = format!(
            "{}\n",
            encode_payload(
                "right",
                &ForwardedPayload {
                    nip_files: vec![PathBuf::from("x.nip")],
                    merge: false,
                    replace: true,
                    silent: false,
                },
            )
        );
        assert!(decode_payload(&line, Some("wrong")).is_none());
        assert!(decode_payload(&line, Some("")).is_none());
        assert!(decode_payload(&line, Some("right")).is_some());
    }

    #[test]
    fn sanitize_drops_missing_and_non_nip_paths() {
        let payload = ForwardedPayload {
            nip_files: vec![
                PathBuf::from("C:/definitely/missing.nip"),
                PathBuf::from("evil.exe"),
            ],
            merge: false,
            replace: true,
            silent: false,
        };
        assert!(sanitize(payload).is_none());

        let path = std::env::temp_dir().join(format!("npi-forward-{}.nip", std::process::id()));
        std::fs::write(&path, b"<ArrayOfProfile/>").expect("write probe file");
        let payload = ForwardedPayload {
            nip_files: vec![path.clone(), PathBuf::from("evil.exe")],
            merge: false,
            replace: true,
            silent: false,
        };
        let sanitized = sanitize(payload).expect("the existing .nip survives");
        let _ = std::fs::remove_file(&path);
        assert_eq!(sanitized.nip_files, vec![path]);
    }

    #[test]
    fn tokens_are_random_per_session() {
        assert_ne!(random_token(), random_token());
        assert_eq!(random_token().len(), 32);
    }

    #[test]
    fn payload_lines_without_terminator_are_dropped() {
        let complete = format!(
            "{}\n",
            encode_payload(
                "t",
                &ForwardedPayload {
                    nip_files: vec![PathBuf::from("x.nip")],
                    merge: false,
                    replace: true,
                    silent: false,
                }
            )
        );
        assert!(payload_line_is_complete(&complete));
        // The same payload truncated at the size cap has no terminator and
        // must be treated as incomplete, never decoded.
        let truncated: String = complete.chars().take(complete.len() - 1).collect();
        assert!(!payload_line_is_complete(&truncated));
        assert!(!payload_line_is_complete(""));
    }
}
