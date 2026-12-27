#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

// On non-Windows hosts the NVAPI-backed implementation is not compiled, which makes
// several platform-specific symbols appear unused. Silence that cosmetic noise so
// cross-platform `cargo check` stays clean without weakening warnings on Windows.
#[cfg_attr(not(target_os = "windows"), allow(dead_code, unused_imports))]
mod app {
    include!(concat!(env!("OUT_DIR"), "/app_legacy.rs"));

    include!("original_ui.rs");
}
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod decrypt;
mod dlss;
mod driver;
mod driver_constants;
pub mod drs_util;
mod elevation;
mod file_assoc;
mod games;
#[cfg(test)]
mod integration_tests;
mod meta;
mod mock;
mod model;
mod nip;
mod profile_prefs;
include!(concat!(env!("OUT_DIR"), "/embedded_assets.rs"));
#[cfg_attr(not(target_os = "windows"), allow(dead_code, unused_imports))]
mod nvapi;
mod settings;
mod single_instance;
mod text_rendering;
mod updates;

use std::{env, path::PathBuf, process::ExitCode, thread};

use crate::driver::{Backend, open_backend};
use app::OriginalInspectorApp;
use nip::{NipImportMode, NipProfiles, profile_to_nip};

#[derive(Debug, Default)]
struct Cli {
    nip_files: Vec<PathBuf>,
    silent: bool,
    merge: bool,
    /// Explicitly requested import semantics from the command line
    /// (`-mergeImport` / `-replaceImport`). Seeds the import prompt.
    import_mode: Option<crate::settings::ImportMode>,
    export_customized: Option<PathBuf>,
    create_csn: Option<PathBuf>,
    show_only_csn: bool,
    disable_scan: bool,
    disable_transparency: bool,
    mock: bool,
    no_elevate: bool,
    unregister_file_type: bool,
    help: bool,
}

