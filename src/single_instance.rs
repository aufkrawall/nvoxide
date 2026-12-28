//! Single-instance behavior (port of App.xaml.cs single-instance logic).
//!
//! The first instance of a user holds a lock on a file in `%LOCALAPPDATA%\nvoxide`, which the
//! system releases when the process ends, however it ends. It listens on a free loopback
//! port and writes the number into a second file. Later instances send their command line
//! there and wait for the answer. The port alone cannot tell whether nvoxide runs: a fixed
//! one may be used by another program or by nvoxide of another user.
//!
//! A loopback port is reachable by *every* process of every user on the machine,
//! and the primary instance normally runs elevated (it has to, to write legacy
//! driver settings). An unauthenticated channel would therefore let any local
//! process make the elevated instance rewrite driver profiles. Two independent
//! guards prevent that:
//!
//! 1. a random per-session token, written next to the port number inside the current user's
//!    private `%LOCALAPPDATA%` product directory, must prefix every payload; and
//! 2. accepted payloads are validated (existing `.nip` files only, bounded count)
//!    and still go through the same import confirmation prompt the local command
//!    line and drag&drop paths use, so nothing is ever applied without consent.

use std::{
    fs::{File, OpenOptions, TryLockError},
    hash::{BuildHasher, Hash, Hasher},
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{OnceLock, mpsc},
    thread,
    time::{Duration, Instant},
};

/// The running instance answers this once it has taken over the files.
const ACCEPTED: &[u8] = b"accepted\n";
/// The answer if it cannot open all of them. Then it opens none.
const REFUSED: &[u8] = b"refused\n";
/// Refuse absurd payloads outright instead of queueing thousands of prompts.
const MAX_FORWARDED_FILES: usize = 64;
/// A forwarding peer that never finishes its line must not pin the accept loop.
const PEER_TIMEOUT: Duration = Duration::from_secs(5);
/// The running instance answers at once, even if its window is busy.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(1);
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

/// The user's own folder for the lock and the token, which other users without
/// administrator rights cannot read.
fn folder() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share"))
        })?;
    Some(base.join("nvoxide"))
}

fn lock_path(folder: &Path) -> PathBuf {
    folder.join("instance.lock")
}

fn address_path(folder: &Path) -> PathBuf {
    folder.join("instance.token")
}

