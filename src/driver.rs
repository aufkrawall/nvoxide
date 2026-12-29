//! Worker-thread plumbing between the UI thread and the NVAPI/mock backend.

use std::{
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::Duration,
};

use eframe::egui;

use crate::{
    meta::DriverMetaEntry,
    model::{ProfileData, ProfileEdits, ProfileSummary},
    nip::{ImportReport, NipImportMode, NipProfiles, profile_to_nip},
    nvapi::{NvApiError, Result as NvResult, ScanOutput},
    programs::Program,
};

/// Storage abstraction implemented by the real NVAPI binding (`nvapi::NvApi`) and
/// by the deterministic `mock::MockNvApi` used for `-mock` / CI runs.
pub trait Backend {
    fn driver_version(&mut self) -> NvResult<(u32, String)>;
    /// The profiles to choose from. The current global profile may be left out, because the
    /// picker has its own entry for it.
    fn profiles(&mut self) -> NvResult<Vec<ProfileSummary>>;
    fn all_profiles(&mut self) -> NvResult<Vec<ProfileSummary>>;
    fn total_profile_count(&mut self) -> NvResult<usize>;
    /// Loads a profile. `resolve_ids` are additionally read with `DRS_GetSetting`
    /// so inherited/default values show up like they do upstream, where every
    /// known setting id is queried rather than only the profile's own entries.
    fn profile(&mut self, name: &str, resolve_ids: &[u32]) -> NvResult<ProfileData>;
    fn apply_edits(&mut self, profile: &str, edits: &ProfileEdits) -> NvResult<()>;
    fn import_nip(&mut self, profiles: &NipProfiles, mode: NipImportMode)
    -> NvResult<ImportReport>;
    fn restore_profile(&mut self, profile: &str) -> NvResult<()>;
    fn restore_all(&mut self) -> NvResult<()>;
    fn create_profile(&mut self, name: &str) -> NvResult<()>;
    fn delete_profile(&mut self, name: &str) -> NvResult<()>;
    fn add_application(
        &mut self,
        profile: &str,
        executable: &str,
        find_file: Option<&str>,
    ) -> NvResult<()>;
    fn delete_application(&mut self, profile: &str, program: &Program) -> NvResult<()>;
    fn save_text(&mut self, path: &std::path::Path) -> NvResult<()>;
    fn load_text(&mut self, path: &std::path::Path) -> NvResult<()>;
    fn available_setting_ids(&mut self) -> NvResult<Vec<u32>>;
    fn setting_name(&mut self, id: u32) -> NvResult<String>;
    fn describe_settings(&mut self, ids: &[u32]) -> Vec<(u32, DriverMetaEntry)>;
    fn scan_profiles(
        &mut self,
        just_modified: bool,
        progress: &mut dyn FnMut(u32),
    ) -> NvResult<ScanOutput>;
    /// Name of the profile that applies to each executable of each game, if any.
    fn find_profiles_by_path(
        &mut self,
        games: &[Vec<PathBuf>],
    ) -> NvResult<Vec<Vec<Option<String>>>>;
    /// Gives back memory that only speeds up operations that follow each other closely.
    fn release_memory(&mut self) {}
}

/// For each game, the profile of each of its executables.
pub type ExecutableProfiles = Vec<Vec<Option<String>>>;

/// Identifies the games of a lookup: consecutive ones, from `first` on, of the
/// numbered search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameRequest {
    pub search: u32,
    pub first: usize,
}

#[derive(Debug)]
pub enum DriverCommand {
    RefreshProfiles,
    LoadProfile {
        name: String,
        resolve_ids: Vec<u32>,
    },
    ApplyEdits {
        profile: String,
        edits: ProfileEdits,
    },
    CreateProfile(String),
    DeleteProfile(String),
    RestoreProfile(String),
    RestoreAll,
    AddApplication {
        profile: String,
        executable: String,
        find_file: Option<String>,
    },
    DeleteApplication {
        profile: String,
        program: Program,
    },
    ImportNip {
        paths: Vec<PathBuf>,
        mode: NipImportMode,
    },
    ExportNip {
        profiles: Vec<String>,
        path: PathBuf,
        include_predefined: bool,
    },
    ExportCustomized {
        path: PathBuf,
    },
    ExportNvidiaText(PathBuf),
    ImportNvidiaText(PathBuf),
    Scan {
        just_modified: bool,
    },
    Describe(Vec<u32>),
    /// Looks up the profiles of games by their executables; answered by
    /// `GamesMatched` with the same `request`.
    MatchGames {
        request: GameRequest,
        executables: Vec<Vec<PathBuf>>,
    },
    Shutdown,
}

