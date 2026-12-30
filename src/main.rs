#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

// On non-Windows hosts the NVAPI-backed implementation is not compiled, which makes
// several platform-specific symbols appear unused. Silence that cosmetic noise so
// cross-platform `cargo check` stays clean without weakening warnings on Windows.
#[cfg_attr(not(target_os = "windows"), allow(dead_code, unused_imports))]
mod app {
    include!(concat!(env!("OUT_DIR"), "/app_legacy.rs"));

    include!("original_ui.rs");
}
mod backdrop;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod decrypt;
mod dlss;
mod driver;
mod driver_constants;
pub mod drs_util;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod elevated_output;
mod elevation;
mod file_assoc;
mod games;
mod icons;
#[cfg(test)]
mod integration_tests;
mod message;
mod meta;
mod mock;
mod model;
mod nip;
mod profile_prefs;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod programs;
include!(concat!(env!("OUT_DIR"), "/embedded_assets.rs"));
#[cfg_attr(not(target_os = "windows"), allow(dead_code, unused_imports))]
mod nvapi;
mod settings;
#[cfg(target_os = "windows")]
mod setup;
#[cfg(target_os = "windows")]
mod setup_ui;
mod single_instance;
mod startup_trace;
mod text_rendering;
mod updates;
#[cfg(target_os = "windows")]
#[expect(unsafe_code, reason = "calls Windows functions")]
mod win32;

use std::{env, path::PathBuf, process::ExitCode, thread};

use crate::driver::{Backend, customized_profiles, open_backend};
use app::OriginalInspectorApp;
use elevated_output::Output;
use nip::{NipImportMode, NipProfiles};
use settings::ImportMode;

#[derive(Debug, Default)]
struct Cli {
    nip_files: Vec<PathBuf>,
    silent: bool,
    /// Explicitly requested import semantics from the command line
    /// (`-mergeImport` / `-replaceImport`). Seeds the import prompt.
    import_mode: Option<ImportMode>,
    export_customized: Option<PathBuf>,
    create_csn: Option<PathBuf>,
    show_only_csn: bool,
    disable_scan: bool,
    disable_transparency: bool,
    gpu: bool,
    mock: bool,
    no_elevate: bool,
    help: bool,
    /// Where the process without administrator rights waits for the messages.
    report_to: Option<String>,
}

impl Cli {
    /// Commands that need no window.
    fn headless(&self) -> bool {
        self.silent || self.writes_file()
    }

    fn writes_file(&self) -> bool {
        self.export_customized.is_some() || self.create_csn.is_some()
    }

    /// Whether a running instance can do everything that is asked for. It only imports; a file
    /// that is written after an import has to contain its result.
    fn can_be_forwarded(&self) -> bool {
        !self.mock && !self.writes_file() && (!self.silent || !self.nip_files.is_empty())
    }

    fn may_change_driver(&self) -> bool {
        !self.headless() || !self.nip_files.is_empty()
    }

    /// The running instance asks before it imports. Only an explicit mode replaces what the
    /// user chose there last; `-silent` has one, because it never asks.
    fn forwarded_payload(&self) -> single_instance::ForwardedPayload {
        let mode = self
            .import_mode
            .or(self.silent.then_some(ImportMode::Replace));
        single_instance::ForwardedPayload {
            nip_files: self.nip_files.clone(),
            merge: mode == Some(ImportMode::Merge),
            replace: mode == Some(ImportMode::Replace),
            silent: false,
        }
    }
}

/// Tells that the running instance did not take the files.
fn report_refused(cli: &Cli) -> ExitCode {
    eprintln!("nvoxide: {}", single_instance::REFUSED_TEXT);
    if !cli.headless() {
        message::show("nvoxide", single_instance::REFUSED_TEXT);
    }
    ExitCode::FAILURE
}