/// 128 bits of OS-seeded randomness without pulling in a dependency:
/// `RandomState` derives its keys from the operating system RNG.
pub fn random_token() -> String {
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

/// Port and token of the running instance.
fn read_address(folder: &Path) -> Option<(u16, String)> {
    let text = std::fs::read_to_string(address_path(folder)).ok()?;
    let (port, token) = text.trim().split_once(' ')?;
    Some((port.parse().ok()?, token.to_owned()))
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
pub fn constant_time_eq(left: &str, right: &str) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.bytes()
        .zip(right.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

/// Whether the primary instance may act on a payload: it must not on non-`.nip` paths, files
/// that do not exist, and oversized batches. Without files, the second start only wants to see
/// the window.
fn is_acceptable(payload: &ForwardedPayload) -> bool {
    payload.nip_files.len() <= MAX_FORWARDED_FILES
        && payload.nip_files.iter().all(|path| is_nip_file(path))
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

/// The only instance of this user, as long as this value exists.
pub struct Instance {
    /// What later starts ask for.
    pub payloads: Option<mpsc::Receiver<ForwardedPayload>>,
    _lock: Option<File>,
}

/// What a start has to do.
pub enum Start {
    /// Open the window.
    First(Instance),
    /// Nothing, the running instance has taken over.
    HandedOver,
    /// Tell the user: the running instance cannot open the files, see [`REFUSED_TEXT`].
    Refused,
    /// Tell the user: another instance runs, but does not answer.
    NoAnswer,
}

/// Why [`Start::Refused`] or [`Forwarded::Refused`] happens.
pub const REFUSED_TEXT: &str = "The running nvoxide could not open the files, so nothing was \
    imported. It opens up to 64 existing .nip files at once. If it runs as administrator, it may \
    not see network drives; copy the files to this PC then.";

/// What became of files for the running instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forwarded {
    Accepted,
    Refused,
    /// No instance runs, or it does not answer.
    NoAnswer,
}

pub fn start(payload: &ForwardedPayload) -> Start {
    match folder() {
        Some(folder) => start_in(&folder, payload, PATIENCE),
        None => Start::First(Instance {
            payloads: None,
            _lock: None,
        }),
    }
}

/// An instance that is just starting or ending needs a moment.
const PATIENCE: Duration = Duration::from_secs(2);

fn start_in(folder: &Path, payload: &ForwardedPayload, patience: Duration) -> Start {
    let begin = Instant::now();
    loop {
        if let Some(instance) = become_first(folder) {
            return Start::First(instance);
        }
        match forward_in(folder, payload) {
            Forwarded::Accepted => return Start::HandedOver,
            Forwarded::Refused => return Start::Refused,
            Forwarded::NoAnswer => {}
        }
        if begin.elapsed() >= patience {
            return Start::NoAnswer;
        }
        thread::sleep(Duration::from_millis(200));
    }
}

/// Returns `None` if another instance runs.
fn become_first(folder: &Path) -> Option<Instance> {
    let _ = std::fs::create_dir_all(folder);
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock_path(folder))
        .map_err(TryLockError::Error)
        .and_then(|file| file.try_lock().map(|()| file));
    let lock = match lock {
        Ok(file) => Some(file),
        Err(TryLockError::WouldBlock) => return None,
        // A folder that cannot be written must not keep nvoxide from starting.
        Err(TryLockError::Error(error)) => {
            eprintln!("nvoxide: cannot lock the single-instance file: {error}");
            None
        }
    };
    let payloads = lock.as_ref().and_then(|_| {
        let listening = listen(folder);
        if let Err(error) = &listening {
            eprintln!("nvoxide: cannot receive files from later starts: {error}");
        }
        listening.ok()
    });
    Some(Instance {
        payloads,
        _lock: lock,
    })
}

fn listen(folder: &Path) -> std::io::Result<mpsc::Receiver<ForwardedPayload>> {
    // The address of an earlier instance may belong to another program by now.
    let _ = std::fs::remove_file(address_path(folder));
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    let token = random_token();
    std::fs::write(address_path(folder), format!("{port} {token}"))?;
    let (tx, rx) = mpsc::channel();

    // Receiver lives for the whole application lifetime; messages are optional.
    thread::Builder::new()
        .name("npi-single-instance".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(PEER_TIMEOUT));
                let _ = stream.set_write_timeout(Some(PEER_TIMEOUT));
                // Cap the read so a hostile peer cannot exhaust the elevated
                // process's memory by streaming bytes without a newline.
                let mut reader = BufReader::new((&stream).take(MAX_PAYLOAD_LINE));
                let mut line = String::new();
                // A missing terminator (timeout, truncation at the cap, or a
                // peer that just closes) drops the connection silently; every
                // legitimate payload ends in '\n'.
                if reader.read_line(&mut line).is_err() || !payload_line_is_complete(&line) {
                    continue;
                }
                let Some(payload) = decode_payload(&line, Some(&token)) else {
                    continue;
                };
                if !is_acceptable(&payload) {
                    let _ = (&stream).write_all(REFUSED);
                    continue;
                }
                if tx.send(payload).is_err() {
                    break;
                }
                let _ = (&stream).write_all(ACCEPTED);
                // The event loop runs in reactive mode: without an explicit
                // wake-up the payload would sit in the channel until the next
                // natural repaint.
                if let Some(ctx) = UI_CONTEXT.get() {
                    ctx.request_repaint();
                }
            }
        })?;
    Ok(rx)
}

/// Sends a payload to the running instance, if there is one.
pub fn forward_to_running(payload: &ForwardedPayload) -> Forwarded {
    folder().map_or(Forwarded::NoAnswer, |folder| forward_in(&folder, payload))
}

fn forward_in(folder: &Path, payload: &ForwardedPayload) -> Forwarded {
    // Without the lock, the address is an old one.
    let runs = File::open(lock_path(folder))
        .is_ok_and(|file| matches!(file.try_lock_shared(), Err(TryLockError::WouldBlock)));
    if !runs {
        return Forwarded::NoAnswer;
    }
    send(folder, payload).unwrap_or(Forwarded::NoAnswer)
}