#[derive(Debug)]
pub enum DriverEvent {
    Ready {
        driver_version: u32,
        branch: String,
        profiles: Vec<ProfileSummary>,
        total_profiles: usize,
        setting_ids: Vec<u32>,
        /// A non-fatal warning: the backend recovered but something is off
        /// (e.g. the profile enumeration was short). Shown in the status line
        /// rather than as an error popup.
        warning: Option<String>,
    },
    Profiles(Vec<ProfileSummary>),
    ProfileLoaded(ProfileData),
    /// Only the applications of this profile were changed.
    ApplicationsChanged(ProfileData),
    Done(String),
    /// Something that `Done` could not do. Unlike an `Error`, the rest is done.
    Incomplete(String),
    Error(String),
    /// Live progress of a modified-profile scan (0–100).
    ScanProgress(u32),
    ScanFinished(Box<ScanOutput>),
    /// Live progress of an export over all profiles; `current` counts up to
    /// `total` (1-based), reported like the scan progress above so the UI can
    /// show that a long export is moving.
    ExportProgress {
        current: usize,
        total: usize,
    },
    DescribedMeta(Vec<(u32, DriverMetaEntry)>),
    GamesMatched {
        request: GameRequest,
        profiles: Result<ExecutableProfiles, String>,
    },
}

pub struct DriverClient {
    tx: Sender<DriverCommand>,
    rx: Receiver<DriverEvent>,
    /// The user interface to wake up for events, once it exists.
    ui: Arc<OnceLock<egui::Context>>,
}

impl DriverClient {
    /// Starts to open the driver. This takes longer than creating the window, so it is
    /// started first and both run at the same time; see [`Self::connect_ui`].
    pub fn spawn(use_mock: bool) -> Self {
        let ui = Arc::new(OnceLock::new());
        let (cmd_tx, cmd_rx) = mpsc::channel::<DriverCommand>();
        let (event_tx, event_rx) = mpsc::channel::<DriverEvent>();
        // A failed spawn is practically unreachable (thread creation only
        // fails under resource exhaustion), but the UI must not wait forever
        // for a Ready that can never arrive: report through the regular error
        // path so the driver-failed/empty state shows instead of an endless
        // splash. (That state's retry cannot revive a dead worker, but it
        // still beats a panic in the UI process.)
        let spawned = {
            let worker_event_tx = event_tx.clone();
            let ui = Arc::clone(&ui);
            thread::Builder::new()
                .name("npi-nvapi".into())
                .spawn(move || worker(cmd_rx, worker_event_tx, ui, || open_backend(use_mock)))
        };
        if spawned.is_err() {
            let _ = event_tx.send(DriverEvent::Error(
                "failed to create the NVAPI worker thread".into(),
            ));
        }
        Self {
            tx: cmd_tx,
            rx: event_rx,
            ui,
        }
    }

    /// Call this before the first frame. That frame collects the events so far, and later
    /// ones request a new frame.
    pub fn connect_ui(&self, ctx: egui::Context) {
        let _ = self.ui.set(ctx);
    }

    pub fn send(&self, command: DriverCommand) {
        let _ = self.tx.send(command);
    }

    pub fn try_recv(&self) -> Option<DriverEvent> {
        self.rx.try_recv().ok()
    }
}

impl Drop for DriverClient {
    fn drop(&mut self) {
        let _ = self.tx.send(DriverCommand::Shutdown);
    }
}

/// How long the worker keeps the driver's database in memory after the last command.
/// Long enough to look through several profiles in a row.
const KEEP_MEMORY: Duration = Duration::from_secs(10);