fn main() -> ExitCode {
    // When launched from a console, attach to it before any diagnostic is
    // printed; the GUI subsystem alone would silence every eprintln!/println!.
    // Must run before the first stdout/stderr use, and failures are ignored
    // silently (no parent console, or already attached).
    attach_parent_console();

    startup_trace::mark("process started");
    #[cfg(target_os = "windows")]
    if let Some(code) = setup::run() {
        std::process::exit(code);
    }
    let cli = parse_cli();
    if cli.help {
        print_help();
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
    let headless = cli.headless();
    let request = cli.forwarded_payload();
    if cli.can_be_forwarded() {
        match single_instance::forward_to_running(&request) {
            single_instance::Forwarded::Accepted => return ExitCode::SUCCESS,
            single_instance::Forwarded::Refused => return report_refused(&cli),
            single_instance::Forwarded::NoAnswer => {}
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
        if !cli.mock && !cli.no_elevate && cli.may_change_driver() && !elevation::is_elevated() {
            // Lossy on purpose: a `windows_subsystem` process cannot show the
            // panic a non-UTF-8 argument would cause in `env::args`, and lossy
            // paths still reach the receiver's existence check.
            let mut arguments: Vec<String> = env::args_os()
                .skip(1)
                .map(|argument| argument.to_string_lossy().into_owned())
                .collect();
            let receiver = headless
                .then(|| elevated_output::Receiver::start().ok())
                .flatten();
            if let Some(receiver) = &receiver {
                arguments.push(elevated_output::ARGUMENT.to_owned());
                arguments.push(receiver.address());
            }
            if let Some(process) = elevation::relaunch_elevated(&arguments) {
                // Once launched, never repeat an import, even if Windows loses the result.
                if !headless {
                    return ExitCode::SUCCESS;
                }
                let result = process.wait();
                let output = receiver.and_then(elevated_output::Receiver::finish);
                return elevated_exit_code(result, output);
            }
        }
    }

    if headless {
        let report_to = cli.report_to.clone();
        let mut output = Output::default();
        let result = run_headless(cli, &mut output.text);
        if let Err(error) = &result {
            output.errors = format!("nvoxide: {error}\n");
        }
        if !report_to.is_some_and(|address| output.send(&address)) {
            output.print();
        }
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }

    // The mock driver shares nothing with a real instance, so both can run. The instance
    // must live until the window is closed.
    let mut instance = None;
    if !cli.mock {
        match single_instance::start(&request) {
            single_instance::Start::First(first) => instance = Some(first),
            single_instance::Start::HandedOver => return ExitCode::SUCCESS,
            single_instance::Start::Refused => return report_refused(&cli),
            single_instance::Start::NoAnswer => {
                message::show(
                    "nvoxide is already running",
                    "The running nvoxide does not respond. Close its window, or end it in Task \
                     Manager, and start nvoxide again.",
                );
                return ExitCode::FAILURE;
            }
        }
    }
    let payload_receiver = instance.as_mut().and_then(|first| first.payloads.take());

    // At the same time as the window, because each takes a while.
    let driver = driver::DriverClient::spawn(cli.mock);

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

    let backdrop = backdrop::Backdrop::requested(
        &stored_settings.win11_backdrop_mode,
        cli.disable_transparency,
    );
    let native_options = build_native_options(&stored_settings, backdrop, cli.gpu);
    startup_trace::mark("window requested");
    let result = eframe::run_native(
        "nvoxide",
        native_options,
        Box::new(move |cc| {
            // The automatic startup update check lives in
            // `InspectorApp::poll_update_check` (first frame, off-thread);
            // nothing to do here besides constructing the app.
            let mut app = OriginalInspectorApp::new_with_forwarding(
                cc,
                driver,
                startup_imports,
                show_only_csn,
                cli.disable_scan,
                cli.mock,
                payload_receiver,
                startup_import_mode,
            );
            app.set_backdrop(cc, backdrop);
            Ok(Box::new(app))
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

/// Restore the upstream window geometry and select a presenter for this run.
fn build_native_options(
    stored_settings: &settings::UserSettings,
    backdrop: backdrop::Backdrop,
    gpu: bool,
) -> eframe::NativeOptions {
    let transparent = backdrop != backdrop::Backdrop::Opaque;
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("nvoxide")
        .with_transparent(transparent)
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

    let mut options = eframe::NativeOptions {
        viewport,
        persist_window: false,
        centered: stored_settings.window_width == 0,
        renderer: eframe::Renderer::Software,
        ..Default::default()
    };
    if gpu {
        options.renderer = eframe::Renderer::Wgpu;
        if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup
        {
            #[cfg(windows)]
            {
                setup.instance_descriptor.backends = wgpu::Backends::DX12;
                if transparent {
                    setup
                        .instance_descriptor
                        .backend_options
                        .dx12
                        .presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
                }
            }
            #[cfg(target_os = "linux")]
            {
                setup.instance_descriptor.backends = wgpu::Backends::VULKAN;
            }
        }
    }
    options
}

#[cfg(target_os = "windows")]
fn elevated_exit_code(result: std::io::Result<u32>, output: Option<Output>) -> ExitCode {
    if let Some(output) = &output {
        output.print();
    }
    match result {
        Ok(0) => return ExitCode::SUCCESS,
        // Its own message says more.
        Ok(_) if output.is_some_and(|output| !output.errors.is_empty()) => {}
        Ok(code) => {
            eprintln!("nvoxide: the command with administrator rights failed (exit code {code})")
        }
        Err(error) => eprintln!(
            "nvoxide: could not determine the result of the elevated command ({error}). It may have run. Check the result before retrying."
        ),
    }
    ExitCode::FAILURE
}

/// Adds what was done to `text`, also if a later step fails.
fn run_headless(cli: Cli, text: &mut String) -> Result<(), String> {
    let mut say = |line: String| {
        text.push_str(&line);
        text.push('\n');
    };
    let mut api = open_backend(cli.mock).map_err(|e| e.to_string())?;
    let mut conflicts = Vec::new();

    if !cli.nip_files.is_empty() {
        let profiles = NipProfiles::merge_files(&cli.nip_files)?;
        let mode = if cli.import_mode == Some(ImportMode::Merge) {
            NipImportMode::Merge
        } else {
            NipImportMode::Replace
        };
        let report = api.import_nip(&profiles, mode).map_err(|e| e.to_string())?;
        say(report.summary(profiles.profiles.len()));
        conflicts = report.conflicts;
    }

    if let Some(path) = cli.export_customized {
        let output = customized_profiles(api.as_mut(), &mut |_, _| {})?;
        output.write_utf16(&path)?;
        say(format!(
            "Exported {} customized profile(s) to {}",
            output.profiles.len(),
            path.display()
        ));
    }

    if let Some(path) = cli.create_csn {
        create_csn(api.as_mut(), &path)?;
        say(format!("Wrote {}", path.display()));
    }

    if conflicts.is_empty() {
        Ok(())
    } else {
        Err(conflicts.join("\nnvoxide: "))
    }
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

/// Win32 warning box for startup failures that happen before any window exists:
/// a `windows_subsystem` process has neither a window nor a console, so an
/// invisible exit would leave the user wondering why nothing happened.
#[cfg(target_os = "windows")]
fn show_warning_box(title: &str, text: &str) {
    win32::show_warning(title, text);
}

#[cfg(not(target_os = "windows"))]
fn show_warning_box(title: &str, text: &str) {
    eprintln!("{title}: {text}");
}

/// Attaches this GUI-subsystem process to its parent console so `eprintln!`
/// diagnostics and `--help` output are visible in console launches. Best-effort:
/// failures (no parent console, already attached) are ignored silently.
#[cfg(target_os = "windows")]
fn attach_parent_console() {
    win32::attach_parent_console();
}

#[cfg(not(target_os = "windows"))]
fn attach_parent_console() {}

fn parse_cli() -> Cli {
    // `args_os` + lossy conversion: `env::args` panics on non-UTF-8 arguments,
    // and a `windows_subsystem` process cannot show that panic. Lossy paths
    // still work — forwarding canonicalizes them and the receiver checks
    // existence itself.
    let args = env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    parse_arguments(&args)
}

fn parse_arguments(args: &[String]) -> Cli {
    let mut cli = Cli::default();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        match arg.to_ascii_lowercase().as_str() {
            "-silentimport" | "-silent" | "--silent" => cli.silent = true,
            "-replaceimport" => cli.import_mode = Some(ImportMode::Replace),
            "--merge" | "-merge" | "-mergeimport" => cli.import_mode = Some(ImportMode::Merge),
            "-showonlycsn" => cli.show_only_csn = true,
            "-disablescan" => cli.disable_scan = true,
            "-mock" => cli.mock = true,
            "-noelevate" | "--no-elevate" | "-noelevation" => cli.no_elevate = true,
            "-disabletransparency" => cli.disable_transparency = true,
            // Both spellings are accepted: `-useSoftwareRendering` is what the
            // README and `--help` document, `-softwarerendering` is what earlier
            // builds of this port accepted.
            "-usesoftwarerendering" | "-softwarerendering" => cli.gpu = false,
            "-usegpurendering" => cli.gpu = true,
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
            "-reportto" => {
                index += 1;
                cli.report_to = args.get(index).cloned();
            }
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
        "  -useSoftwareRendering    Use the CPU renderer (default)",
        "  -useGpuRendering         Use Direct3D 12 on Windows or Vulkan on Linux",
        "  -disableTransparency     Use solid window chrome for this run",
        "  -mock                    Run against a deterministic mock driver (no GPU needed)",
        "  -noElevate               Do not relaunch elevated; legacy settings (01 - Compatibility) cannot be written then",
        "  -uninstall               Remove an installed nvoxide",
        "  -h, --help               Show this help",
    ];
    for line in lines {
        println!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "windows")]
    #[test]
    fn a_missing_elevated_result_is_a_failure() {
        assert_eq!(elevated_exit_code(Ok(0), None), ExitCode::SUCCESS);
        assert_eq!(elevated_exit_code(Ok(1), None), ExitCode::FAILURE);
        let output = Output {
            errors: "nvoxide: reason\n".into(),
            ..Output::default()
        };
        assert_eq!(elevated_exit_code(Ok(1), Some(output)), ExitCode::FAILURE);
        assert_eq!(
            elevated_exit_code(Err(std::io::Error::other("no handle")), None),
            ExitCode::FAILURE
        );
    }

    fn cli(arguments: &str) -> Cli {
        let arguments: Vec<String> = arguments.split(' ').map(str::to_owned).collect();
        parse_arguments(&arguments)
    }

    #[test]
    fn renderer_selection_is_independent_of_transparency() {
        assert!(!cli("-mock").gpu);
        let options = cli("-useSoftwareRendering -useGpuRendering -disableTransparency");
        assert!(options.gpu && options.disable_transparency);
        assert!(!cli("-useGpuRendering -softwareRendering").gpu);
    }

    /// Regression: a command with administrator rights only left its exit code.
    #[test]
    fn a_headless_command_reports_what_it_did_and_why_it_failed() {
        let folder = env::temp_dir().join(format!("nvoxide-headless-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("folder");
        let mut cli = cli("-mock -silent -exportCustomized out.nip -reportTo 1:abc");
        assert_eq!(cli.report_to.as_deref(), Some("1:abc"));
        cli.export_customized = Some(folder.join("out.nip"));
        cli.create_csn = Some(folder.join("missing").join("csn.xml"));
        let mut text = String::new();
        assert!(run_headless(cli, &mut text).is_err());
        assert!(text.starts_with("Exported "), "{text}");
        std::fs::remove_dir_all(folder).expect("clean up");
    }

    /// Regression: "replace" was suggested whenever `-mergeImport` was missing.
    #[test]
    fn a_running_instance_gets_only_an_explicit_import_mode() {
        for (arguments, merge, replace) in [
            ("a.nip", false, false),
            ("a.nip -mergeImport", true, false),
            ("a.nip -replaceImport", false, true),
            ("a.nip -silent", false, true),
            ("a.nip -silent -mergeImport", true, false),
        ] {
            let payload = cli(arguments).forwarded_payload();
            assert_eq!(
                (payload.merge, payload.replace),
                (merge, replace),
                "{arguments}"
            );
        }
    }

    /// Regression: with a running instance, the export was skipped; without one, the import ran
    /// without administrator rights.
    #[test]
    fn an_import_with_an_export_is_done_completely() {
        for (arguments, forwarded, changes) in [
            ("a.nip", true, true),
            ("-disableScan", true, true),
            ("-silent a.nip", true, true),
            ("-silent", false, false),
            ("-exportCustomized out.nip", false, false),
            ("-exportCustomized out.nip a.nip", false, true),
            ("-silent a.nip -createCSN out.xml", false, true),
        ] {
            let cli = cli(arguments);
            assert_eq!(cli.can_be_forwarded(), forwarded, "{arguments}");
            assert_eq!(cli.may_change_driver(), changes, "{arguments}");
        }
    }
}