fn send(folder: &Path, payload: &ForwardedPayload) -> std::io::Result<Forwarded> {
    let Some((port, token)) = read_address(folder) else {
        return Ok(Forwarded::NoAnswer);
    };
    // Windows needs two seconds to report that nobody listens.
    let address = (Ipv4Addr::LOCALHOST, port).into();
    let mut stream = TcpStream::connect_timeout(&address, ANSWER_TIMEOUT)?;
    stream.set_write_timeout(Some(ANSWER_TIMEOUT))?;
    stream.set_read_timeout(Some(ANSWER_TIMEOUT))?;
    // Forward absolute paths: the receiving instance has its own working
    // directory (and, after the UAC relaunch, usually not the caller's).
    let absolute = ForwardedPayload {
        nip_files: payload
            .nip_files
            .iter()
            .map(|path| std::path::absolute(path).unwrap_or_else(|_| path.clone()))
            .collect(),
        ..payload.clone()
    };
    let mut encoded = encode_payload(&token, &absolute);
    encoded.push('\n');
    if encoded.len() as u64 > MAX_PAYLOAD_LINE {
        return Ok(Forwarded::Refused);
    }
    stream.write_all(encoded.as_bytes())?;
    let mut answer = Vec::new();
    stream
        .take(ACCEPTED.len() as u64)
        .read_to_end(&mut answer)?;
    Ok(match answer.as_slice() {
        ACCEPTED => Forwarded::Accepted,
        REFUSED => Forwarded::Refused,
        _ => Forwarded::NoAnswer,
    })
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
    fn missing_and_other_files_and_large_batches_are_not_acceptable() {
        let path = std::env::temp_dir().join(format!("npi-forward-{}.nip", std::process::id()));
        std::fs::write(&path, b"<ArrayOfProfile/>").expect("write probe file");
        let good = path.as_path();
        let acceptable = |files: &[&Path]| is_acceptable(&payload(files));
        assert!(acceptable(&[]));
        assert!(acceptable(&[good; MAX_FORWARDED_FILES]));
        assert!(!acceptable(&[good; MAX_FORWARDED_FILES + 1]));
        assert!(!acceptable(&[good, Path::new("C:/definitely/missing.nip")]));
        assert!(!acceptable(&[good, Path::new("evil.exe")]));
        std::fs::remove_file(&path).expect("remove");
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

    /// A folder for one test, removed at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("npi-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn payload(files: &[&Path]) -> ForwardedPayload {
        ForwardedPayload {
            nip_files: files.iter().map(|path| path.to_path_buf()).collect(),
            merge: true,
            replace: false,
            silent: false,
        }
    }

    fn first(folder: &Folder) -> Instance {
        match start_in(&folder.0, &payload(&[]), Duration::ZERO) {
            Start::First(instance) => instance,
            Start::HandedOver => panic!("handed over"),
            Start::Refused => panic!("refused"),
            Start::NoAnswer => panic!("no answer"),
        }
    }

    #[test]
    fn a_second_start_hands_its_files_over() {
        let folder = Folder::new("handover");
        let running = first(&folder);
        let received = running.payloads.as_ref().expect("listens");
        let file = folder.0.join("game.nip");
        std::fs::write(&file, b"<ArrayOfProfile/>").expect("write");

        let second = start_in(&folder.0, &payload(&[&file]), Duration::ZERO);
        assert!(matches!(second, Start::HandedOver));
        // It is there already when the second start ends.
        let files = received.try_recv().expect("payload");
        assert!(files.merge);
        assert_eq!(files.nip_files, [file]);

        // Without files, only the window is wanted.
        let forward = |files: &[&Path]| forward_in(&folder.0, &payload(files));
        assert_eq!(forward(&[]), Forwarded::Accepted);
        assert!(received.try_recv().expect("payload").nip_files.is_empty());
        // Regression: missing files were left out, but reported as accepted.
        let file = folder.0.join("game.nip");
        let missing = folder.0.join("missing.nip");
        assert_eq!(forward(&[&file, &missing]), Forwarded::Refused);
        let second = start_in(&folder.0, &payload(&[&missing]), Duration::ZERO);
        assert!(matches!(second, Start::Refused));
        let long = PathBuf::from("x".repeat(MAX_PAYLOAD_LINE as usize));
        assert_eq!(forward(&[&long]), Forwarded::Refused);
        assert!(received.try_recv().is_err());
    }

    /// Regression: whoever used the fixed port kept nvoxide from starting.
    #[test]
    fn other_users_and_old_addresses_do_not_matter() {
        let folder = Folder::new("mine");
        let theirs = Folder::new("theirs");
        let other = first(&theirs);
        drop(first(&folder));
        // The port of the ended instance belongs to another program now.
        let program = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind");
        let port = program.local_addr().expect("address").port();
        std::fs::write(address_path(&folder.0), format!("{port} token")).expect("write");
        assert_eq!(forward_in(&folder.0, &payload(&[])), Forwarded::NoAnswer);
        let next = first(&folder);
        assert!(next.payloads.is_some());
        drop(other);
    }

    #[test]
    fn an_instance_that_does_not_answer_is_reported() {
        let folder = Folder::new("silent");
        let running = first(&folder);
        std::fs::remove_file(address_path(&folder.0)).expect("remove");
        assert!(matches!(
            start_in(&folder.0, &payload(&[]), Duration::ZERO),
            Start::NoAnswer
        ));
        drop(running);
        first(&folder);
    }
}