fn main() -> ExitCode {
    // When launched from a console, attach to it before any diagnostic is
    // printed; the GUI subsystem alone would silence every eprintln!/println!.
    // Must run before the first stdout/stderr use, and failures are ignored
    // silently (no parent console, or already attached).
    attach_parent_console();

    let cli = parse_cli();
    if cli.help {
        print_help();
        return ExitCode::SUCCESS;
    }

    // Run by the uninstaller, which must not see a window or an elevation prompt.
    if cli.unregister_file_type {
        if file_assoc::unregister() {
            file_assoc::notify_shell_changed();
        }
        return ExitCode::SUCCESS;
    }

    // Single-instance forwarding must happen before the elevation relaunch: a
    // double-clicked .nip while an instance is already running has to reach
    // that running instance, not spawn an unelevated twin that pops a second
    // UAC prompt before forwarding and exiting. `-silent` payloads are
    // forwarded as well — the receiving instance always shows its confirmation
    // prompt, so nothing is ever applied unattended — and only when no primary
    // accepted the payload does this process fall back to the headless import
    // or to becoming the primary itself.
    if !cli.mock && !cli.nip_files.is_empty() {
        let forwarded = single_instance::forward_to_running(&single_instance::ForwardedPayload {
            nip_files: cli.nip_files.clone(),
            merge: cli.merge,
            replace: !cli.merge,
            silent: false,
        });
        if forwarded {
            return ExitCode::SUCCESS;
        }
    }

    // The NVIDIA driver silently rejects writes for legacy/compatibility setting
    // ids from non-elevated processes (masked as NVAPI_SETTING_NOT_FOUND), so the
    // original WPF application requests administrator execution. Match that by
    // relaunching elevated once whenever the session can write driver settings;
    // declining the UAC prompt continues in a degraded mode with those rows
    // dimmed and writes explaining themselves. Read-only exports stay unelevated.
    #[cfg(target_os = "windows")]
    {
        let headless_read_only = cli.export_customized.is_some()
            || cli.create_csn.is_some()
            || (cli.silent && cli.nip_files.is_empty());
        if !cli.mock && !cli.no_elevate && !headless_read_only && !elevation::is_elevated() {
            // Lossy on purpose: a `windows_subsystem` process cannot show the
            // panic a non-UTF-8 argument would cause in `env::args`, and lossy
            // paths still reach the receiver's existence check.
            let arguments: Vec<String> = env::args_os()
                .skip(1)
                .map(|argument| argument.to_string_lossy().into_owned())
                .collect();
            if elevation::relaunch_elevated(&arguments) {
                return ExitCode::SUCCESS; // the elevated twin takes over
            }
        }
    }

    if cli.silent || cli.export_customized.is_some() || cli.create_csn.is_some() {
        return match run_headless(cli) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("nvoxide: {error}");
                ExitCode::FAILURE
            }
        };
    }

    let payload_receiver = match single_instance::startup_role() {
        Ok(receiver) => receiver,
        Err(error) => {
            eprintln!("nvoxide: single-instance bind failed: {error}");
            // The port is taken, so a primary exists but its token file was
            // not readable yet (simultaneous-launch race): retry forwarding
            // briefly before giving up.
            if !cli.mock && retry_forward_to_running(&cli) {
                return ExitCode::SUCCESS;
            }
            // Continuing into a second full UI would mean two windows editing
            // the same driver state; refuse instead of duplicating.
            show_warning_box(
                "nvoxide",
                "Another instance of nvoxide appears to be running, \
                 but it could not be reached for the single-instance handover.\n\n\
                 Please close the other instance and start the application again.",
            );
            return ExitCode::FAILURE;
        }
    };

    let startup_imports = cli.nip_files;
    let show_only_csn = cli.show_only_csn;
    let startup_import_mode = cli.import_mode;

    // Restore the persisted window geometry like the original application.
    let stored_settings = settings::UserSettings::load();
    // Register the .nip association best-effort like upstream (HKCU only). The
    // registration is only rewritten when it is missing, empty, or already ours
    // with a stale executable path — an association owned by another
    // application is never taken over, and a current one triggers no shell
    // notification. This runs on a short-lived background thread right before
    // the UI starts so the registry access and the shell notification never
    // delay the window; nothing in the UI depends on the result. Mock runs are
    // for tests and demos and must not touch the user's registry.
    if !cli.mock {
        thread::Builder::new()
            .name("npi-file-assoc".into())
            .spawn(|| {
                if file_assoc::register() {
                    file_assoc::notify_shell_changed();
                }
            })
            .ok();
    }

    // Everything is drawn by the CPU renderer of the egui fork: no GPU, driver or
    // shader compiler is involved, so this driver tool still starts when the
    // graphics driver itself is broken.
    let native_options = build_native_options(&stored_settings);
    let result = eframe::run_native(
        "nvoxide",
        native_options,
        Box::new(move |cc| {
            // The automatic startup update check lives in
            // `InspectorApp::poll_update_check` (first frame, off-thread);
            // nothing to do here besides constructing the app.
            Ok(Box::new(OriginalInspectorApp::new_with_forwarding(
                cc,
                startup_imports,
                show_only_csn,
                cli.disable_scan,
                cli.mock,
                payload_receiver,
                startup_import_mode,
            )))
        }),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("nvoxide: {error}");
            show_warning_box("nvoxide", &format!("nvoxide could not start:\n\n{error}"));
            ExitCode::FAILURE
        }
    }
}

/// Window geometry restore (settings.xml, upstream-compatible) for the CPU
/// renderer.
fn build_native_options(stored_settings: &settings::UserSettings) -> eframe::NativeOptions {
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("nvoxide")
        .with_inner_size([1400.0, 920.0])
        .with_min_inner_size([1000.0, 650.0])
        // The application draws its own window frame.
        .with_decorations(false)
        .with_resizable(true);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(EMBEDDED_APP_ICON_PNG) {
        viewport = viewport.with_icon(icon);
    }
    if stored_settings
        .window_state
        .eq_ignore_ascii_case("Maximized")
    {
        viewport = viewport.with_maximized(true);
    } else if stored_settings.window_width > 200
        && stored_settings.window_height > 200
        && (stored_settings.window_left != 0 || stored_settings.window_top != 0)
    {
        viewport = viewport
            .with_position([
                stored_settings.window_left as f32,
                stored_settings.window_top as f32,
            ])
            .with_inner_size([
                stored_settings.window_width as f32,
                stored_settings.window_height as f32,
            ]);
    }

    eframe::NativeOptions {
        viewport,
        persist_window: false,
        centered: stored_settings.window_width == 0,
        renderer: eframe::Renderer::Software,
        ..Default::default()
    }
}

