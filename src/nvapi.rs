//! Access to the driver's profile database.
//!
//! - `ffi`: safe wrappers around `nvapi64.dll`, with all unsafe code
//! - `api`: the operations of nvoxide, on top of them
//! - `dump`: reads the driver's text export

use thiserror::Error;

use crate::{meta::ScannedSettingCache, programs::Conflict};

#[cfg(target_os = "windows")]
mod api;
#[cfg_attr(
    not(target_os = "windows"),
    expect(dead_code, reason = "used by `api`")
)]
mod dump;
#[cfg(target_os = "windows")]
#[expect(unsafe_code, reason = "calls NVIDIA's library")]
mod ffi;

#[cfg(target_os = "windows")]
pub use api::NvApi;

#[derive(Debug, Error)]
pub enum NvApiError {
    #[error("NVIDIA NVAPI is only available on Windows")]
    #[allow(dead_code)] // only constructed by the non-Windows stub
    UnsupportedPlatform,
    #[error("unable to load NVAPI: {0}")]
    Library(String),
    #[error("NVAPI function {0} is unavailable")]
    MissingFunction(&'static str),
    #[error("NVAPI {operation} failed with status {status}")]
    Status {
        operation: &'static str,
        status: i32,
    },
    #[error(
        "setting 0x{setting_id:08X} is not exposed by this driver (NVAPI status {status}); \
         the driver rejects writes for it on every profile, it was likely removed in this driver version"
    )]
    SettingUnsupported { setting_id: u32, status: i32 },
    #[error(
        "setting 0x{setting_id:08X} was rejected because this process is not running as administrator; \
         the driver refuses compatibility-setting writes from non-elevated processes (NVAPI status {status})"
    )]
    SettingNeedsElevation { setting_id: u32, status: i32 },
    #[error("a profile named “{0}” already exists")]
    ProfileExists(String),
    #[error("profile not found: {0}")]
    ProfileNotFound(String),
    #[error(
        "{0}. Add it with its full path or with a file from its folder, or remove it there first"
    )]
    ProgramInUse(Conflict),
    #[error("the profile does not contain {0}")]
    ProgramNotFound(String),
    #[error("the current global driver profile cannot be deleted")]
    GlobalProfileUndeletable,
    #[error("{source} while writing setting 0x{setting_id:08X}")]
    SettingWrite {
        setting_id: u32,
        #[source]
        source: Box<NvApiError>,
    },
    #[error("invalid setting value: {0}")]
    InvalidValue(String),
    #[error("I/O error: {0}")]
    Io(String),
}

pub type Result<T> = std::result::Result<T, NvApiError>;

/// Result payload of a modified-profile scan (DrsScannerService parity).
#[derive(Debug, Clone, Default)]
pub struct ScanOutput {
    pub modified_profiles: Vec<String>,
    pub user_profiles: Vec<String>,
    pub cached: Vec<ScannedSettingCache>,
}

/// Splits an NVIDIA text dump into `Profile ... EndProfile` blocks.
///
/// Offsets are tracked against the raw content (line endings may be `\n` or
/// `\r\n`), so block boundaries stay byte-exact for both styles. The previous
/// `str::lines()`-based accounting silently stripped `\r`, which shifted every
/// offset one byte left per CRLF line and truncated the last setting of long
/// blocks.
pub fn split_profile_blocks(content: &str) -> Vec<&str> {
    let mut blocks = Vec::new();
    let mut start: Option<usize> = None;
    let mut offset = 0usize;
    while offset < content.len() {
        let end = content[offset..]
            .find('\n')
            .map_or(content.len(), |position| offset + position);
        let line = &content[offset..end];
        let trimmed = line.trim_start().trim_end_matches('\r');
        if trimmed.starts_with("Profile ") && start.is_none() {
            start = Some(offset);
        } else if trimmed == "EndProfile"
            && let Some(begin) = start.take()
        {
            let mut block_end = end;
            if content[..block_end].ends_with('\r') {
                block_end -= 1;
            }
            blocks.push(&content[begin..block_end]);
        }
        offset = end + 1;
    }
    blocks
}

/// Reads everything the application reads from the driver of this PC, without changing
/// anything. Prints how long each step takes; with `NVOXIDE_LIVE_DUMP=<file>` it also
/// writes all results, to compare two versions of this module.
///
/// `cargo test live_driver -- --ignored --nocapture`
#[cfg(all(test, target_os = "windows"))]
#[test]
#[ignore = "needs an NVIDIA driver; reads the profiles of this PC"]
fn live_driver_report() {
    use std::{fmt::Write as _, hint::black_box, time::Instant};

    use crate::{driver::Backend, model::ProfileData};

    fn timed<T>(label: &str, step: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let result = black_box(step());
        println!("{label:<34}{:>10.2?}", start.elapsed());
        result
    }
    fn add_profile(dump: &mut String, profile: &ProfileData) {
        let settings: std::collections::BTreeMap<_, _> = profile.settings.iter().collect();
        writeln!(dump, "{:?}\n{:?}", profile.summary, profile.applications).expect("string");
        for state in settings.values() {
            writeln!(dump, "{state:?}").expect("string");
        }
    }

    let mut api = timed("open", NvApi::new).expect("driver");
    let mut dump = format!("{:?}\n", api.driver_version());
    let profiles = timed("list profiles", || api.profiles()).expect("profiles");
    let total = timed("count profiles", || api.total_profile_count()).expect("count");
    let ids = timed("list setting ids", || api.available_setting_ids()).expect("ids");
    println!(
        "{} of {total} profiles, {} setting ids",
        profiles.len(),
        ids.len()
    );
    writeln!(dump, "{profiles:?}\n{total}\n{ids:?}").expect("string");

    let base = profiles
        .iter()
        .max_by_key(|profile| profile.setting_count)
        .expect("profile");
    let largest = timed("load largest profile", || api.profile(&base.name, &ids)).expect("profile");
    add_profile(&mut dump, &largest);
    let game = &profiles[profiles.len() / 2];
    let game = timed("load game profile", || api.profile(&game.name, &ids)).expect("profile");
    add_profile(&mut dump, &game);
    let described = timed("describe settings", || api.describe_settings(&ids));
    writeln!(dump, "{described:?}").expect("string");
    for just_modified in [true, false] {
        let label = if just_modified {
            "scan modified"
        } else {
            "scan everything"
        };
        let scan = timed(label, || api.scan_profiles(just_modified, &mut |_| {})).expect("scan");
        writeln!(dump, "{scan:?}").expect("string");
    }
    timed("read 200 profiles", || {
        for profile in profiles.iter().step_by(profiles.len().div_ceil(200)) {
            add_profile(
                &mut dump,
                &api.profile(&profile.name, &[]).expect("profile"),
            );
        }
    });
    if let Some(path) = std::env::var_os("NVOXIDE_LIVE_DUMP") {
        std::fs::write(path, dump).expect("dump");
    }
}