fn worker(
    commands: Receiver<DriverCommand>,
    events: Sender<DriverEvent>,
    ui: Arc<OnceLock<egui::Context>>,
    mut open: impl FnMut() -> NvResult<Box<dyn Backend>>,
) {
    let send_event = |event| emit(&events, &ui, event);
    // Opened only together with its initial state: a retry has to deliver both.
    let mut connect = || {
        let mut backend = open().map_err(|error| error.to_string())?;
        crate::startup_trace::mark("driver opened");
        let ready = async_ready_state(&mut *backend)?;
        crate::startup_trace::mark("profiles listed");
        send_event(ready);
        Ok::<_, String>(backend)
    };

    // A failed init must not kill the worker: the empty state offers "Retry
    // connection", which arrives here as `RefreshProfiles` and reopens the
    // backend (upstream shows a message box; we keep the spinner instead).
    let mut backend = connect()
        .map_err(|error| send_event(DriverEvent::Error(error)))
        .ok();

    let mut last_resolve_ids: Vec<u32> = Vec::new();
    loop {
        let command = match commands.recv_timeout(KEEP_MEMORY) {
            Ok(command) => command,
            Err(RecvTimeoutError::Timeout) => {
                if let Some(backend) = backend.as_deref_mut() {
                    backend.release_memory();
                }
                match commands.recv() {
                    Ok(command) => command,
                    Err(_) => break,
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if matches!(command, DriverCommand::Shutdown) {
            break;
        }
        if backend.is_none() {
            // Only a reconnect attempt can revive the worker; anything else
            // just restates the failure so the UI never stalls silently.
            if matches!(command, DriverCommand::RefreshProfiles) {
                backend = connect()
                    .map_err(|error| send_event(DriverEvent::Error(error)))
                    .ok();
            } else {
                send_event(DriverEvent::Error("NVIDIA driver is unavailable.".into()));
            }
            continue;
        }
        let backend = backend.as_deref_mut().expect("checked above");
        // A panic in one command must not take down the worker (and with it
        // the UI's only line to the driver): contain it, surface it as a
        // regular error event, and keep serving the next command.
        let result: std::result::Result<Option<DriverEvent>, String> =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match command {
                DriverCommand::RefreshProfiles => backend
                    .profiles()
                    .map(|profiles| Some(DriverEvent::Profiles(profiles)))
                    .map_err(|e| e.to_string()),
                DriverCommand::LoadProfile { name, resolve_ids } => {
                    // Remembered so the reload after a mutation resolves the same ids.
                    last_resolve_ids = resolve_ids;
                    backend
                        .profile(&name, &last_resolve_ids)
                        .map(|profile| Some(DriverEvent::ProfileLoaded(profile)))
                        .map_err(|e| e.to_string())
                }
                DriverCommand::ApplyEdits { profile, edits } => {
                    let mutation =
                        |backend: &mut dyn Backend| backend.apply_edits(&profile, &edits);
                    mutate_then_reload(
                        backend,
                        &profile,
                        &last_resolve_ids,
                        mutation,
                        format!("Applied {} change(s)", edits.len()),
                    )
                }
                DriverCommand::CreateProfile(name) => {
                    let created = backend
                        .create_profile(&name)
                        .and_then(|_| backend.profile(&name, &last_resolve_ids));
                    // The list comes second: it opens the selected profile if none is open.
                    // After a failure, that leads back to a profile that exists.
                    send_event(match created {
                        Ok(profile) => DriverEvent::ProfileLoaded(profile),
                        Err(error) => DriverEvent::Error(error.to_string()),
                    });
                    backend
                        .profiles()
                        .map(|profiles| Some(DriverEvent::Profiles(profiles)))
                        .map_err(|e| e.to_string())
                }
                DriverCommand::DeleteProfile(name) => backend
                    .delete_profile(&name)
                    .and_then(|_| backend.profiles())
                    .map(|profiles| Some(DriverEvent::Profiles(profiles)))
                    .map_err(|e| e.to_string()),
                DriverCommand::RestoreProfile(profile) => {
                    let mutation = |backend: &mut dyn Backend| backend.restore_profile(&profile);
                    mutate_then_reload(
                        backend,
                        &profile,
                        &last_resolve_ids,
                        mutation,
                        "Profile defaults restored".into(),
                    )
                }
                DriverCommand::RestoreAll => backend
                    .restore_all()
                    .map(|_| {
                        Some(DriverEvent::Done(
                            "All driver profiles restored to defaults".into(),
                        ))
                    })
                    .map_err(|e| e.to_string()),
                DriverCommand::AddApplication {
                    profile,
                    executable,
                    find_file,
                } => {
                    let mutation = |backend: &mut dyn Backend| {
                        backend.add_application(&profile, &executable, find_file.as_deref())
                    };
                    mutate_then_reload(
                        backend,
                        &profile,
                        &last_resolve_ids,
                        mutation,
                        format!("Added {executable}"),
                    )
                    .map(applications_changed)
                }
                DriverCommand::DeleteApplication { profile, program } => {
                    let mutation =
                        |backend: &mut dyn Backend| backend.delete_application(&profile, &program);
                    mutate_then_reload(
                        backend,
                        &profile,
                        &last_resolve_ids,
                        mutation,
                        format!("Removed {}", program.name),
                    )
                    .map(applications_changed)
                }
                DriverCommand::ImportNip { paths, mode } => (|| {
                    let profiles = NipProfiles::merge_files(&paths)?;
                    let report = backend
                        .import_nip(&profiles, mode)
                        .map_err(|e| e.to_string())?;
                    send_event(DriverEvent::Done(report.summary(profiles.profiles.len())));
                    let conflicts = report.conflicts;
                    Ok((!conflicts.is_empty())
                        .then(|| DriverEvent::Incomplete(conflicts.join("\n"))))
                })(),
                DriverCommand::ExportNip {
                    profiles,
                    path,
                    include_predefined,
                } => export_profiles(backend, profiles, path, include_predefined),
                DriverCommand::ExportCustomized { path } => {
                    let progress = |current: usize, total: usize| {
                        send_event(DriverEvent::ExportProgress { current, total });
                    };
                    export_customized(backend, path, &mut { progress })
                }
                DriverCommand::ExportNvidiaText(path) => backend
                    .save_text(&path)
                    .map(|_| {
                        Some(DriverEvent::Done(format!(
                            "Exported NVIDIA text to {}",
                            path.display()
                        )))
                    })
                    .map_err(|e| e.to_string()),
                DriverCommand::ImportNvidiaText(path) => backend
                    .load_text(&path)
                    .map(|_| {
                        Some(DriverEvent::Done(format!(
                            "Imported NVIDIA text from {}",
                            path.display()
                        )))
                    })
                    .map_err(|e| e.to_string()),
                DriverCommand::Scan { just_modified } => {
                    let progress = |percent: u32| {
                        send_event(DriverEvent::ScanProgress(percent));
                    };
                    match backend.scan_profiles(just_modified, &mut { progress }) {
                        Ok(output) => Ok(Some(DriverEvent::ScanFinished(Box::new(output)))),
                        Err(error) => Err(error.to_string()),
                    }
                }
                DriverCommand::Describe(ids) => Ok(Some(DriverEvent::DescribedMeta(
                    backend.describe_settings(&ids),
                ))),
                DriverCommand::MatchGames {
                    request,
                    executables,
                } => {
                    // Reported in its own event: a failure here must not look like a
                    // failed profile operation.
                    let profiles = backend
                        .find_profiles_by_path(&executables)
                        .map_err(|e| e.to_string());
                    Ok(Some(DriverEvent::GamesMatched { request, profiles }))
                }
                DriverCommand::Shutdown => unreachable!(),
            }))
            .unwrap_or_else(|panic| {
                // Keep the panic detail when one exists; the message still
                // leads with the recovered-error shape the UI expects.
                let detail = panic.downcast_ref::<String>().cloned().or_else(|| {
                    panic
                        .downcast_ref::<&str>()
                        .map(|message| (*message).to_owned())
                });
                Err(match detail {
                    Some(detail) => format!("internal driver error (recovered): {detail}"),
                    None => "internal driver error (recovered)".into(),
                })
            });

        match result {
            Ok(Some(event)) => send_event(event),
            Ok(None) => {}
            Err(error) => send_event(DriverEvent::Error(error)),
        }
    }
}

/// Creates the backing store for a session (mock or real NVAPI).
pub fn open_backend(use_mock: bool) -> std::result::Result<Box<dyn Backend>, NvApiError> {
    if use_mock {
        return Ok(Box::new(crate::mock::MockNvApi::new_mock()));
    }
    #[cfg(target_os = "windows")]
    {
        crate::nvapi::NvApi::new().map(|api| Box::new(api) as Box<dyn Backend>)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = use_mock;
        Err(NvApiError::UnsupportedPlatform)
    }
}

fn async_ready_state(backend: &mut dyn Backend) -> std::result::Result<DriverEvent, String> {
    let (driver_version, branch) = backend.driver_version().map_err(|e| e.to_string())?;
    // The global profile list holds one small record per profile, so this is
    // fast — the per-setting detail only loads on demand later.
    let profiles = backend.profiles().map_err(|e| e.to_string())?;
    // Best-effort extras: the profile count and the exposed-setting-id list are
    // hints, not requirements — failures there must not fail startup.
    let expected_count = backend.total_profile_count().unwrap_or(profiles.len());
    let setting_ids = backend.available_setting_ids().unwrap_or_default();
    // The global profile may be left out of the list.
    let warning = (profiles.len() + 1 < expected_count).then(|| {
        format!(
            "Driver reported {} profiles but only {} could be listed.",
            expected_count,
            profiles.len()
        )
    });
    Ok(DriverEvent::Ready {
        driver_version,
        branch,
        profiles,
        total_profiles: expected_count,
        setting_ids,
        warning,
    })
}

fn mutate_then_reload(
    backend: &mut dyn Backend,
    profile: &str,
    resolve_ids: &[u32],
    mutation: impl FnOnce(&mut dyn Backend) -> NvResult<()>,
    done: String,
) -> std::result::Result<Option<DriverEvent>, String> {
    mutation(backend).map_err(|e| e.to_string())?;
    match backend.profile(profile, resolve_ids) {
        Ok(profile) => Ok(Some(DriverEvent::ProfileLoaded(profile))),
        // The mutation itself succeeded; hiding a failed re-read used to make
        // the change look like a no-op because the shown values stayed old.
        Err(error) => Ok(Some(DriverEvent::Done(format!(
            "{done} (warning: could not re-read profile: {error})"
        )))),
    }
}

fn applications_changed(event: Option<DriverEvent>) -> Option<DriverEvent> {
    match event {
        Some(DriverEvent::ProfileLoaded(profile)) => {
            Some(DriverEvent::ApplicationsChanged(profile))
        }
        event => event,
    }
}

fn export_profiles(
    backend: &mut dyn Backend,
    names: Vec<String>,
    path: PathBuf,
    include_predefined: bool,
) -> std::result::Result<Option<DriverEvent>, String> {
    let mut output = NipProfiles::default();
    for name in names {
        let profile = backend.profile(&name, &[]).map_err(|e| e.to_string())?;
        output
            .profiles
            .push(profile_to_nip(&profile, include_predefined));
    }
    output.write_utf16(&path)?;
    Ok(Some(DriverEvent::Done(format!(
        "Exported {} profile(s) to {}",
        output.profiles.len(),
        path.display()
    ))))
}

/// Everything the user created or changed. Reads all profiles, which takes a second: a backup
/// must not depend on when the last scan ran.
pub fn customized_profiles(
    backend: &mut dyn Backend,
    progress: &mut dyn FnMut(usize, usize),
) -> std::result::Result<NipProfiles, String> {
    let summaries = backend.all_profiles().map_err(|e| e.to_string())?;
    let total = summaries.len();
    let mut output = NipProfiles::default();
    for (index, summary) in summaries.iter().enumerate() {
        // The export runs serially over every profile and the UI queues behind
        // it; regular progress events keep the status line moving.
        progress(index + 1, total);
        let profile = backend
            .profile(&summary.name, &[])
            .map_err(|e| e.to_string())?;
        if profile.customized() {
            output.profiles.push(profile_to_nip(&profile, false));
        }
    }
    Ok(output)
}

fn export_customized(
    backend: &mut dyn Backend,
    path: PathBuf,
    progress: &mut dyn FnMut(usize, usize),
) -> std::result::Result<Option<DriverEvent>, String> {
    let output = customized_profiles(backend, progress)?;
    output.write_utf16(&path)?;
    Ok(Some(DriverEvent::Done(format!(
        "Exported {} customized profile(s) to {}",
        output.profiles.len(),
        path.display()
    ))))
}

fn emit(events: &Sender<DriverEvent>, ui: &OnceLock<egui::Context>, event: DriverEvent) {
    if events.send(event).is_ok()
        && let Some(ctx) = ui.get()
    {
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The driver usually starts to answer before the window exists.
    #[test]
    fn events_from_before_the_window_wait_for_it() {
        let driver = DriverClient::spawn(true);
        let ready = driver.rx.recv().expect("the worker runs");
        assert!(matches!(ready, DriverEvent::Ready { .. }), "{ready:?}");
        assert!(driver.ui.get().is_none());

        let ctx = egui::Context::default();
        driver.connect_ui(ctx.clone());
        let (woken_tx, woken) = mpsc::channel();
        ctx.set_request_repaint_callback(move |_| woken_tx.send(()).unwrap_or_default());
        driver.send(DriverCommand::RefreshProfiles);
        // The worker looks for the window after it has sent an event, so the first one can
        // still request a frame here. Without that frame, egui ignores further requests.
        let mut event = None;
        while event.is_none() {
            woken.recv().expect("the event requests a frame");
            let mut output = ctx.run_ui(egui::RawInput::default(), |_| event = driver.try_recv());
            output.textures_delta.clear();
        }
        assert!(matches!(event, Some(DriverEvent::Profiles(_))), "{event:?}");
    }

    /// Regression: the retry only listed the profiles, without version and settings.
    #[test]
    fn a_retry_after_an_incomplete_start_delivers_everything() {
        let (commands_tx, commands) = mpsc::channel();
        let (events_tx, events) = mpsc::channel();
        let mut starts = 0;
        let open = move || {
            starts += 1;
            let mut mock = crate::mock::MockNvApi::new_mock();
            mock.without_version = starts == 1;
            Ok(Box::new(mock) as Box<dyn Backend>)
        };
        for command in [DriverCommand::RefreshProfiles, DriverCommand::Shutdown] {
            commands_tx.send(command).expect("send");
        }
        worker(commands, events_tx, Arc::default(), open);
        let events: Vec<_> = events.iter().collect();
        assert!(
            matches!(
                events[..],
                [DriverEvent::Error(_), DriverEvent::Ready { .. }]
            ),
            "{events:?}"
        );
    }

    #[test]
    fn a_new_profile_is_in_the_list_and_a_failure_restores_it() {
        let driver = DriverClient::spawn(true);
        let next = || driver.rx.recv().expect("the worker runs");
        next();
        let listed = |event: DriverEvent| match event {
            DriverEvent::Profiles(profiles) => profiles.iter().filter(|p| p.name == "New").count(),
            event => panic!("{event:?}"),
        };
        driver.send(DriverCommand::CreateProfile("New".into()));
        assert!(matches!(next(), DriverEvent::ProfileLoaded(_)));
        assert_eq!(listed(next()), 1);
        driver.send(DriverCommand::CreateProfile("New".into()));
        assert!(matches!(next(), DriverEvent::Error(_)));
        assert_eq!(listed(next()), 1);
    }

    /// Regression: a profile of NVIDIA was missing if only its programs were changed.
    #[test]
    fn scans_and_exports_agree_about_a_profile_with_only_a_new_program() {
        let mut backend = open_backend(true).expect("mock");
        let check = |backend: &mut dyn Backend, expected: bool| {
            let output = customized_profiles(backend, &mut |_, _| {}).expect("export");
            let exported = output
                .profiles
                .iter()
                .any(|p| p.profile_name == "Starfield");
            assert_eq!(exported, expected);
            for just_modified in [true, false] {
                let scan = backend
                    .scan_profiles(just_modified, &mut |_| {})
                    .expect("scan");
                let count = scan
                    .modified_profiles
                    .iter()
                    .filter(|p| *p == "Starfield")
                    .count();
                assert_eq!(count, usize::from(expected));
            }
        };
        backend.restore_profile("Starfield").expect("restore");
        check(&mut *backend, false);
        backend
            .add_application("Starfield", "mod.exe", None)
            .expect("add");
        check(&mut *backend, true);
        backend
            .delete_application("Starfield", &Program::new("mod.exe", None))
            .expect("delete");
        check(&mut *backend, false);
    }
}