fn run_headless(cli: Cli) -> Result<(), String> {
    let mut api = open_backend(cli.mock).map_err(|e| e.to_string())?;

    if !cli.nip_files.is_empty() {
        let profiles = NipProfiles::merge_files(&cli.nip_files)?;
        api.import_nip(
            &profiles,
            if cli.merge {
                NipImportMode::Merge
            } else {
                NipImportMode::Replace
            },
        )
        .map_err(|e| e.to_string())?;
        println!("Imported {} profile(s)", profiles.profiles.len());
    }

    if let Some(path) = cli.export_customized {
        let summaries = api.all_profiles().map_err(|e| e.to_string())?;
        let mut output = NipProfiles::default();
        for summary in summaries {
            let profile = api.profile(&summary.name, &[]).map_err(|e| e.to_string())?;
            if !summary.predefined
                || profile
                    .settings
                    .values()
                    .any(|setting| setting.customized())
            {
                output.profiles.push(profile_to_nip(&profile, false));
            }
        }
        output.write_utf16(&path)?;
        println!(
            "Exported {} customized profile(s) to {}",
            output.profiles.len(),
            path.display()
        );
    }

    if let Some(path) = cli.create_csn {
        create_csn(api.as_mut(), &path)?;
        println!("Wrote {}", path.display());
    }

    Ok(())
}

fn create_csn(api: &mut dyn Backend, path: &std::path::Path) -> Result<(), String> {
    let mut ids = api.available_setting_ids().map_err(|e| e.to_string())?;
    ids.sort_unstable();
    ids.dedup();
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<CustomSettingNames>\n  <Settings>\n",
    );
    for id in ids {
        let name = api
            .setting_name(id)
            .unwrap_or_else(|_| format!("Setting 0x{id:08X}"));
        xml.push_str("    <CustomSetting>\n");
        xml.push_str(&format!(
            "      <UserfriendlyName>{}</UserfriendlyName>\n",
            xml_escape(&name)
        ));
        xml.push_str(&format!("      <HexSettingID>0x{id:08X}</HexSettingID>\n"));
        xml.push_str("      <GroupName>Unknown</GroupName>\n      <SettingValues />\n");
        xml.push_str("    </CustomSetting>\n");
    }
    xml.push_str("  </Settings>\n</CustomSettingNames>\n");
    std::fs::write(path, xml).map_err(|e| e.to_string())
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// The bind failed, so a primary holds the single-instance port but its token
/// file was not readable yet. Retry forwarding a few times over ~1.5 s in case
/// the winner of a simultaneous launch has not published its token.
fn retry_forward_to_running(cli: &Cli) -> bool {
    let payload = single_instance::ForwardedPayload {
        nip_files: cli.nip_files.clone(),
        merge: cli.merge,
        replace: !cli.merge,
        silent: false,
    };
    for attempt in 0..5 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        if single_instance::forward_to_running(&payload) {
            return true;
        }
    }
    false
}

/// Win32 warning box for startup failures that happen before any window exists:
/// a `windows_subsystem` process has neither a window nor a console, so an
/// invisible exit would leave the user wondering why nothing happened.
#[cfg(target_os = "windows")]
fn show_warning_box(title: &str, text: &str) {
    const MB_ICONWARNING: u32 = 0x0000_0030;
    let wide_text: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let wide_title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide_text.as_ptr(),
            wide_title.as_ptr(),
            MB_ICONWARNING,
        );
    }
}

#[cfg(not(target_os = "windows"))]
fn show_warning_box(title: &str, text: &str) {
    eprintln!("{title}: {text}");
}

#[cfg(target_os = "windows")]
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(
        hwnd: *mut std::ffi::c_void,
        text: *const u16,
        caption: *const u16,
        flags: u32,
    ) -> i32;
}

/// Attaches this GUI-subsystem process to its parent console so `eprintln!`
/// diagnostics and `--help` output are visible in console launches. Best-effort:
/// failures (no parent console, already attached) are ignored silently.
#[cfg(target_os = "windows")]
fn attach_parent_console() {
    /// `ATTACH_PARENT_PROCESS` — `(DWORD)-1`.
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(target_os = "windows"))]
fn attach_parent_console() {}

#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn AttachConsole(process_id: u32) -> i32;
}

fn parse_cli() -> Cli {
    let mut cli = Cli::default();
    // `args_os` + lossy conversion: `env::args` panics on non-UTF-8 arguments,
    // and a `windows_subsystem` process cannot show that panic. Lossy paths
    // still work — forwarding canonicalizes them and the receiver checks
    // existence itself.
    let args = env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        match arg.to_ascii_lowercase().as_str() {
            "-silentimport" | "-silent" | "--silent" => cli.silent = true,
            "-replaceimport" => {
                cli.merge = false;
                cli.import_mode = Some(crate::settings::ImportMode::Replace);
            }
            "--merge" | "-merge" | "-mergeimport" => {
                cli.merge = true;
                cli.import_mode = Some(crate::settings::ImportMode::Merge);
            }
            "-showonlycsn" => cli.show_only_csn = true,
            "-disablescan" => cli.disable_scan = true,
            "-mock" => cli.mock = true,
            "-noelevate" | "--no-elevate" | "-noelevation" => cli.no_elevate = true,
            "-unregisterfiletype" => cli.unregister_file_type = true,
            // Kept for upstream command-line compatibility.
            "-disabletransparency" => cli.disable_transparency = true,
            // Both spellings are accepted: `-useSoftwareRendering` is what the
            // README and `--help` document, `-softwarerendering` is what earlier
            // builds of this port accepted. Rendering always happens on the CPU.
            "-usesoftwarerendering" | "-softwarerendering" => {}
            "-exportcustomized" => {
                let path = args
                    .get(index + 1)
                    .filter(|value| !value.starts_with('-'))
                    .map(PathBuf::from)
                    // Same default as the original, so existing scripts find the file.
                    .unwrap_or_else(|| PathBuf::from("nvidiaProfileInspector.nip"));
                if args
                    .get(index + 1)
                    .is_some_and(|value| !value.starts_with('-'))
                {
                    index += 1;
                }
                cli.export_customized = Some(path);
            }
            "-createcsn" => {
                let path = args
                    .get(index + 1)
                    .filter(|value| !value.starts_with('-'))
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("CustomSettingNames.generated.xml"));
                if args
                    .get(index + 1)
                    .is_some_and(|value| !value.starts_with('-'))
                {
                    index += 1;
                }
                cli.create_csn = Some(path);
            }
            "-h" | "--help" | "/?" => cli.help = true,
            _ if arg.to_ascii_lowercase().ends_with(".nip") => {
                cli.nip_files.push(PathBuf::from(arg))
            }
            _ => eprintln!("Ignoring unknown argument: {arg}"),
        }
        index += 1;
    }
    cli
}

fn print_help() {
    let lines = [
        "nvoxide - a Rust rewrite of Nvidia Profile Inspector",
        "",
        "Usage:",
        "  nvoxide [profiles.nip ...]",
        "",
        "Options:",
        "  -silentImport, -silent   Import .nip files without opening the UI",
        "  -mergeImport             Merge .nip imports instead of replace semantics",
        "  -replaceImport           Force replace semantics for .nip imports",
        "  -exportCustomized [file] Export all customized profiles and exit",
        "  -createCSN [file]        Generate a CustomSettingNames skeleton and exit",
        "  -showOnlyCSN             Start with a common (CSN) only view",
        "  -disableScan             Skip the startup modified-profiles scan",
        "  -useSoftwareRendering    Accepted for upstream compatibility (always rendered on the CPU)",
        "  -disableTransparency     Accepted for upstream compatibility",
        "  -mock                    Run against a deterministic mock driver (no GPU needed)",
        "  -noElevate               Do not relaunch elevated; legacy settings (01 - Compatibility) cannot be written then",
        "  -unregisterFileType      Remove this program's .nip file association and exit",
        "  -h, --help               Show this help",
    ];
    for line in lines {
        println!("{line}");
    }
}
