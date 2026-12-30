//! egui front end — feature-complete port of the WPF MainWindow/MainViewModel layer.

use std::{
    collections::{BTreeSet, HashMap, HashSet, VecDeque},
    path::PathBuf,
};

use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::{
    dlss,
    driver::{DriverClient, DriverCommand, DriverEvent, GameRequest},
    games::GameLibrary,
    meta::{
        DrsMetaService, MetaSources, ResolutionOptions, ScannedMetaSource, Source, XmlEntry,
        XmlMetaSource, parse_csn_bytes,
    },
    model::{ProfileData, ProfileEdits, ProfileSummary, SettingEdit, SettingType, SettingValue},
    nip::NipImportMode,
    nvapi::ScanOutput,
    profile_prefs::{
        PickerEntry, PickerList, ProfileFilter, ProfileKind, ProfilePrefs, is_same_profile,
    },
    settings::{GLOBAL_PROFILE_NAME, ImportMode, UserSettings},
    single_instance::{self, ForwardedPayload},
};

const PERSIST_KEY: &str = "npi-rs-state";
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const ORIGINAL_REPOSITORY: &str = "https://github.com/Orbmu2k/nvidiaProfileInspector";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SessionState {
    /// Window geometry is stored via eframe's own mechanism; kept for compatibility.
    dark_mode_hint: bool,
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            dark_mode_hint: true,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct BitEditor {
    id: u32,
    name: String,
    setting_type: SettingType,
    value: u64,
    open: bool,
    /// Editable hex representation, kept in sync with `value`.
    hex_text: String,
    /// Substring filter over the bit descriptions.
    filter: String,
}

#[derive(Debug, Clone)]
pub(crate) enum Confirmation {
    RestoreProfile(String),
    RestoreAll,
    DeleteProfile(String),
    /// Opening another profile while changes are staged.
    DiscardEdits(NextProfile),
    RemoveApplication {
        profile: String,
        program: crate::programs::Program,
    },
    ImportPrompt {
        paths: Vec<PathBuf>,
        suggested: Option<ImportMode>,
    },
}

#[derive(Debug, Clone)]
pub(crate) enum NextProfile {
    Existing(String),
    New(String),
}

/// A batch of `.nip` files waiting for the user to pick Replace vs Merge.
#[derive(Debug, Clone)]
pub(crate) struct PendingImport {
    pub paths: Vec<PathBuf>,
    /// Explicitly requested mode (`-mergeImport`, forwarded flags). `None`
    /// means "preselect the persisted preference".
    pub suggested: Option<ImportMode>,
}

impl PendingImport {
    pub(crate) fn new(paths: Vec<PathBuf>, suggested: Option<ImportMode>) -> Self {
        Self { paths, suggested }
    }
}

pub struct InspectorApp {
    driver: DriverClient,
    settings: UserSettings,
    profile_meta_service: DrsMetaService,
    pending_describe_ids: HashSet<u32>,
    pub(crate) scan_in_progress: bool,

    profiles: Vec<ProfileSummary>,
    total_profile_count: usize,
    driver_version: Option<u32>,
    driver_branch: String,
    /// Set when the backend failed to initialize at all (missing driver/DLL).
    /// Drives the empty-state "retry" guidance instead of a bare spinner.
    driver_failed: bool,
    /// The profile that actions work on; `None` while another one loads.
    profile: Option<ProfileData>,
    /// The profile shown until the next one has loaded (see `OutgoingProfile`).
    outgoing: Option<OutgoingProfile>,
    selected_profile: String,
    global_selected: bool,
    /// Name the driver reports for the base profile (upstream `_baseProfileName`).
    /// Selecting it is equivalent to selecting `GLOBAL DRIVER PROFILE`.
    base_profile_name: String,
    /// Profile name a pending `LoadProfile` was issued for, so the selection keeps
    /// showing `GLOBAL DRIVER PROFILE` instead of the driver's base profile name.
    pending_profile_request: Option<String>,

    search: String,
    group_filter: String,
    restored_view_checked: bool,
    edits: ProfileEdits,
    edit_text: HashMap<u32, String>,
    selected_setting_id: Option<u32>,

    /// None until the first scan, including when scans are disabled.
    modified_profiles: Option<Vec<String>>,
    scan_progress: u32,
    show_only_csn: bool,

    create_profile_open: bool,
    new_profile_name: String,
    add_application_open: bool,
    /// What the last import could not do, shown until it is closed.
    pub(crate) import_problems: Option<String>,
    new_application: NewApplication,
    /// One-shot focus request for the dialog text field; set when the dialog
    /// opens, consumed on the first frame so Tab navigation keeps working.
    dialog_focus_requested: bool,
    new_find_file: String,
    bit_editor: Option<BitEditor>,
    /// Answered first-come-first-served: prompts are queued and shown in the
    /// order they arrived, like upstream's sequential message pump.
    confirmations: VecDeque<Confirmation>,
    /// Transient note with the wall-clock instant it expires (see `show_snackbar`).
    snackbar: Option<(String, String, std::time::Instant)>,
    about_open: bool,
    /// A GitHub update check is in flight; polled each frame until it lands.
    pub(crate) update_check: Option<std::sync::mpsc::Receiver<crate::updates::UpdateStatus>>,
    /// Last completed update result, shown in the About dialog.
    pub(crate) update_status: Option<crate::updates::UpdateStatus>,
    /// The update About section reflects if no check has run yet this session.
    pub(crate) update_auto_checked: bool,
    status_note: String,
    /// Catalog file name and the external file replacing the built-in copy, if any.
    catalog_origins: [(&'static str, Option<PathBuf>); 2],
    error: Option<String>,
    pub(crate) dev_mode: bool,
    /// Whether the process runs with an administrator token. The NVIDIA driver
    /// refuses writes for legacy/compatibility setting ids from non-elevated
    /// processes, so this gates editing of those rows (upstream requires admin
    /// via its manifest).
    pub(crate) elevated: bool,
    /// One-shot guard for the startup work-area clamp.
    geometry_clamped: bool,
    pub(crate) import_mode: ImportMode,
    pending_apply: bool,
    skip_initial_scan: bool,
    initial_scan_done: bool,
    dirty_settings: bool,
    forwarded: Option<std::sync::mpsc::Receiver<ForwardedPayload>>,

    // Presentation state owned by the upstream-style UI layer.
    pub(crate) profile_picker_open: bool,
    pub(crate) profile_search: String,
    pub(crate) profile_pick_index: usize,
    pub(crate) profile_prefs: ProfilePrefs,
    pub(crate) profile_picker_list: PickerList,
    pub(crate) games: GameLibrary,
    mock: bool,
    /// Search text `profile_picker_list` was built for; `None` forces a rebuild.
    pub(crate) profile_picker_list_query: Option<String>,
    /// Profile whose deletion was requested. It stops being a favorite once the
    /// driver's profile list confirms that it is gone.
    deleting_profile: Option<String>,
    /// Last pointer position seen while the picker was open. Hover only steals
    /// the keyboard selection when the mouse actually moved, so arrow-key
    /// navigation is not overwritten by a resting cursor.
    profile_picker_pointer: Option<egui::Pos2>,
    pub(crate) group_filter_open: bool,
    pub(crate) value_menu: Option<ValueMenu>,
    pub(crate) defaults_menu_open: bool,
    pub(crate) export_menu_open: bool,
    pub(crate) import_menu_open: bool,
    pub(crate) modified_menu_open: bool,
    pub(crate) pending_imports: Vec<PendingImport>,
    pub(crate) last_viewport_rect: Option<egui::Rect>,
    pub(crate) last_maximized: bool,
    /// The current press started a window resize.
    resize_active: bool,
    /// Window edge under the pointer in this frame, if it can be resized.
    resize_direction: Option<egui::viewport::ResizeDirection>,
    pub(crate) auto_select_first_setting: bool,
    pub(crate) debug_autofit_pending: bool,
    /// Geometry applied via viewport commands on the first frame (settings.xml).
    pub(crate) pending_geometry: Option<(egui::Vec2, egui::Vec2, bool)>,
    /// Memoized result of `layout_visible_ids` — rebuilding it means resolving
    /// metadata and sorting several thousand ids, far too much for every frame.
    visible_cache: Vec<u32>,
    visible_cache_key: Option<VisibleKey>,
    pub(crate) filter_menu_open: bool,
    /// Set by Ctrl+F; the search field picks it up on the next frame.
    pub(crate) focus_search_requested: bool,
    /// Upstream's CollapsibleWrapPanel state for the application chip strip.
    pub(crate) applications_expanded: bool,
    /// Set when the selection moved by keyboard; the list scrolls it into view
    /// on the next frame (upstream's ScrollIntoViewForListView behavior).
    pub(crate) scroll_to_selected: bool,
    /// Set for driver mutations that rewrite whole profiles (restore-all,
    /// imports); the current profile is re-read once they report success.
    reload_profile_after_done: bool,
    /// A column-resize drag is in flight; the layout persists once on release.
    pub(crate) column_drag_active: bool,
}

/// Everything `layout_visible_ids` reads; a change in any of it invalidates the
/// cached id list.
#[derive(Debug, Clone, PartialEq, Eq)]
struct VisibleKey {
    search: String,
    group_filter: String,
    modified_only: bool,
    dev_mode: bool,
    show_active_from_disabled_sources: bool,
    favorites: Vec<u32>,
    meta_generation: u64,
    profile: String,
    profile_settings: usize,
    edits: usize,
}

pub(crate) fn is_maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized).unwrap_or(false)
}

/// Width of the strip along the window border that resizes the window.
pub(crate) const RESIZE_EDGE: f32 = 6.0;

/// The resize direction for a pointer position, and the area around it in which
/// that answer stays the same.
fn window_resize_zone(
    screen: egui::Rect,
    pos: egui::Pos2,
) -> (Option<egui::viewport::ResizeDirection>, egui::Rect) {
    use egui::viewport::ResizeDirection as Dir;

    // Splits one axis into edge, corner, middle, corner, edge.
    let band = |value: f32, range: egui::Rangef| {
        let limits = [
            f32::NEG_INFINITY,
            range.min + RESIZE_EDGE,
            range.min + RESIZE_CORNER,
            range.max - RESIZE_CORNER,
            range.max - RESIZE_EDGE,
            f32::INFINITY,
        ];
        let index = limits[1..5].iter().filter(|limit| value >= **limit).count();
        // `Rect::contains` includes the upper bound, the bands do not.
        (
            index,
            egui::Rangef::new(limits[index], limits[index + 1] - 0.01),
        )
    };
    let (x, x_range) = band(pos.x, screen.x_range());
    let (y, y_range) = band(pos.y, screen.y_range());
    let direction = match (x, y) {
        (0 | 1, 0 | 1) => Some(Dir::NorthWest),
        (3 | 4, 0 | 1) => Some(Dir::NorthEast),
        (0 | 1, 3 | 4) => Some(Dir::SouthWest),
        (3 | 4, 3 | 4) => Some(Dir::SouthEast),
        (0, _) => Some(Dir::West),
        (4, _) => Some(Dir::East),
        (_, 0) => Some(Dir::North),
        (_, 4) => Some(Dir::South),
        _ => None,
    };
    (direction, egui::Rect::from_x_y_ranges(x_range, y_range))
}

#[cfg(test)]
mod resize_zone_tests {
    use super::*;
    use egui::{Pos2, Rect, Vec2, viewport::ResizeDirection as Dir};

    #[test]
    fn edges_corners_and_interior() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 650.0));
        let at = |x, y| window_resize_zone(screen, Pos2::new(x, y)).0;
        assert_eq!(at(500.0, 0.0), Some(Dir::North));
        assert_eq!(
            at(500.0, 6.0),
            None,
            "the title bar starts right below the strip"
        );
        assert_eq!(at(500.0, 649.0), Some(Dir::South));
        assert_eq!(at(0.0, 300.0), Some(Dir::West));
        assert_eq!(at(999.0, 300.0), Some(Dir::East));
        assert_eq!(at(990.0, 300.0), None, "the scroll bar is not in the strip");
        assert_eq!(at(10.0, 10.0), Some(Dir::NorthWest));
        assert_eq!(at(990.0, 3.0), Some(Dir::NorthEast));
        assert_eq!(at(3.0, 640.0), Some(Dir::SouthWest));
        assert_eq!(at(985.0, 635.0), Some(Dir::SouthEast));
    }

    /// Every position where the cursor differs must lie outside the zone, or the
    /// old cursor stays until something else repaints.
    #[test]
    fn the_zone_never_spans_two_cursors() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 80.0));
        let points: Vec<Pos2> = (0..=200)
            .flat_map(|x| (0..=160).map(move |y| Pos2::new(x as f32 / 2.0, y as f32 / 2.0)))
            .collect();
        for from in points.iter().step_by(37) {
            let (direction, zone) = window_resize_zone(screen, *from);
            assert!(zone.contains(*from), "{from:?}");
            for to in points.iter().filter(|to| zone.contains(**to)) {
                assert_eq!(
                    window_resize_zone(screen, *to).0,
                    direction,
                    "{from:?} -> {to:?}"
                );
            }
        }
    }
}

/// Loads embedded-first, external-file-overridden XML catalogs like upstream's
/// EmbeddedResourceHelper + AppBootstrapper.IsExternalCustomSettings logic. A
/// broken or empty external file falls back to the embedded catalog instead of
/// wiping the whole metadata database. Also returns the external file's path when
/// it is the one in use, so the UI can show where the names come from.
fn load_catalog_entries(
    file_name: &str,
    embedded: &'static [u8],
) -> (HashMap<u32, XmlEntry>, Option<PathBuf>) {
    let parse_embedded = |bytes: &[u8]| -> HashMap<u32, XmlEntry> {
        match parse_csn_bytes(bytes) {
            Ok(entries) => entries.into_iter().collect(),
            Err(error) => {
                eprintln!("Failed to parse {file_name}: {error}");
                HashMap::new()
            }
        }
    };

    // Only the application's own folder counts: this process usually runs
    // elevated, and its working directory is whatever the caller had.
    let external = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|parent| parent.join(file_name)))
        .filter(|path| path.is_file())
        .and_then(|path| std::fs::read(&path).ok().map(|raw| (path, raw)));
    match external {
        Some((path, raw)) if !raw.is_empty() => match parse_csn_bytes(&raw) {
            Ok(entries) => (entries.into_iter().collect(), Some(path)),
            Err(error) => {
                eprintln!(
                    "Ignoring broken external catalog {} ({error}); using embedded {file_name}",
                    path.display()
                );
                (parse_embedded(embedded), None)
            }
        },
        Some((path, _)) => {
            eprintln!(
                "Ignoring empty external catalog {}; using embedded {file_name}",
                path.display()
            );
            (parse_embedded(embedded), None)
        }
        None => (parse_embedded(embedded), None),
    }
}

#[cfg(test)]
mod catalog_tests {
    use super::*;

    const TEST_EMBEDDED: &[u8] = b"<CustomSettingNames><Settings><CustomSetting><UserfriendlyName>Embedded Entry</UserfriendlyName><HexSettingID>0x11</HexSettingID></CustomSetting></Settings></CustomSettingNames>";

    /// Removes its file even when an assertion fails (panics unwind through Drop).
    struct RemoveOnDrop(std::path::PathBuf);
    impl Drop for RemoveOnDrop {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn external_catalog_path(name: &str) -> std::path::PathBuf {
        // The exe-dir candidate is the only one a test can control deterministically:
        // the test binary's own directory.
        std::env::current_exe()
            .expect("test binary path")
            .parent()
            .expect("exe dir")
            .join(name)
    }

    #[test]
    fn broken_external_catalog_falls_back_to_embedded() {
        let path = external_catalog_path("CustomSettingNames.broken-test.xml");
        std::fs::write(&path, b"<CustomSettingNames><Settings><CustomSetting>")
            .expect("write broken file");
        let _guard = RemoveOnDrop(path);

        let (entries, external) =
            load_catalog_entries("CustomSettingNames.broken-test.xml", TEST_EMBEDDED);
        assert_eq!(
            entries.len(),
            1,
            "broken external file must fall back to embedded"
        );
        assert_eq!(external, None);
        assert_eq!(
            entries.values().next().expect("entry").name,
            "Embedded Entry"
        );
    }

    #[test]
    fn empty_external_catalog_falls_back_to_embedded() {
        let path = external_catalog_path("CustomSettingNames.empty-test.xml");
        std::fs::write(&path, b"").expect("write empty file");
        let _guard = RemoveOnDrop(path);

        let (entries, external) =
            load_catalog_entries("CustomSettingNames.empty-test.xml", TEST_EMBEDDED);
        assert_eq!(
            entries.len(),
            1,
            "empty external file must fall back to embedded"
        );
        assert_eq!(external, None);
        assert_eq!(
            entries.values().next().expect("entry").name,
            "Embedded Entry"
        );
    }

    #[test]
    fn valid_external_catalog_still_overrides_embedded() {
        let path = external_catalog_path("CustomSettingNames.override-test.xml");
        std::fs::write(
            &path,
            b"<CustomSettingNames><Settings><CustomSetting><UserfriendlyName>External Entry</UserfriendlyName><HexSettingID>0x22</HexSettingID></CustomSetting></Settings></CustomSettingNames>",
        )
        .expect("write external file");
        let _guard = RemoveOnDrop(path);

        let (entries, external) =
            load_catalog_entries("CustomSettingNames.override-test.xml", TEST_EMBEDDED);
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries.values().next().expect("entry").name,
            "External Entry"
        );
        assert!(
            external.is_some(),
            "the UI must be able to report the override"
        );
    }

    #[test]
    fn stray_cwd_catalog_file_is_ignored() {
        // A stray file in whatever directory the process happens to start in, or
        // its `assets` folder, must not replace the database.
        let stray = std::env::current_dir()
            .expect("cwd")
            .join("assets")
            .join("CustomSettingNames.stray-cwd-test.xml");
        std::fs::write(
            &stray,
            b"<CustomSettingNames><Settings><CustomSetting><UserfriendlyName>Stray Entry</UserfriendlyName><HexSettingID>0x33</HexSettingID></CustomSetting></Settings></CustomSettingNames>",
        )
        .expect("write stray file");
        let _guard = RemoveOnDrop(stray);

        let (entries, external) =
            load_catalog_entries("CustomSettingNames.stray-cwd-test.xml", TEST_EMBEDDED);
        assert_eq!(external, None);
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries.values().next().expect("entry").name,
            "Embedded Entry",
            "a stray cwd file must not replace the catalog"
        );
    }
}

impl InspectorApp {
    #[allow(dead_code)] // convenience wrapper kept for tests/examples
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        startup_imports: Vec<PathBuf>,
        show_only_csn: bool,
        skip_scan: bool,
        mock: bool,
    ) -> Self {
        Self::new_with_forwarding(
            cc,
            DriverClient::spawn(mock),
            startup_imports,
            show_only_csn,
            skip_scan,
            mock,
            None,
            None,
        )
    }

    /// Full constructor; `mock` tells that `driver` is the fake one, `skip_scan` suppresses the
    /// initial modified-profile scan, `forwarded` receives payloads from
    /// secondary instances and `startup_import_mode` preselects the import
    /// prompt for files handed over on the command line (`-mergeImport` /
    /// `-replaceImport`; `None` falls back to the persisted preference).
    #[allow(clippy::too_many_arguments)]
    pub fn new_with_forwarding(
        cc: &eframe::CreationContext<'_>,
        driver: DriverClient,
        startup_imports: Vec<PathBuf>,
        show_only_csn: bool,
        skip_scan: bool,
        mock: bool,
        forwarded: Option<std::sync::mpsc::Receiver<ForwardedPayload>>,
        startup_import_mode: Option<ImportMode>,
    ) -> Self {
        driver.connect_ui(cc.egui_ctx.clone());
        let settings = UserSettings::load();
        apply_upstream_theme(
            cc.egui_ctx.clone(),
            &settings.theme,
            Density::from_settings(&settings.display_density),
        );

        let (custom_entries, custom_file) = load_catalog_entries(
            "CustomSettingNames.xml",
            crate::EMBEDDED_CUSTOM_SETTING_NAMES,
        );
        let (reference_entries, reference_file) =
            load_catalog_entries("Reference.xml", crate::EMBEDDED_REFERENCE);

        let custom_source = XmlMetaSource::from_entries(Source::Custom, custom_entries);
        let reference_source = (!reference_entries.is_empty())
            .then(|| XmlMetaSource::from_entries(Source::Reference, reference_entries));

        let driver_meta = crate::meta::DriverMetaSource::new(Vec::new());
        let sources = MetaSources {
            custom: custom_source,
            driver: driver_meta,
            constants: crate::meta::ConstantMetaSource,
            reference: reference_source,
            scanned: None,
        };
        // -showOnlyCSN forces a common-only session exactly like upstream.
        let options = resolution_options_from(&settings, show_only_csn);
        let meta_service = DrsMetaService::new(sources, options);

        cc.storage
            .and_then(|storage| eframe::get_value::<SessionState>(storage, PERSIST_KEY));

        let favorite_count = settings.favorite_setting_ids.items.len();

        // The mock driver accepts every write.
        let elevated = mock || crate::elevation::is_elevated();
        let startup_note = if elevated {
            format!("Initializing NVAPI… ({favorite_count} favorites loaded)")
        } else {
            format!(
                "Running without administrator rights: compatibility settings (01) cannot be written; restart the application elevated. ({favorite_count} favorites loaded)"
            )
        };

        let import_mode = settings.import_mode;
        let profile_prefs = ProfilePrefs::load();
        let group_filter = restored_view(&profile_prefs);
        let pending_imports = if startup_imports.is_empty() {
            Vec::new()
        } else {
            vec![PendingImport::new(startup_imports, startup_import_mode)]
        };
        Self {
            driver,
            profile_meta_service: meta_service,
            settings,
            pending_describe_ids: HashSet::new(),
            scan_in_progress: false,
            profiles: Vec::new(),
            total_profile_count: 0,
            driver_version: None,
            driver_branch: String::new(),
            driver_failed: false,
            profile: None,
            outgoing: None,
            selected_profile: String::new(),
            global_selected: true,
            base_profile_name: String::new(),
            pending_profile_request: None,
            search: String::new(),
            group_filter,
            restored_view_checked: false,
            edits: ProfileEdits::default(),
            edit_text: HashMap::new(),
            selected_setting_id: None,
            modified_profiles: None,
            scan_progress: 0,
            show_only_csn,
            elevated,
            geometry_clamped: false,
            create_profile_open: false,
            new_profile_name: String::new(),
            add_application_open: false,
            import_problems: None,
            dialog_focus_requested: false,
            new_application: NewApplication::default(),
            new_find_file: String::new(),
            bit_editor: None,
            confirmations: VecDeque::new(),
            snackbar: None,
            about_open: false,
            update_check: None,
            update_status: None,
            update_auto_checked: false,
            status_note: startup_note,
            catalog_origins: [
                ("CustomSettingNames.xml", custom_file),
                ("Reference.xml", reference_file),
            ],
            error: None,
            pending_apply: false,
            dev_mode: false,
            import_mode,
            skip_initial_scan: skip_scan || mock,
            initial_scan_done: false,
            dirty_settings: false,
            forwarded,
            profile_picker_open: false,
            profile_search: String::new(),
            profile_pick_index: 0,
            profile_prefs,
            profile_picker_list: PickerList::default(),
            games: GameLibrary::new(),
            mock,
            profile_picker_list_query: None,
            deleting_profile: None,
            profile_picker_pointer: None,
            group_filter_open: false,
            value_menu: None,
            defaults_menu_open: false,
            export_menu_open: false,
            import_menu_open: false,
            modified_menu_open: false,
            pending_imports,
            last_viewport_rect: None,
            last_maximized: false,
            resize_active: false,
            resize_direction: None,
            auto_select_first_setting: false,
            debug_autofit_pending: std::env::var_os("NPI_DEBUG_AUTOFIT").is_some(),
            pending_geometry: None,
            visible_cache: Vec::new(),
            visible_cache_key: None,
            filter_menu_open: false,
            focus_search_requested: false,
            applications_expanded: false,
            scroll_to_selected: false,
            reload_profile_after_done: false,
            column_drag_active: false,
        }
    }

    fn save_settings(&mut self) {
        self.settings.save();
        self.dirty_settings = false;
        self.surface_save_error();
    }

    /// A failed settings write used to vanish silently (read-only install
    /// location, locked file), so preferences appeared to "keep resetting".
    /// Surface the persisted error once as a transient note.
    fn surface_save_error(&mut self) {
        if let Some(error) = crate::settings::take_last_save_error() {
            self.show_snackbar(format!("Settings could not be saved: {error}"), "Error");
        }
    }

    /// Rebuilds the resolver options from the persisted settings plus the live
    /// driver version. Call after either of those changes.
    pub(crate) fn refresh_resolution_options(&mut self) {
        let version = self
            .driver_version
            .map(driver_version_as_float)
            .unwrap_or(0.0);
        let options = resolution_options_with_driver(&self.settings, self.show_only_csn, version);
        self.profile_meta_service.set_options(options);
    }

    fn show_snackbar(&mut self, message: impl Into<String>, kind: &str) {
        // A wall-clock deadline instead of a per-frame countdown: `stable_dt`
        // only ticks while frames are actually rendered, so an idle window
        // never expired the note. The remaining time is computed per frame and
        // a repaint is scheduled for the expiry (see `poll_driver`).
        self.snackbar = Some((
            message.into(),
            kind.to_owned(),
            std::time::Instant::now() + std::time::Duration::from_secs_f64(4.0),
        ));
    }

    /// Whether the driver backend failed before any profile could load.
    pub(crate) fn driver_unavailable(&self) -> bool {
        self.driver_failed
    }

    /// Starts a GitHub update check on the About dialog's channel unless one
    /// is already running. The result is polled in `poll_update_check`.
    pub(crate) fn start_update_check(&mut self, ctx: &egui::Context) {
        if self.update_check.is_some() {
            return;
        }
        let channel = self.settings.update_channel_value();
        self.update_check = Some(crate::updates::check_async(channel, ctx));
    }

    /// Collects a finished update check, if any. Call each frame.
    pub(crate) fn poll_update_check(&mut self, ctx: &egui::Context) {
        if let Some(receiver) = &self.update_check
            && let Ok(status) = receiver.try_recv()
        {
            self.update_status = Some(status);
            self.update_check = None;
        }
        // Automatic startup check, like upstream's About flow when
        // `DisableUpdateCheck` is off. Runs once per session unless the user
        // already triggered a check (About dialog or the main.rs relay).
        if !self.update_auto_checked && self.update_check.is_none() && self.update_status.is_none()
        {
            self.update_auto_checked = true;
            if !self.mock && !self.settings.disable_update_check {
                self.start_update_check(ctx);
            }
        }
    }

    /// Takes what later starts of nvoxide hand over. Must also run while the window is
    /// minimized, when nothing is drawn.
    pub(crate) fn poll_later_starts(&mut self, ctx: &egui::Context) {
        // Imports handed over by secondary instances arrive here. They reach the
        // same confirmation prompt as the local command line and drag&drop, so a
        // forwarded payload can never rewrite driver profiles unattended — this
        // process normally holds an administrator token.
        let mut forwarded_batches: Vec<PendingImport> = Vec::new();
        if let Some(receiver) = &self.forwarded {
            while let Ok(payload) = receiver.try_recv() {
                // Someone started nvoxide again and expects to see it.
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                if payload.nip_files.is_empty() {
                    continue;
                }
                ctx.request_repaint();
                let suggested = if payload.merge {
                    Some(ImportMode::Merge)
                } else if payload.replace {
                    Some(ImportMode::Replace)
                } else {
                    None
                };
                forwarded_batches.push(PendingImport::new(payload.nip_files, suggested));
            }
        }
        for pending in forwarded_batches {
            self.confirmations.push_back(Confirmation::ImportPrompt {
                paths: pending.paths,
                suggested: pending.suggested,
            });
        }
    }

    fn poll_driver(&mut self, ctx: &egui::Context) {
        // HOOK (single-instance wake-up): register the UI context with the IPC
        // listener so a forwarded payload arriving while the window sits idle
        // can request a repaint (the event loop runs reactively and would
        // otherwise never see the message). `poll_driver` is the first
        // per-frame call and repeats are free thanks to the `OnceLock`.
        single_instance::set_ui_context(ctx.clone());

        // .nip files handed over on the command line / by secondary instances
        // are queued behind the import prompt.
        if !self.pending_imports.is_empty() {
            for pending in std::mem::take(&mut self.pending_imports) {
                self.confirmations.push_back(Confirmation::ImportPrompt {
                    paths: pending.paths,
                    suggested: pending.suggested,
                });
            }
        }

        while let Some(event) = self.driver.try_recv() {
            match event {
                DriverEvent::Ready {
                    driver_version,
                    branch,
                    profiles,
                    total_profiles,
                    setting_ids,
                    warning,
                } => {
                    self.driver_version = Some(driver_version);
                    self.driver_branch = branch;
                    self.driver_failed = false;
                    self.error = None;
                    self.total_profile_count = total_profiles;
                    self.profile_meta_service.sources_mut().driver =
                        crate::meta::DriverMetaSource::new(setting_ids);
                    // Hidden-setting rules are driver-version dependent, so the
                    // resolver only becomes correct once the version is known.
                    self.refresh_resolution_options();
                    self.apply_profiles(profiles);
                    if let Some(warning) = warning {
                        self.status_note = warning;
                    }
                    // Startup now lands on the selected profile immediately.
                    // The modified-profiles scan follows lazily from
                    // `on_profile_loaded`, once — never for `-disableScan`,
                    // `-showOnlyCSN` or the mock backend, and never while the
                    // user already started one by hand.
                    self.initial_scan_done = self.skip_initial_scan || self.show_only_csn;
                }
                DriverEvent::Profiles(profiles) => {
                    self.apply_profiles(profiles);
                    // Follows every change to profiles and their applications.
                    let lookup = self.games.lookup_all();
                    self.match_games(lookup);
                }
                DriverEvent::GamesMatched { request, profiles } => {
                    self.games.on_matched(request, profiles);
                    self.refresh_profile_picker();
                }
                DriverEvent::ProfileLoaded(profile) => self.on_profile_loaded(profile),
                DriverEvent::ApplicationsChanged(profile) => self.on_applications_changed(profile),
                DriverEvent::Done(message) => {
                    self.status_note = message;
                    self.error = None;
                    self.pending_apply = false;
                    self.driver.send(DriverCommand::RefreshProfiles);
                    // Restore-all and imports rewrite profiles wholesale, so the
                    // open profile has to be re-read to show the new values.
                    if std::mem::take(&mut self.reload_profile_after_done)
                        && !self.selected_profile.is_empty()
                    {
                        let name = self.selected_profile.clone();
                        self.pending_profile_request = Some(name.clone());
                        let resolve_ids = self.profile_meta_service.get_setting_ids();
                        self.driver
                            .send(DriverCommand::LoadProfile { name, resolve_ids });
                    }
                }
                DriverEvent::Incomplete(message) => self.import_problems = Some(message),
                DriverEvent::Error(message) => {
                    self.status_note = "Operation failed".into();
                    self.show_snackbar(message.clone(), "Error");
                    self.error = Some(message);
                    // A failed scan must not wedge the UI in "scanning…": the
                    // dismiss path is the same one success uses, minus results.
                    self.scan_in_progress = false;
                    self.initial_scan_done = true;
                    self.pending_apply = false;
                    // No driver version and no profiles means init itself
                    // failed — drive the empty-state retry guidance.
                    if self.driver_version.is_none() && self.profile.is_none() {
                        self.driver_failed = true;
                    }
                    // A failed load never answers; drop the request so the next
                    // ProfileLoaded is not attributed to it.
                    self.pending_profile_request = None;
                    self.outgoing = None;
                    self.reload_profile_after_done = false;
                    self.deleting_profile = None;
                }
                DriverEvent::ScanProgress(percent) => {
                    self.scan_progress = percent;
                    ctx.request_repaint_after(std::time::Duration::from_millis(60));
                }
                DriverEvent::ScanFinished(output) => self.on_scan_finished(*output),
                // HOOK (export progress): the serial all-customized export
                // reports like the scan above — status text plus a throttled
                // repaint so the footer keeps moving while it runs.
                DriverEvent::ExportProgress { current, total } => {
                    self.status_note = format!("Exporting customized profiles… {current}/{total}");
                    ctx.request_repaint_after(std::time::Duration::from_millis(60));
                }
                DriverEvent::DescribedMeta(entries) => {
                    for (id, entry) in entries {
                        self.pending_describe_ids.remove(&id);
                        self.profile_meta_service
                            .sources_mut()
                            .driver
                            .install_entry(id, entry);
                    }
                    self.profile_meta_service.invalidate();
                }
            }
        }

        let lookup = self.games.poll();
        self.match_games(lookup);

        if let Some((_, _, deadline)) = &self.snackbar {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            // Wake up for the expiry even when no input arrives, so the note
            // clears without user activity.
            ctx.request_repaint_after(remaining);
            if remaining.is_zero() {
                self.snackbar = None;
            }
        }
    }

    /// Searches for installed games when the picker first needs them, not at
    /// startup: it can wake up sleeping hard disks.
    pub(crate) fn ensure_games_search(&mut self, ctx: &egui::Context) {
        if self.games.is_outdated() && self.driver_version.is_some() {
            self.games
                .start_search(crate::games::detect_async(ctx.clone(), self.mock));
        }
    }

    fn match_games(&self, lookup: Option<(GameRequest, Vec<Vec<PathBuf>>)>) {
        if let Some((request, executables)) = lookup {
            self.driver.send(DriverCommand::MatchGames {
                request,
                executables,
            });
        }
    }

    /// Shows newly matched games and modified profiles in the picker without moving
    /// the keyboard selection to another profile.
    fn refresh_profile_picker(&mut self) {
        let Some(query) = &self.profile_picker_list_query else {
            return;
        };
        if self.profile_prefs.filter() == ProfileFilter::Favorites {
            return;
        }
        let list = PickerList::build(
            &self.profiles,
            &self.profile_prefs,
            &self.games,
            self.modified_profiles.as_deref().unwrap_or_default(),
            query,
        );
        let current = self
            .profile_picker_list
            .entries
            .get(self.profile_pick_index);
        self.profile_pick_index = current
            .and_then(|current| list.entries.iter().position(|entry| entry == current))
            .unwrap_or(0);
        self.profile_picker_list = list;
    }

    /// Rescan requested by the user: profiles now, games with the next opening of
    /// the picker.
    pub(crate) fn rescan(&mut self) {
        self.games.mark_outdated();
        self.start_scan(true);
    }

    fn start_scan(&mut self, just_modified: bool) {
        if self.scan_in_progress {
            return;
        }
        self.scan_in_progress = true;
        self.scan_progress = 0;
        self.status_note = "Scanning profiles...".into();
        self.driver.send(DriverCommand::Scan { just_modified });
    }

    fn on_scan_finished(&mut self, output: ScanOutput) {
        self.scan_in_progress = false;
        self.initial_scan_done = true;
        self.modified_profiles = Some(output.modified_profiles);
        // A scan for modified profiles collects no values; those of the full scan stay valid.
        if !output.cached.is_empty() {
            let scanned_source = ScannedMetaSource::new(&output.cached);
            self.profile_meta_service.sources_mut().scanned = Some(scanned_source);
            self.profile_meta_service.invalidate();
        }
        self.status_note = "Scan finished".into();
        self.driver.send(DriverCommand::RefreshProfiles);
    }

    fn apply_profiles(&mut self, profiles: Vec<ProfileSummary>) {
        let restore = self.selected_profile.clone();
        self.profiles = profiles;
        // The picker memoizes its entries per search query; a changed profile
        // list must invalidate that or created/deleted profiles never show up.
        self.profile_picker_list_query = None;
        if let Some(deleted) = take_confirmed_deletion(&mut self.deleting_profile, &self.profiles) {
            if let Some(names) = &mut self.modified_profiles {
                names.retain(|name| *name != deleted);
            }
            if self.profile_prefs.remove_favorite(&deleted) {
                self.surface_save_error();
            }
        }
        // Upstream inserts GLOBAL DRIVER PROFILE at index 0 of the combo and
        // selects it whenever there is nothing to restore, so a fresh start
        // always lands on the global/base driver profile.
        let keep = !restore.is_empty()
            && (self.is_global_name(&restore)
                || self.profiles.iter().any(|profile| profile.name == restore));
        if keep {
            self.selected_profile = restore;
            self.global_selected = self.is_global_name(&self.selected_profile);
            if self.profile.is_none() && self.pending_profile_request.is_none() {
                let name = self.selected_profile.clone();
                self.pending_profile_request = Some(name.clone());
                let resolve_ids = self.profile_meta_service.get_setting_ids();
                self.driver
                    .send(DriverCommand::LoadProfile { name, resolve_ids });
            }
            return;
        }
        self.open_profile(GLOBAL_PROFILE_NAME.to_owned());
    }

    fn is_global_name(&self, name: &str) -> bool {
        name.is_empty()
            || name.eq_ignore_ascii_case(GLOBAL_PROFILE_NAME)
            || name.eq_ignore_ascii_case("Global Driver Profile")
            || name == self.base_profile_name
    }

    /// Queues the staged edits for the current profile (toolbar button, Ctrl+S).
    pub(crate) fn apply_edits(&mut self) {
        if self.edits.is_empty() || self.pending_apply || self.profile.is_none() {
            return;
        }
        self.pending_apply = true;
        self.status_note = "Applying changes…".into();
        self.driver.send(DriverCommand::ApplyEdits {
            profile: self.selected_profile.clone(),
            edits: self.edits.clone(),
        });
    }

    /// Drops the staged edits (toolbar button).
    pub(crate) fn discard_edits(&mut self) {
        self.edits.clear();
        self.edit_text.clear();
        self.pending_apply = false;
        self.status_note = "Pending changes discarded".into();
    }

    /// Upstream `Window.InputBindings`: Ctrl+F, Ctrl+S, Ctrl+R, Ctrl+Alt+D, Escape.
    /// Ctrl+D is an addition: it marks the open profile as a favorite.
    pub(crate) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let any_popup_open = self.profile_picker_open
            || self.group_filter_open
            || self.filter_menu_open
            || self.defaults_menu_open
            || self.export_menu_open
            || self.import_menu_open
            || self.modified_menu_open
            || self.value_menu.is_some();
        let modal_open = self.create_profile_open
            || self.add_application_open
            || self.import_problems.is_some()
            || self.about_open
            || self.bit_editor.is_some()
            || !self.confirmations.is_empty();
        if modal_open {
            return;
        }
        let editing = ctx.memory(|memory| memory.focused().is_some());
        let (ctrl_f, ctrl_s, ctrl_r, ctrl_d, alt_d, escape) = ctx.input(|input| {
            (
                input.modifiers.command && input.key_pressed(egui::Key::F),
                input.modifiers.command && input.key_pressed(egui::Key::S),
                input.modifiers.command && input.key_pressed(egui::Key::R),
                favorite_shortcut(input),
                input.modifiers.command && input.modifiers.alt && input.key_pressed(egui::Key::D),
                input.key_pressed(egui::Key::Escape),
            )
        });
        if ctrl_f {
            self.focus_search_requested = true;
        }
        if ctrl_s {
            self.apply_edits();
        }
        if ctrl_r && !self.scan_in_progress {
            self.rescan();
        }
        // The open picker handles the shortcut itself, for its highlighted row.
        if ctrl_d && !self.profile_picker_open && !self.global_selected {
            let name = self.selected_profile.clone();
            self.toggle_favorite_profile(&name);
        }
        if alt_d {
            self.dev_mode = !self.dev_mode;
        }

        // Arrow keys walk the settings list, like upstream's ListBox. Skipped
        // while a text field has focus or a popup owns the keyboard.
        if !editing && !any_popup_open {
            let (down, up, home, end) = ctx.input(|input| {
                (
                    input.key_pressed(egui::Key::ArrowDown),
                    input.key_pressed(egui::Key::ArrowUp),
                    input.key_pressed(egui::Key::Home),
                    input.key_pressed(egui::Key::End),
                )
            });
            if down || up || home || end {
                // The list only renders expanded groups, so navigation must
                // skip ids hidden inside collapsed ones — otherwise the
                // selection lands on a row that is never painted and
                // scroll-to-selected finds nothing.
                let ids: Vec<u32> = self
                    .layout_visible_ids()
                    .into_iter()
                    .filter(|id| !self.row_group_hidden(*id))
                    .collect();
                if !ids.is_empty() {
                    let current = self
                        .selected_setting_id
                        .and_then(|id| ids.iter().position(|candidate| *candidate == id));
                    let next = match (current, down, up, home, end) {
                        (_, _, _, true, _) => 0,
                        (_, _, _, _, true) => ids.len() - 1,
                        (Some(index), true, _, _, _) => (index + 1).min(ids.len() - 1),
                        (Some(index), _, true, _, _) => index.saturating_sub(1),
                        (None, true, _, _, _) => 0,
                        (None, _, true, _, _) => ids.len() - 1,
                        _ => return,
                    };
                    self.selected_setting_id = Some(ids[next]);
                    self.scroll_to_selected = true;
                }
            }
        }
        // Escape clears the search, but only when it is not busy closing a popup
        // or leaving a text field.
        if escape && !any_popup_open && !editing && !self.search.is_empty() {
            self.search.clear();
        }
    }

    pub(crate) fn toggle_favorite_profile(&mut self, name: &str) {
        self.profile_prefs.toggle_favorite(name);
        self.surface_save_error();
    }

    /// Switches to the global/base driver profile (upstream `NavigateToGlobalProfile`).
    pub(crate) fn select_global_profile(&mut self) {
        if self.global_selected && self.profile.is_some() {
            return;
        }
        self.select_profile(GLOBAL_PROFILE_NAME.to_owned());
    }

    fn on_profile_loaded(&mut self, profile: ProfileData) {
        // Switching on before a load has finished leaves its answer behind.
        // The profile asked for last is still on its way.
        if self.pending_profile_request.as_deref().is_some_and(|name| {
            !answers_request(
                name,
                self.is_global_name(name),
                &self.base_profile_name,
                &profile.summary.name,
            )
        }) {
            return;
        }
        let requested = self.pending_profile_request.take();
        let requested_global = requested
            .as_deref()
            .is_some_and(|name| self.is_global_name(name));
        if requested_global && self.base_profile_name.is_empty() {
            // DRS_GetCurrentGlobalProfile resolved to this name; remember it so the
            // same profile picked by name is still recognized as global.
            self.base_profile_name = profile.summary.name.clone();
        }
        self.selected_profile = match requested {
            Some(name) if requested_global => name,
            _ => profile.summary.name.clone(),
        };
        self.global_selected = self.is_global_name(&self.selected_profile);
        self.edits.clear();
        self.edit_text.clear();
        // A Bit Value Editor or open value combo must never survive a profile
        // (re)load: the non-modal dialog would commit its state into the newly
        // loaded profile.
        self.bit_editor = None;
        self.value_menu = None;
        self.status_note = format!(
            "{} — {} applications, {} driver settings",
            profile.summary.name,
            profile.applications.len(),
            profile.settings.len()
        );
        self.update_modified_profile(&profile);
        self.profile = Some(profile);
        self.outgoing = None;
        // The key only knows the number of settings, not which ones they are.
        self.visible_cache_key = None;
        self.check_restored_view();
        self.pending_apply = false;
        self.error = None;

        // The startup scan runs lazily from here, once: the profile is already
        // visible and interactive while it runs in the background, so startup
        // never stalls on it. Manual scans (Refresh / Ctrl+R) set
        // `scan_in_progress` themselves and are unaffected.
        if !self.initial_scan_done && !self.scan_in_progress {
            self.initial_scan_done = true;
            if !self.skip_initial_scan && !self.show_only_csn {
                self.start_scan(false);
            }
        }

        // Debug/automation hook: preselect the first visible setting row.
        if self.auto_select_first_setting && self.selected_setting_id.is_none() {
            self.selected_setting_id = self.visible_setting_ids().first().copied();
        }

        // Kick off lazy driver-meta descriptions for everything any view can
        // show, so switching views needs no further driver access.
        let mut wanted = self.profile_meta_service.get_setting_ids();
        wanted.extend(
            self.profile
                .iter()
                .flat_map(|profile| profile.settings.keys().copied()),
        );
        let pending = self
            .profile_meta_service
            .sources()
            .driver
            .pending_ids(&wanted);
        if !pending.is_empty() {
            self.pending_describe_ids.extend(pending.iter().copied());
            self.driver.send(DriverCommand::Describe(pending));
        }
    }

    /// Keep a completed scan current after saving a setting or editing applications.
    fn update_modified_profile(&mut self, profile: &ProfileData) {
        let Some(names) = &mut self.modified_profiles else {
            return;
        };
        let name = &profile.summary.name;
        if profile.customized() == names.contains(name) {
            return;
        }
        if profile.customized() {
            names.push(name.clone());
            names.sort_by_cached_key(|name| (name.to_lowercase(), name.clone()));
        } else {
            names.retain(|other| other != name);
        }
        self.refresh_profile_picker();
    }

    /// Shows the new applications of the open profile. Staged changes of its settings stay.
    fn on_applications_changed(&mut self, changed: ProfileData) {
        self.update_modified_profile(&changed);
        // The game can change its owner even if the user has since switched profiles.
        self.match_games(self.games.lookup_all());
        let open = self
            .profile
            .as_mut()
            .filter(|profile| profile.summary.name == changed.summary.name);
        // Otherwise another profile was opened in the meantime.
        if let Some(profile) = open {
            self.status_note = format!("{} applications", changed.applications.len());
            profile.summary = changed.summary;
            profile.applications = changed.applications;
            self.error = None;
        }
    }

    /// Puts the open profile out of reach of all actions, but keeps it on
    /// screen until its successor has loaded.
    fn retire_profile(&mut self) {
        if let Some(profile) = self.profile.take() {
            self.outgoing = Some(OutgoingProfile {
                profile: Some(profile),
                name: self.selected_profile.clone(),
                global: self.global_selected,
                since: std::time::Instant::now(),
            });
        } else if let Some(outgoing) = &mut self.outgoing {
            outgoing.since = std::time::Instant::now();
        }
    }

    /// Drops an outgoing profile whose successor takes too long.
    pub(crate) fn expire_outgoing(&mut self, ctx: &egui::Context) {
        if let Some(outgoing) = &self.outgoing {
            match OUTGOING_LIMIT.checked_sub(outgoing.since.elapsed()) {
                Some(rest) if !rest.is_zero() => ctx.request_repaint_after(rest),
                _ => self.outgoing = None,
            }
        }
    }

    /// Exchanges the open profile with the outgoing one, if there is one. The
    /// list is drawn between two calls, everything else sees no open profile.
    pub(crate) fn swap_outgoing(&mut self) -> bool {
        let Some(outgoing) = &mut self.outgoing else {
            return false;
        };
        std::mem::swap(&mut self.profile, &mut outgoing.profile);
        std::mem::swap(&mut self.selected_profile, &mut outgoing.name);
        std::mem::swap(&mut self.global_selected, &mut outgoing.global);
        true
    }

    /// The profile on screen: the open one or the outgoing one.
    pub(crate) fn shown_profile(&self) -> Option<&ProfileData> {
        self.profile
            .as_ref()
            .or_else(|| self.outgoing.as_ref()?.profile.as_ref())
    }

    /// Whether opening another profile would lose changes. Those that are being applied are safe.
    fn has_unsaved_edits(&self) -> bool {
        self.profile.is_some() && !self.edits.is_empty() && !self.pending_apply
    }

    /// Opens a profile that the user has picked, but asks first if that loses changes.
    fn select_profile(&mut self, name: String) {
        if self.selected_profile == name && self.profile.is_some() {
            return;
        }
        if self.has_unsaved_edits() {
            self.confirmations
                .push_back(Confirmation::DiscardEdits(NextProfile::Existing(name)));
        } else {
            self.open_profile(name);
        }
    }

    fn open_profile(&mut self, name: String) {
        self.retire_profile();
        self.selected_profile = name.clone();
        self.global_selected = self.is_global_name(&name);
        self.edits.clear();
        self.edit_text.clear();
        // Close dialogs that belong to the old profile immediately; the load
        // that follows also re-clears them in `on_profile_loaded`.
        self.bit_editor = None;
        self.value_menu = None;
        self.status_note = format!("Loading {name}…");
        self.pending_profile_request = Some(name.clone());
        let resolve_ids = self.profile_meta_service.get_setting_ids();
        self.driver
            .send(DriverCommand::LoadProfile { name, resolve_ids });
    }

    fn common_setting_ids(&self) -> BTreeSet<u32> {
        common_view_ids(
            self.profile_meta_service
                .sources()
                .custom
                .entries
                .keys()
                .copied(),
            &self.settings,
            &self.edits,
            self.profile.as_ref(),
        )
    }

    /// Entries of the view menu.
    pub(crate) fn view_options(&mut self) -> Vec<String> {
        let mut options = vec![VIEW_COMMON.to_owned()];
        // `-showOnlyCSN` leaves nothing else to show.
        if !self.show_only_csn {
            options.push(VIEW_ALL.to_owned());
        }
        if !self.settings.favorite_setting_ids.items.is_empty() {
            options.push(VIEW_FAVORITES.to_owned());
        }
        options.extend(sorted_group_names(self));
        options
    }

    /// Selects a view and remembers it for the next start.
    pub(crate) fn choose_view(&mut self, view: String) {
        self.profile_prefs.set_setting_view(&view);
        self.group_filter = view;
        self.surface_save_error();
    }

    /// Replaces the view of the last session if it does not exist now. It stays saved, because
    /// it can be back at the next start, for example without `-showOnlyCSN`. The groups are
    /// only complete once a profile is loaded.
    fn check_restored_view(&mut self) {
        if !std::mem::replace(&mut self.restored_view_checked, true)
            && !self.view_options().contains(&self.group_filter)
        {
            self.group_filter = VIEW_COMMON.to_owned();
        }
    }

    /// Ids of the selected view before the text search and the other filters.
    /// The setting groups narrow down the common view.
    fn view_setting_ids(&self) -> BTreeSet<u32> {
        if self.group_filter != VIEW_ALL {
            return self.common_setting_ids();
        }
        let mut ids: BTreeSet<u32> = self
            .profile_meta_service
            .get_setting_ids()
            .into_iter()
            .collect();
        if let Some(profile) = &self.profile {
            ids.extend(profile.settings.keys().copied());
        }
        ids
    }

    fn visible_setting_ids(&mut self) -> Vec<u32> {
        let ids = self.view_setting_ids();

        let query = self.search.trim().to_lowercase();
        let mut visible = Vec::with_capacity(ids.len());
        for id in ids {
            if !query.is_empty() && !self.matches_search(id, &query) {
                continue;
            }
            if self.settings.modified_only && !self.setting_is_modified(id) {
                continue;
            }
            let meta = self.profile_meta_service.snapshot(id);
            if meta.is_setting_hidden && !self.dev_mode {
                continue;
            }
            visible.push(id);
        }
        // `sort_by_cached_key` computes the (allocating) sort key once per id;
        // `sort_by_key` called it once per comparison — hundreds of thousands
        // of String allocations per rebuild for ~10k rows.
        visible.sort_by_cached_key(|id| self.row_sort_key(*id));
        visible
    }

    fn matches_search(&mut self, id: u32, query: &str) -> bool {
        // Users naturally type `0x…` prefixes or decimal ids; normalize both so
        // "0x00D55F7D" and "13906173" find the same setting as "00d55f7d".
        let query = query
            .strip_prefix("0x")
            .or_else(|| query.strip_prefix("0X"))
            .unwrap_or(query);
        let meta = self.profile_meta_service.snapshot(id);
        let setting = self
            .profile
            .as_ref()
            .and_then(|profile| profile.settings.get(&id));
        let group = meta.group_name.as_deref().unwrap_or("").to_lowercase();
        if meta
            .name
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .contains(query)
            || meta
                .alternate_names
                .as_deref()
                .unwrap_or("")
                .to_lowercase()
                .contains(query)
            || group.contains(query)
            || format!("{id:08x}").contains(query)
            || id.to_string().contains(query)
        {
            return true;
        }
        if let Some(setting) = setting {
            return setting.driver_name.to_lowercase().contains(query)
                || setting
                    .effective_value()
                    .compact()
                    .to_lowercase()
                    .contains(query);
        }
        false
    }

    fn setting_is_modified(&self, id: u32) -> bool {
        if self.edits.settings.contains_key(&id) {
            return true;
        }
        self.profile
            .as_ref()
            .and_then(|profile| profile.settings.get(&id))
            .map(|setting| setting.customized())
            .unwrap_or(false)
    }

    fn row_sort_key(&self, id: u32) -> (usize, String, String, u32) {
        let meta = self.profile_meta_service.snapshot(id);
        // Favorites are one section of the list, which does not show their own groups.
        let (favorite_rank, group) = if self.settings.favorite_setting_ids.items.contains(&id) {
            (0, "")
        } else {
            (1, meta.group_name.as_deref().unwrap_or("zz - unknown"))
        };
        (
            favorite_rank,
            group.to_lowercase(),
            meta.name.clone().unwrap_or_default().to_lowercase(),
            id,
        )
    }

    /// Whether the row's list group is currently collapsed. Uses the same
    /// favorites-aware group label as the list builder
    /// (`favorite_group_label_ref`), so keyboard navigation and rendering can
    /// never disagree about which rows are hidden.
    fn row_group_hidden(&self, id: u32) -> bool {
        let meta = self.profile_meta_service.snapshot(id);
        let group = favorite_group_label_ref(self, id, meta.as_ref());
        self.settings
            .hidden_setting_groups
            .items
            .iter()
            .any(|name| name == group)
    }

    fn resolved_value_for_widget(&self, id: u32) -> Option<SettingValue> {
        if let Some(edit) = self.edits.settings.get(&id) {
            return match edit {
                SettingEdit::Set { value, .. } => Some(value.clone()),
                SettingEdit::Reset => {
                    let profile = self.profile.as_ref()?;
                    profile.value_after_reset(id).cloned()
                }
            };
        }
        self.profile
            .as_ref()
            .and_then(|profile| profile.settings.get(&id))
            .map(|state| state.effective_value().clone())
    }

    /// Whether edits for this setting can actually reach the driver. When the
    /// process runs unelevated the driver rejects every write for legacy/
    /// compatibility setting ids with NVAPI_SETTING_NOT_FOUND (-137), so those
    /// rows are dimmed and staging is refused. Elevated (the normal, upstream-
    /// matching mode) everything the driver exposes stays editable; dev mode
    /// intentionally bypasses the guard either way.
    pub(crate) fn setting_is_supported(&self, id: u32) -> bool {
        self.dev_mode
            || self.elevated
            || !self.profile_meta_service.has_driver_exposure_info()
            || self.profile_meta_service.driver_exposes(id)
    }

    fn unsupported_reason(&self) -> &'static str {
        if self.elevated {
            "it is not exposed by this driver (likely removed in this driver version)"
        } else {
            "the application is not running as administrator; restart it elevated (the driver refuses compatibility-setting writes from non-elevated processes)"
        }
    }

    fn stage_value(&mut self, id: u32, value: SettingValue) {
        if !self.setting_is_supported(id) {
            self.show_snackbar(
                format!(
                    "Setting 0x{id:08X} cannot be written: {}.",
                    self.unsupported_reason()
                ),
                "Error",
            );
            return;
        }
        let ty = value.setting_type();
        self.edits.settings.insert(
            id,
            SettingEdit::Set {
                setting_type: ty,
                value: value.clone(),
            },
        );
        self.edit_text.insert(id, value.compact());
    }

    fn reset_value(&mut self, id: u32) {
        if !self.setting_is_supported(id) {
            if self.edits.settings.contains_key(&id) {
                // Unstaging a staged edit is always possible.
                self.edits.settings.remove(&id);
                self.edit_text.remove(&id);
            } else if self.setting_is_modified(id) {
                self.show_snackbar(
                    format!(
                        "Setting 0x{id:08X} cannot be reset: {}.",
                        self.unsupported_reason()
                    ),
                    "Error",
                );
            }
            return;
        }
        if setting_is_driver_customized(self.profile.as_ref(), id) {
            // Genuinely customized in this profile: the undo affordance stages
            // a driver-side delete, applied with the next Apply.
            self.edits.settings.insert(id, SettingEdit::Reset);
        } else {
            // The setting is only staged (e.g. a new value on top of a
            // predefined or inherited one): undoing means dropping the staged
            // edit — staging a Reset here would delete a driver value the
            // user never changed on Apply.
            self.edits.settings.remove(&id);
        }
        self.edit_text.remove(&id);
    }

    // ---------------------------------------------------------------
    // Window chrome helpers (undecorated frame)
    // ---------------------------------------------------------------

    /// Implements invisible resize zones around the undecorated window frame.
    ///
    /// Corners get a much larger zone than the edges so the bottom-right grip is
    /// comfortable to grab, and a resize only ever starts on a fresh press that
    /// is not already driving another widget — otherwise dragging a scrollbar
    /// near the window edge would resize the window instead of scrolling.
    pub(crate) fn handle_window_edge_resize(&mut self, ctx: &egui::Context) {
        egui_winit::clear_pointer_stable_rect(ctx);
        self.resize_direction = None;
        let (pointer_down, pressed) =
            ctx.input(|i| (i.pointer.primary_down(), i.pointer.primary_pressed()));
        if !pointer_down {
            self.resize_active = false;
        }
        if is_maximized(ctx) {
            return;
        }
        let Some((screen, pos)) = ctx.input(|i| i.raw.screen_rect.zip(i.pointer.latest_pos()))
        else {
            return;
        };
        let (direction, zone) = window_resize_zone(screen, pos);
        // A pointer that stays over the same widget causes no repaint, but the
        // cursor also changes inside widgets such as the title bar.
        egui_winit::set_pointer_stable_rect(ctx, zone);
        let Some(direction) = direction else {
            return;
        };

        // Only a press inside the strip counts, so a drag that began on a scroll
        // bar or column divider never turns into a resize when it gets here.
        // Whatever widget lies below does not matter: the strip has priority.
        if pressed {
            self.resize_active = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
        }
        if self.resize_active || !pointer_down {
            self.resize_direction = Some(direction);
        }
    }

    /// Shows the resize cursor. Runs after the widgets, which set their own.
    pub(crate) fn show_resize_cursor(&self, ctx: &egui::Context) {
        use egui::viewport::ResizeDirection;
        let Some(direction) = self.resize_direction else {
            return;
        };
        ctx.set_cursor_icon(match direction {
            ResizeDirection::North | ResizeDirection::South => egui::CursorIcon::ResizeVertical,
            ResizeDirection::East | ResizeDirection::West => egui::CursorIcon::ResizeHorizontal,
            ResizeDirection::NorthWest | ResizeDirection::SouthEast => egui::CursorIcon::ResizeNwSe,
            ResizeDirection::NorthEast | ResizeDirection::SouthWest => egui::CursorIcon::ResizeNeSw,
        });
    }

    /// Remembers the current viewport geometry so it can be persisted on exit.
    pub(crate) fn capture_viewport_state(&mut self, ctx: &egui::Context) {
        if let Some((position, size, maximized)) = self.pending_geometry.take() {
            if maximized {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(position.to_pos2()));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            }
        }
        let maximized = ctx.input(|i| i.viewport().maximized).unwrap_or(false);
        if let Some(rect) = ctx.input(|i| i.viewport().inner_rect) {
            // One-shot clamp of the restored window into the monitor work area.
            // The legacy WPF settings.xml stores physical pixels which are
            // restored as points, so on scaled displays the window used to come
            // back larger than the desktop (its bottom permanently off-screen,
            // leaving the surface/canvas disagreeing at the bottom edge).
            if !self.geometry_clamped
                && !maximized
                && rect.width() > 300.0
                && rect.height() > 200.0
                && let Some(work) = monitor_work_area_containing(
                    ((rect.left() + rect.right()) * 0.5 * ctx.pixels_per_point()) as i32,
                    ((rect.top() + rect.bottom()) * 0.5 * ctx.pixels_per_point()) as i32,
                )
            {
                let ppp = ctx.pixels_per_point();
                let (area_left, area_top, area_right, area_bottom) = work;
                let left = (rect.left() * ppp).floor() as i32;
                let top = (rect.top() * ppp).floor() as i32;
                let width = (rect.right() * ppp).ceil() as i32 - left;
                let height = (rect.bottom() * ppp).ceil() as i32 - top;
                if left < area_left
                    || top < area_top
                    || left + width > area_right
                    || top + height > area_bottom
                {
                    let width = width.min(area_right - area_left).max(600);
                    let height = height.min(area_bottom - area_top).max(400);
                    let x = left.clamp(area_left, (area_right - width).max(area_left));
                    let y = top.clamp(area_top, (area_bottom - height).max(area_top));
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::Pos2::new(
                        x as f32 / ppp,
                        y as f32 / ppp,
                    )));
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::Vec2::new(
                        width as f32 / ppp,
                        height as f32 / ppp,
                    )));
                }
                self.geometry_clamped = true;
            }
            self.last_viewport_rect = Some(rect);
        }
        self.last_maximized = maximized;
    }

    /// Stores the window geometry in settings.xml like the original application.
    pub(crate) fn persist_window_geometry(&mut self) {
        let Some(rect) = self.last_viewport_rect else {
            return;
        };
        if rect.width() < 200.0 || rect.height() < 200.0 {
            return;
        }
        let state = if self.last_maximized {
            "Maximized"
        } else {
            "Normal"
        };
        let left = rect.left().round() as i32;
        let top = rect.top().round() as i32;
        let width = rect.width().round() as i32;
        let height = rect.height().round() as i32;
        let changed = self.settings.window_left != left
            || self.settings.window_top != top
            || self.settings.window_width != width
            || self.settings.window_height != height
            || self.settings.window_state != state;
        if changed {
            self.settings.window_left = left;
            self.settings.window_top = top;
            self.settings.window_width = width;
            self.settings.window_height = height;
            self.settings.window_state = state.to_owned();
            self.settings.save();
            self.surface_save_error();
        }
    }

    // ---------------------------------------------------------------
    // Row metadata helpers used by the presentation layer
    // ---------------------------------------------------------------

    pub(crate) fn bit_editor_for_id(&self, id: u32) -> Option<BitEditor> {
        let meta = self.profile_meta_service.snapshot(id);
        let state = self
            .profile
            .as_ref()
            .and_then(|profile| profile.settings.get(&id));
        let ty = state
            .map(|state| state.setting_type)
            .unwrap_or(meta.setting_type);
        if !bit_editor_applies(&meta, ty) {
            return None;
        }
        // Unset settings fall back to their driver default (or 0) so the bit
        // editor always starts from the value the row displays.
        let value = self
            .resolved_value_for_widget(id)
            .or_else(|| meta.default_value.as_ref().map(setting_value_from_kind))
            .as_ref()
            .and_then(SettingValue::as_u64)
            .unwrap_or(0);
        let hex_text = if ty == SettingType::Qword {
            crate::drs_util::qword_string(value)
        } else {
            crate::drs_util::dword_string(value as u32)
        };
        Some(BitEditor {
            id,
            name: meta.name.clone().unwrap_or_else(|| format!("0x{id:08X}")),
            setting_type: ty,
            value,
            open: true,
            hex_text,
            filter: String::new(),
        })
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .filter(|path| {
                    path.extension()
                        .map(|ext| ext.eq_ignore_ascii_case("nip"))
                        .unwrap_or(false)
                })
                .collect::<Vec<_>>()
        });
        if !dropped.is_empty() {
            self.confirmations.push_back(Confirmation::ImportPrompt {
                paths: dropped,
                suggested: None,
            });
        }
    }

    // ---------------------------------------------------------------
    // Behavioral helpers used by the presentation layer
    // ---------------------------------------------------------------

    pub fn set_import_preference(&mut self, mode: ImportMode) {
        if self.import_mode != mode {
            self.import_mode = mode;
            self.settings.import_mode = mode;
            self.dirty_settings = true;
        }
    }

    pub fn import_hint(&self) -> ImportMode {
        self.import_mode
    }

    pub fn set_export_include_predefined(&mut self, include: bool) {
        if self.settings.export_include_predefined != include {
            self.settings.export_include_predefined = include;
            self.dirty_settings = true;
        }
    }

    pub fn export_customized(&mut self, path: PathBuf) {
        self.driver.send(DriverCommand::ExportCustomized { path });
    }

    /// Exports the open profile. Honors the persisted "include predefined"
    /// option so NVIDIA defaults can be exported from the GUI as well.
    pub fn export_current_profile(&mut self, path: PathBuf) {
        self.driver.send(DriverCommand::ExportNip {
            profiles: vec![self.selected_profile.clone()],
            path,
            include_predefined: self.settings.export_include_predefined,
        });
    }

    /// Creates and opens a profile. The open one stays if the name is taken.
    pub fn create_profile(&mut self, name: String) {
        if self.profiles.iter().any(|profile| profile.name == name) {
            let error = crate::nvapi::NvApiError::ProfileExists(name);
            self.show_snackbar(error.to_string(), "Error");
        } else if self.has_unsaved_edits() {
            self.confirmations
                .push_back(Confirmation::DiscardEdits(NextProfile::New(name)));
        } else {
            self.create_and_open_profile(name);
        }
    }

    fn create_and_open_profile(&mut self, name: String) {
        self.driver.send(DriverCommand::CreateProfile(name.clone()));
        self.retire_profile();
        self.selected_profile = name;
    }

    pub fn add_application_dialog_confirm(&mut self, raw_input: String, find_file: String) {
        // Upstream accepts inline "game.exe FindFile=\\path\\hint" inputs too.
        let (executable, inline_find) = split_inline_find_file(&raw_input);
        let find_file = inline_find.or_else(|| (!find_file.is_empty()).then_some(find_file));
        self.driver.send(DriverCommand::AddApplication {
            profile: self.selected_profile.clone(),
            executable,
            find_file,
        });
    }

    /// Whether a setting row renders as modified (bold) right now.
    pub(crate) fn row_is_modified(&self, id: u32) -> bool {
        if staged_reset(&self.edits, id) || self.edits.settings.contains_key(&id) {
            return true;
        }
        self.profile
            .as_ref()
            .and_then(|profile| profile.settings.get(&id))
            .map(|state| state.customized())
            .unwrap_or(false)
    }

    /// Resolves everything the value column of one row needs. Shared by the row
    /// renderer and the column auto-fit so the two can never disagree about what
    /// a row displays.
    pub(crate) fn row_value(
        &self,
        id: u32,
        ty: SettingType,
        meta: &std::rc::Rc<crate::meta::SettingMeta>,
    ) -> RowValue {
        let candidates = merged_dropdown_values(std::rc::Rc::clone(meta), ty, &self.settings);
        let value = self
            .resolved_value_for_widget(id)
            .or_else(|| meta.default_value.as_ref().map(setting_value_from_kind))
            .or_else(|| zero_default(ty));
        let key = value.as_ref().map(dropdown_key_of);
        RowValue {
            candidates,
            value,
            key,
        }
    }

    /// Setting ids shown in the list: all visible ids narrowed by the active
    /// group filter ("Common Settings", a group name, or "All Settings").
    pub(crate) fn layout_visible_ids(&mut self) -> Vec<u32> {
        // Compare the cache-relevant inputs individually first: building the
        // key allocates several Strings/Vectors that the hit path (every
        // rendered frame without input changes) would throw away again.
        if self.visible_cache_fresh() {
            return self.visible_cache.clone();
        }
        let key = VisibleKey {
            search: self.search.trim().to_lowercase(),
            group_filter: self.group_filter.clone(),
            modified_only: self.settings.modified_only,
            dev_mode: self.dev_mode,
            show_active_from_disabled_sources: self.settings.show_active_from_disabled_sources,
            favorites: self.settings.favorite_setting_ids.items.clone(),
            meta_generation: self.profile_meta_service.generation(),
            profile: self.selected_profile.clone(),
            profile_settings: self.profile.as_ref().map(|p| p.settings.len()).unwrap_or(0),
            edits: self.edits.len(),
        };
        let ids = self.rebuild_visible_ids();
        self.visible_cache = ids.clone();
        self.visible_cache_key = Some(key);
        ids
    }

    /// Whether the memoized visible-id list is still valid. Field-by-field
    /// comparison against the live inputs with the exact semantics of
    /// `VisibleKey` equality, so the cache invalidates on the same inputs as
    /// before — just without constructing a key on the hit path.
    fn visible_cache_fresh(&self) -> bool {
        let Some(key) = &self.visible_cache_key else {
            return false;
        };
        let search = self.search.trim();
        // Fast paths first: byte equality, then ASCII-case-insensitive
        // equality. Only a non-ASCII case variant (where `to_lowercase` can
        // also change lengths) falls back to the allocating Unicode compare.
        let search_matches = search == key.search.as_str()
            || (search.is_ascii() && search.eq_ignore_ascii_case(&key.search))
            || search.to_lowercase() == key.search;
        search_matches
            && self.group_filter == key.group_filter
            && self.settings.modified_only == key.modified_only
            && self.dev_mode == key.dev_mode
            && self.settings.show_active_from_disabled_sources
                == key.show_active_from_disabled_sources
            && self.settings.favorite_setting_ids.items == key.favorites
            && self.profile_meta_service.generation() == key.meta_generation
            && self.selected_profile == key.profile
            && self.profile.as_ref().map(|p| p.settings.len()).unwrap_or(0) == key.profile_settings
            && self.edits.len() == key.edits
    }

    fn rebuild_visible_ids(&mut self) -> Vec<u32> {
        let mut ids = self.visible_setting_ids();
        if self.group_filter == VIEW_FAVORITES {
            let favorites = self.settings.favorite_setting_ids.items.clone();
            ids.retain(|id| favorites.contains(id));
        } else if self.group_filter != VIEW_COMMON && self.group_filter != VIEW_ALL {
            let selected_group = self.group_filter.clone();
            ids.retain(|id| {
                self.profile_meta_service
                    .snapshot(*id)
                    .group_name
                    .as_deref()
                    .is_some_and(|group| group == selected_group.as_str())
            });
        }
        ids
    }

    pub fn execute_confirmation(&mut self, confirmation: &Confirmation) {
        match confirmation {
            Confirmation::RestoreProfile(name) => {
                self.driver
                    .send(DriverCommand::RestoreProfile(name.clone()));
                self.status_note = format!("Restoring {name}…");
            }
            Confirmation::RestoreAll => {
                self.reload_profile_after_done = true;
                self.driver.send(DriverCommand::RestoreAll);
            }
            Confirmation::DeleteProfile(name) => {
                self.driver.send(DriverCommand::DeleteProfile(name.clone()));
                self.deleting_profile = Some(name.clone());
                self.retire_profile();
                self.selected_profile.clear();
            }
            Confirmation::RemoveApplication { profile, program } => {
                self.driver.send(DriverCommand::DeleteApplication {
                    profile: profile.clone(),
                    program: program.clone(),
                });
            }
            Confirmation::DiscardEdits(next) => match next.clone() {
                NextProfile::Existing(name) => self.open_profile(name),
                NextProfile::New(name) => self.create_and_open_profile(name),
            },
            Confirmation::ImportPrompt { .. } => {}
        }
    }
}

/// The profile whose deletion the driver's current profile list confirms. A list
/// that was requested before the deletion still names it and changes nothing.
fn take_confirmed_deletion(
    deleting: &mut Option<String>,
    profiles: &[ProfileSummary],
) -> Option<String> {
    deleting.take_if(|name| !profiles.iter().any(|profile| profile.name == *name))
}

/// Ctrl+D, but not Ctrl+Alt+D, which toggles the developer mode.
pub(crate) fn favorite_shortcut(input: &egui::InputState) -> bool {
    input.modifiers.command && !input.modifiers.alt && input.key_pressed(egui::Key::D)
}

/// Port of upstream's `SettingState`: how the value shown for a row got there.
/// Drives the leading icon, its color and the row's text color exactly like
/// `StateToIconConverter` / `StateToColorConverter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowState {
    /// No value at all — the row falls back to the metadata default.
    NotAssigned,
    /// A predefined NVIDIA value stored in this profile.
    Nvidia,
    /// An explicit user value in this profile.
    UserDefined,
    /// Inherited from the global / base profile.
    Global,
}

impl RowState {
    pub(crate) fn tooltip(self) -> &'static str {
        match self {
            Self::Nvidia => "NVIDIA setting — defined by the driver profile",
            Self::UserDefined => "User-defined setting — custom value in this profile",
            Self::Global => "Global setting — inherited from the global profile",
            Self::NotAssigned => "Setting is not assigned in this profile",
        }
    }
}

pub(crate) fn row_state_of(state: Option<&crate::model::SettingState>) -> RowState {
    let Some(state) = state else {
        return RowState::NotAssigned;
    };
    let in_profile = state.location == crate::model::SettingLocation::CurrentProfile;
    if state.current_is_predefined && state.predefined_valid {
        if in_profile {
            RowState::Nvidia
        } else {
            RowState::Global
        }
    } else if in_profile {
        RowState::UserDefined
    } else {
        RowState::Global
    }
}

/// Whether bit-level editing is meaningful for a setting, i.e. whether the
/// toolbar's Bit Value Editor unlocks for it.
///
/// Upstream only ever names bits from the mask entries in `Reference.xml`
/// (`BitEditorViewModel.GetMaskDescription`), so the editor is useful for two
/// kinds of integer settings and pointless for the rest:
///
/// * flag settings whose documented values are individual masks — "SLI
///   Compatibility Bits", "Shader Cache Control Flags", …; and
/// * free-form integer settings with no documented values at all — the
///   "Antialiasing - Compatibility (DX9/DX1x)", "Ambient Occlusion -
///   Compatibility" and "rBAR - Options/Flags" family.
///
/// Plain enumerations such as "Vertical Sync" or "Ambient Occlusion - Usage"
/// keep the button greyed out, matching the original application.
///
/// Only *documented* values count. The scan source contributes whatever raw
/// values the modified profiles happen to hold, and compatibility-bit settings
/// appear in hundreds of predefined profiles — judging by the merged list would
/// lock the editor out of exactly the settings it exists for.
pub(crate) fn bit_editor_applies(meta: &crate::meta::SettingMeta, ty: SettingType) -> bool {
    /// Enum-style value lists occasionally use powers of two (0/1/2/4); demand a
    /// clearly flag-shaped list before unlocking on named values alone.
    const MIN_MASK_VALUES: usize = 4;

    let values: &[crate::meta::SourcedValue] = match ty {
        SettingType::Dword => &meta.dword_values,
        SettingType::Qword => &meta.qword_values,
        _ => return false,
    };
    let mut documented = 0usize;
    let mut masks = std::collections::BTreeSet::new();
    for value in values {
        if value.source == crate::meta::Source::Scanned {
            continue;
        }
        let raw = match &value.value {
            crate::meta::SourcedValueKind::Dword(v) => u64::from(*v),
            crate::meta::SourcedValueKind::Qword(v) => *v,
            _ => continue,
        };
        documented += 1;
        if raw != 0 && raw & (raw - 1) == 0 {
            masks.insert(raw);
        }
    }
    documented == 0 || masks.len() >= MIN_MASK_VALUES
}

/// Upstream builds an item even for settings `DRS_GetSetting` does not know,
/// using `SettingMeta.Default{Dword,Qword}Value` — which is zero unless the
/// catalog overrides it. That is why the original shows `0x00000000` where this
/// port used to show `<not set>`. Strings and binaries stay blank upstream.
/// The resolved value of one settings row: the merged dropdown entries, the
/// value to display and its lookup key.
pub(crate) struct RowValue {
    pub(crate) candidates: Vec<DropdownOption>,
    pub(crate) value: Option<SettingValue>,
    pub(crate) key: Option<String>,
}

fn zero_default(ty: SettingType) -> Option<SettingValue> {
    match ty {
        SettingType::Dword => Some(SettingValue::Dword(0)),
        SettingType::Qword => Some(SettingValue::Qword(0)),
        _ => None,
    }
}

fn dropdown_key_of(value: &SettingValue) -> String {
    match value {
        SettingValue::Dword(v) => format!("d{v}"),
        SettingValue::Qword(v) => format!("q{v}"),
        SettingValue::WideString(text) | SettingValue::AnsiString(text) => format!("s{text}"),
        SettingValue::Binary(bytes) => {
            format!(
                "b{}",
                bytes.iter().map(|b| format!("{b:02X}")).collect::<String>()
            )
        }
    }
}

// ---------------------------------------------------------------------------
// Free helper functions used by the view building blocks above.
// ---------------------------------------------------------------------------

/// Borrowing variant of the group label; the returned slice lives as long as
/// `meta`. The list builder calls this once per visible row per frame, so it
/// must not allocate.
fn favorite_group_label_ref<'a>(
    app: &InspectorApp,
    id: u32,
    meta: &'a crate::meta::SettingMeta,
) -> &'a str {
    if app.settings.favorite_setting_ids.items.contains(&id) {
        "⭐ Favorites"
    } else {
        meta.group_name.as_deref().unwrap_or("zz - unknown")
    }
}

fn toggle_hidden_group(app: &mut InspectorApp, group: &str, now_collapsed: bool) {
    let items = &mut app.settings.hidden_setting_groups.items;
    items.retain(|name| name != group);
    if now_collapsed && !group.is_empty() {
        items.push(group.to_owned());
    }
    app.dirty_settings = true;
}

fn profile_export_file_name(profile_name: &str) -> String {
    let safe: String = profile_name
        .chars()
        .map(|c| if r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect();
    format!("{}.nip", safe.trim())
}

fn display_name_for(meta: &crate::meta::SettingMeta, show_id: bool) -> String {
    let base = meta.name.clone().unwrap_or_default();
    let text = if base.starts_with("0x") || base.is_empty() {
        if base.is_empty() {
            base
        } else {
            format!("0x{:08X}", meta.id)
        }
    } else if meta.is_setting_hidden {
        format!("[H] {base}")
    } else {
        base
    };
    if show_id && !text.starts_with("0x") {
        format!("{} {}", crate::drs_util::dword_string(meta.id), text)
    } else {
        text
    }
}

fn hover_description(
    meta: &crate::meta::SettingMeta,
    state: Option<&crate::model::SettingState>,
) -> String {
    let mut parts = Vec::new();
    if let Some(alternates) = meta
        .alternate_names
        .as_deref()
        .filter(|names| !names.is_empty())
    {
        parts.push(format!("Alternate names: {alternates}"));
    }
    parts.push(dlss::replace_dlss_versions(&meta.description));
    if let Some(state) = state {
        parts.push(format!("Raw value: 0x{:016X}", raw_state_value(state)));
        // An unknown location code must annotate the tooltip, never replace it:
        // returning here threw away the alternate names, description and raw value.
        let location = match state.location {
            crate::model::SettingLocation::CurrentProfile => "current profile".to_owned(),
            crate::model::SettingLocation::GlobalProfile => "global profile".to_owned(),
            crate::model::SettingLocation::BaseProfile => "base profile".to_owned(),
            crate::model::SettingLocation::DefaultProfile => "driver default".to_owned(),
            crate::model::SettingLocation::Unknown(other) => format!("unknown ({other})"),
        };
        parts.push(format!("Location: {location}"));
    }
    parts.join("\n")
}

fn raw_state_value(state: &crate::model::SettingState) -> u64 {
    state
        .effective_value()
        .as_u64()
        .or(match state.effective_value() {
            crate::model::SettingValue::Binary(bytes) => {
                Some(bytes.first().copied().unwrap_or(0) as u64)
            }
            _ => None,
        })
        .unwrap_or_default()
}

fn customized(state: Option<&crate::model::SettingState>) -> bool {
    state.map(|state| state.customized()).unwrap_or(false)
}

/// Whether the loaded profile itself carries a user-defined value for `id` —
/// the driver-side customization the row undo affordance acts on. Staged edits
/// are deliberately not counted (unlike `setting_is_modified`), so "Unstage
/// this edit" on a merely-staged setting never turns into a driver delete.
fn setting_is_driver_customized(profile: Option<&ProfileData>, id: u32) -> bool {
    profile
        .and_then(|profile| profile.settings.get(&id))
        .is_some_and(|setting| setting.customized())
}

fn staged_reset(edits: &ProfileEdits, id: u32) -> bool {
    matches!(edits.settings.get(&id), Some(SettingEdit::Reset))
}

/// The input of the "Add Application" dialog.
#[derive(Debug, Default)]
pub(crate) struct NewApplication {
    text: String,
    /// Full path of the program, if it is known.
    path: Option<String>,
}

impl NewApplication {
    fn choose(&mut self, path: &std::path::Path, by_path: bool) {
        let path = path.display().to_string();
        self.text = if by_path { &path } else { file_name(&path) }.to_owned();
        self.path = Some(path);
    }

    fn unquoted(&self) -> &str {
        self.text.trim().trim_matches('"')
    }

    fn is_path(&self) -> bool {
        std::path::Path::new(self.unquoted()).is_absolute()
    }

    /// Takes over a typed path and forgets the chosen one when the name is another.
    fn follow_text(&mut self) {
        if self.is_path() {
            self.path = Some(self.unquoted().to_owned());
        } else if let Some(path) = &self.path
            && !file_name(path).eq_ignore_ascii_case(self.unquoted())
        {
            self.path = None;
        }
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Splits an Add Application input at an inline `FindFile=` marker.
///
/// The marker is ASCII, so it is located with an ASCII-case-insensitive search
/// on the *original* string. Searching a lowercased copy (upstream-style
/// `to_lowercase().find(...)`) and slicing the original can panic: Unicode
/// lowercasing changes byte lengths ('ẞ' is 3 bytes, its lowercase 'ß' only 2),
/// so the reported index may land mid-character of the original — a
/// `byte index ... is not a char boundary` abort with no dialog in release
/// builds.
fn split_inline_find_file(raw_input: &str) -> (String, Option<String>) {
    const MARKER: &str = "findfile=";
    match find_ascii_ignore_case(raw_input, MARKER) {
        Some(index) => (
            raw_input[..index].trim().trim_matches('"').to_owned(),
            Some(
                raw_input[index + MARKER.len()..]
                    .trim()
                    .trim_matches('"')
                    .to_owned(),
            ),
        ),
        None => (raw_input.trim().trim_matches('"').to_owned(), None),
    }
}

/// Byte index of the first ASCII-case-insensitive occurrence of `needle` in
/// `haystack`. Every byte of an ASCII match is itself ASCII, and ASCII bytes
/// only ever occur as one-byte characters in UTF-8, so the returned index is
/// always a valid char boundary.
fn find_ascii_ignore_case(haystack: &str, needle: &str) -> Option<usize> {
    debug_assert!(needle.is_ascii(), "the marker must stay ASCII");
    let needle = needle.as_bytes();
    if needle.is_empty() {
        return None;
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle))
}

/// One selectable entry of the merged predefined-value dropdown.
#[derive(Debug, Clone)]
pub(crate) struct DropdownOption {
    /// What the row shows for this value.
    display_text: String,
    /// What the list shows, if it says more.
    list_text: Option<String>,
    key: String,
    kind: ValueKindSel,
    dword: u32,
    qword: u64,
    text: String,
    bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValueKindSel {
    Dword,
    Qword,
    Text,
    Binary,
}

impl DropdownOption {
    /// Borrowing accessor: candidate lists are scanned per row and per frame,
    /// so handing out a clone of the key would churn the allocator for nothing.
    fn key(&self) -> &str {
        &self.key
    }

    fn to_setting_value(&self, ty: SettingType) -> Option<SettingValue> {
        match self.kind {
            ValueKindSel::Dword => Some(SettingValue::Dword(self.dword)),
            ValueKindSel::Qword => Some(SettingValue::Qword(self.qword)),
            ValueKindSel::Text => Some(match ty {
                SettingType::AnsiString => SettingValue::AnsiString(self.text.clone()),
                other => {
                    let _ = other;
                    SettingValue::WideString(self.text.clone())
                }
            }),
            ValueKindSel::Binary => Some(SettingValue::Binary(self.bytes.clone())),
        }
    }
}

fn option_from_sourced(value: &crate::meta::SourcedValue, prefix_raw: bool) -> DropdownOption {
    use crate::meta::SourcedValueKind as K;
    let (kind, key, text, name) = match &value.value {
        K::Dword(v) => (
            ValueKindSel::Dword,
            format!("d{v}"),
            crate::drs_util::dword_string(*v),
            value.name.clone(),
        ),
        K::Qword(v) => (
            ValueKindSel::Qword,
            format!("q{v}"),
            crate::drs_util::qword_string(*v),
            value.name.clone(),
        ),
        K::String(s) => (ValueKindSel::Text, format!("s{s}"), s.clone(), s.clone()),
        K::Binary(bytes) => (
            ValueKindSel::Binary,
            format!(
                "b{}",
                bytes.iter().map(|b| format!("{b:02X}")).collect::<String>()
            ),
            crate::drs_util::binary_string(bytes.as_slice()),
            value.name.clone(),
        ),
    };
    let display_text =
        if prefix_raw && matches!(kind, ValueKindSel::Dword) && !value.name.starts_with("0x") {
            format!("{text} {name}")
        } else {
            name.clone()
        };
    // A number without a name lists the profiles that use it, which is too much for the row.
    let used_by = value.source != crate::meta::Source::Scanned
        && name
            .strip_prefix(&text)
            .is_some_and(|rest| rest.starts_with(" ("));
    let (display_text, list_text) = if used_by {
        (text, Some(name.clone()))
    } else {
        (display_text, None)
    };
    DropdownOption {
        display_text,
        list_text,
        key,
        kind,
        dword: match value.value {
            K::Dword(v) => v,
            _ => 0,
        },
        qword: match &value.value {
            K::Qword(v) => *v,
            K::Dword(v) => u64::from(*v),
            _ => 0,
        },
        text: name,
        bytes: match &value.value {
            K::Binary(bytes) => bytes.clone(),
            _ => Vec::new(),
        },
    }
}

fn merged_dropdown_values(
    meta: std::rc::Rc<crate::meta::SettingMeta>,
    ty: SettingType,
    settings: &UserSettings,
) -> Vec<DropdownOption> {
    let list = match ty {
        SettingType::Dword => &meta.dword_values,
        SettingType::Qword => &meta.qword_values,
        SettingType::WideString | SettingType::AnsiString => &meta.string_values,
        SettingType::Binary => &meta.binary_values,
    };
    list.iter()
        .map(|value| option_from_sourced(value, settings.add_raw_value_to_common))
        .collect()
}

/// Upstream's status bar: `<known> known (<in profiles> in profiles / <seen> seen)`,
/// where "known" is the *union* of the CSN and Reference ids (this used to add
/// the two counts, double counting every id present in both).
fn known_settings_text(service: &DrsMetaService) -> String {
    let sources = service.sources();
    let mut known: HashSet<u32> = sources.custom.entries.keys().copied().collect();
    if let Some(reference) = sources.reference.as_ref() {
        known.extend(reference.entries.keys().copied());
    }
    match sources.scanned.as_ref() {
        Some(scanned) => {
            let in_use = known.iter().filter(|id| scanned.was_seen(**id)).count();
            format!(
                "{} known ({in_use} in profiles / {} seen)",
                known.len(),
                scanned.seen_count()
            )
        }
        None => format!("{} known settings", known.len()),
    }
}

/// Cached: the DRS update stamp is read from disk once per process. The footer
/// asks for it on every repaint, and a filesystem stat per frame is pure waste.
fn ota_timestamp() -> Option<&'static str> {
    static STAMP: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    STAMP.get_or_init(read_ota_timestamp).as_deref()
}

fn read_ota_timestamp() -> Option<String> {
    for candidate in [
        PathBuf::from(r"C:\ProgramData\NVIDIA Corporation\Drs\update.bin"),
        std::env::var_os("SystemDrive")
            .map(|drive| {
                PathBuf::from(format!(
                    "{}\\ProgramData\\NVIDIA Corporation\\Drs\\update.bin",
                    drive.to_string_lossy()
                ))
            })
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData\NVIDIA Corporation\Drs\update.bin")),
    ] {
        if let Ok(metadata) = std::fs::metadata(&candidate)
            && let Ok(modified) = metadata.modified()
            && let Ok(duration) = modified.duration_since(std::time::UNIX_EPOCH)
        {
            let seconds = duration.as_secs();
            let days = seconds / 86_400;
            let rem = seconds % 86_400;
            // Simple UTC formatting avoids pulling chrono into the build.
            let (year, month, day) = civil_from_days(days as i64);
            return Some(format!(
                "{year}-{month:02}-{day:02} {:02}:{:02} UTC",
                rem / 3600,
                (rem % 3600) / 60
            ));
        }
    }
    None
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    ((if m <= 2 { y + 1 } else { y }), m, d)
}

fn sorted_group_names(app: &mut InspectorApp) -> Vec<String> {
    let mut groups: BTreeSet<String> = BTreeSet::new();
    for id in app.common_setting_ids() {
        groups.insert(
            app.profile_meta_service
                .snapshot(id)
                .group_name
                .clone()
                .unwrap_or_else(|| "zz - unknown".into()),
        );
    }
    groups.into_iter().collect()
}

/// The previous profile during a switch. Loading usually takes a fraction of a
/// second; blanking the window for that long would flash.
struct OutgoingProfile {
    /// Only `None` while swapped in for drawing.
    profile: Option<ProfileData>,
    name: String,
    global: bool,
    since: std::time::Instant,
}

/// After this time the loading indicator replaces the outgoing profile, so old
/// values never stay below the new name while the driver is busy.
const OUTGOING_LIMIT: std::time::Duration = std::time::Duration::from_millis(400);

/// Whether a loaded profile is the one that was asked for. The global profile
/// is requested by a placeholder name; `base` is its real name once known.
fn answers_request(requested: &str, requested_global: bool, base: &str, loaded: &str) -> bool {
    if requested_global {
        base.is_empty() || loaded == base
    } else {
        loaded == requested
    }
}

/// List view entries that are not setting groups.
pub(crate) const VIEW_COMMON: &str = "Common Settings";
pub(crate) const VIEW_ALL: &str = "All Settings";
pub(crate) const VIEW_FAVORITES: &str = "⭐ Favorites";

/// The view to start with, see `InspectorApp::check_restored_view`.
fn restored_view(prefs: &ProfilePrefs) -> String {
    match prefs.setting_view() {
        "" => VIEW_COMMON.to_owned(),
        view => view.to_owned(),
    }
}

/// Settings of the common view: the curated catalog plus whatever the user must
/// not lose sight of, wherever it comes from — favorites, staged edits and, by
/// option, settings that the open profile itself defines. Inherited values do
/// not count: every known setting is read, so that would pull in most of them.
fn common_view_ids(
    curated: impl IntoIterator<Item = u32>,
    settings: &UserSettings,
    edits: &ProfileEdits,
    profile: Option<&ProfileData>,
) -> BTreeSet<u32> {
    let mut ids: BTreeSet<u32> = curated.into_iter().collect();
    ids.extend(settings.favorite_setting_ids.items.iter().copied());
    ids.extend(edits.settings.keys().copied());
    if settings.show_active_from_disabled_sources
        && let Some(profile) = profile
    {
        ids.extend(
            profile
                .settings
                .values()
                .filter(|state| state.location == crate::model::SettingLocation::CurrentProfile)
                .map(|state| state.id),
        );
    }
    ids
}

/// Value-resolution options derived from persisted user settings.
fn resolution_options_from(settings: &UserSettings, common_only: bool) -> ResolutionOptions {
    resolution_options_with_driver(settings, common_only, 0.0)
}

/// Same, but carrying the running driver version so the catalogs'
/// `MinRequiredDriverVersion` / `MaxRequiredDriverVersion` and the
/// "3D Vision removed after 425.31" rules can actually take effect.
///
/// Every source contributes settings, the list view decides which ones to show;
/// `common_only` (`-showOnlyCSN`) limits the whole session to the curated ones.
fn resolution_options_with_driver(
    settings: &UserSettings,
    common_only: bool,
    driver_version: f32,
) -> ResolutionOptions {
    use crate::meta::Source;
    let enabled_setting_sources = if common_only {
        [Source::Custom].into()
    } else {
        Source::all().into()
    };

    let mut enabled_value_sources = BTreeSet::new();
    if settings.value_source_common {
        enabled_value_sources.insert(Source::Custom);
    }
    if settings.value_source_driver {
        enabled_value_sources.insert(Source::Driver);
    }
    if settings.value_source_constants {
        enabled_value_sources.insert(Source::Constants);
    }
    if settings.value_source_reference {
        enabled_value_sources.insert(Source::Reference);
    }
    if settings.value_source_scan {
        enabled_value_sources.insert(Source::Scanned);
    }

    ResolutionOptions {
        enabled_setting_sources,
        enabled_value_sources,
        merge_distinct_values: settings.merge_distinct_values,
        add_predefined_app_list_to_common: settings.add_predefined_app_list_to_common,
        add_raw_value_to_common: settings.add_raw_value_to_common,
        allow_meta_from_inactive_sources: true,
        driver_version,
    }
}

/// `SYS_GetDriverAndBranchVersion` reports hundredths (56633 -> 566.33), which is
/// the form the XML catalogs express their driver ranges in.
fn driver_version_as_float(raw: u32) -> f32 {
    raw as f32 / 100.0
}

impl InspectorApp {
    /// Upstream CopySettingsToClipboard: user-defined rows of the current profile.
    fn clipboard_summary(&self) -> String {
        let mut lines = vec![
            "### nvoxide ###".to_owned(),
            format!("Profile: {}", self.selected_profile),
            String::new(),
        ];
        let Some(profile) = &self.profile else {
            return lines.join("\n");
        };
        let mut rows: Vec<(u32, String, String)> = profile
            .settings
            .values()
            .filter(|state| state.customized())
            .map(|state| {
                let meta = &self.profile_meta_service;
                let name = meta
                    .snapshot(state.id)
                    .name
                    .clone()
                    .unwrap_or_else(|| state.driver_name.clone());
                (state.id, name, state.effective_value().compact())
            })
            .collect();
        rows.sort_by_key(|a| a.1.to_lowercase());
        for (_id, name, value) in rows {
            lines.push(format!("{name:<40} {value}"));
        }
        lines.join("\n")
    }

    pub fn enqueue_import(&mut self, paths: Vec<PathBuf>) {
        self.confirmations.push_back(Confirmation::ImportPrompt {
            paths,
            suggested: None,
        });
    }

    pub fn dispatch_import(&mut self, paths: Vec<PathBuf>, mode: NipImportMode) {
        // Remember the choice so the next prompt preselects it.
        let preference = ImportMode::from(mode);
        if self.import_mode != preference {
            self.import_mode = preference;
            self.settings.import_mode = preference;
            self.dirty_settings = true;
        }
        self.reload_profile_after_done = true;
        self.driver.send(DriverCommand::ImportNip { paths, mode });
    }

    /// Commits a text edit into staged changes.
    fn commit_text_value(&mut self, id: u32, ty: SettingType, text: &str) {
        match SettingValue::parse_for_type(ty, text) {
            Ok(value) => {
                self.stage_value(id, value);
                self.error = None;
            }
            Err(error) => self.show_snackbar(format!("Invalid value: {error}"), "Error"),
        }
    }
}

/// Win32 work area (screen minus taskbar) of the monitor containing the given
/// pixel position, as `(left, top, right, bottom)`.
#[cfg(target_os = "windows")]
fn monitor_work_area_containing(x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
    crate::win32::work_area_near(x, y)
}

#[cfg(not(target_os = "windows"))]
fn monitor_work_area_containing(_x: i32, _y: i32) -> Option<(i32, i32, i32, i32)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{SettingLocation, SettingState};

    fn state(id: u32, location: SettingLocation, predefined: bool) -> SettingState {
        SettingState {
            id,
            driver_name: format!("0x{id:08X}"),
            setting_type: SettingType::Dword,
            location,
            current_is_predefined: predefined,
            predefined_valid: predefined,
            predefined_value: SettingValue::Dword(1),
            current_value: SettingValue::Dword(2),
        }
    }

    fn profile_with(states: &[SettingState]) -> ProfileData {
        ProfileData {
            summary: ProfileSummary {
                name: "Test Profile".into(),
                predefined: false,
                application_count: 0,
                setting_count: states.len() as u32,
                gpu_support: 0,
            },
            applications: Vec::new(),
            settings: states
                .iter()
                .map(|state| (state.id, state.clone()))
                .collect(),
            inherited: HashMap::new(),
        }
    }

    /// Regression: the row undo affordance used to stage a driver-side `Reset`
    /// whenever *any* edit was staged, because `setting_is_modified` counts
    /// staged edits. On a setting the driver does not customize (e.g. a
    /// predefined value) "Unstage this edit" then deleted the value on Apply.
    #[test]
    fn undo_on_merely_staged_setting_does_not_stage_a_driver_reset() {
        // A predefined value in the current profile and an inherited global
        // value are not driver-customized.
        for location in [
            SettingLocation::CurrentProfile,
            SettingLocation::GlobalProfile,
        ] {
            let profile = profile_with(&[state(0x10, location, true)]);
            assert!(!setting_is_driver_customized(Some(&profile), 0x10));
            // No staged edit either.
            assert!(!setting_is_driver_customized(Some(&profile), 0x11));
        }
        // A user-defined value in the current profile is driver-customized.
        let profile = profile_with(&[state(0x20, SettingLocation::CurrentProfile, false)]);
        assert!(setting_is_driver_customized(Some(&profile), 0x20));
        // Without a loaded profile nothing is driver-customized.
        assert!(!setting_is_driver_customized(None, 0x20));
    }

    fn app() -> InspectorApp {
        let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
        InspectorApp::new(&cc, Vec::new(), false, true, true)
    }

    /// Handles the events of the driver until `done`.
    fn run_until(app: &mut InspectorApp, done: impl Fn(&InspectorApp) -> bool) {
        let ctx = egui::Context::default();
        let start = std::time::Instant::now();
        while !done(app) {
            assert!(start.elapsed().as_secs() < 20, "{}", app.status_note);
            app.poll_driver(&ctx);
            std::thread::yield_now();
        }
    }

    /// Regression: they were sorted by groups that the list does not show.
    #[test]
    fn favorites_are_sorted_by_name() {
        let mut app = app();
        run_until(&mut app, |app| app.profile.is_some());
        app.group_filter = VIEW_COMMON.into();
        let name_and_group = |app: &InspectorApp, id: u32| {
            let meta = app.profile_meta_service.snapshot(id);
            let name = meta.name.clone().unwrap_or_default().to_lowercase();
            (name, meta.group_name.clone())
        };
        // The other settings stay sorted by group, so both ends are in different ones.
        let ids = app.layout_visible_ids();
        app.settings.favorite_setting_ids.items = ids.iter().copied().step_by(7).collect();
        let count = app.settings.favorite_setting_ids.items.len();

        for view in [VIEW_COMMON, VIEW_FAVORITES] {
            app.group_filter = view.into();
            let ids = app.layout_visible_ids();
            let favorites: Vec<_> = ids[..count]
                .iter()
                .map(|id| name_and_group(&app, *id))
                .collect();
            assert!(favorites.is_sorted_by_key(|(name, _)| name), "{view}");
            assert!(!favorites.is_sorted_by_key(|(_, group)| group), "{view}");
        }
    }

    /// Regression: every start showed the common settings.
    #[test]
    fn the_chosen_view_survives_a_restart() {
        let file = format!("nvoxide-view-{}.xml", std::process::id());
        let file = std::env::temp_dir().join(file);
        let _ = std::fs::remove_file(&file);
        // Like a start: the saved view is taken over and checked with the first profile.
        let start = |show_only_csn: bool| {
            let mut app = app();
            app.show_only_csn = show_only_csn;
            app.settings.favorite_setting_ids.items.clear();
            app.profile_prefs = ProfilePrefs::load_from(file.clone());
            app.group_filter = restored_view(&app.profile_prefs);
            run_until(&mut app, |app| app.profile.is_some());
            app
        };

        let mut app = start(false);
        assert_eq!(app.group_filter, VIEW_COMMON);
        let group = app.view_options().pop().expect("a group");
        app.choose_view(group.clone());
        assert_eq!(start(false).group_filter, group);

        app.choose_view(VIEW_ALL.into());
        assert_eq!(start(true).group_filter, VIEW_COMMON, "not available");
        assert_eq!(start(false).group_filter, VIEW_ALL, "still saved");

        for gone in [VIEW_FAVORITES, "A group of an older catalog"] {
            app.choose_view(gone.into());
            assert_eq!(start(false).group_filter, VIEW_COMMON, "{gone}");
        }
        app.choose_view(VIEW_FAVORITES.into());
        let saved = ProfilePrefs::load_from(file.clone());
        assert_eq!(saved.setting_view(), VIEW_FAVORITES);
        let _ = std::fs::remove_file(&file);
    }

    /// Regression: both threw the staged changes away.
    #[test]
    fn staged_changes_survive_adding_and_removing_an_application() {
        let mut app = app();
        run_until(&mut app, |app| app.profile.is_some());
        app.select_profile("Starfield".into());
        run_until(&mut app, |app| app.profile.is_some());
        app.stage_value(0x1095_DEF8, SettingValue::Dword(7));
        let count = |app: &InspectorApp| app.profile.as_ref().map(|p| p.applications.len());
        let before = count(&app);
        app.add_application_dialog_confirm("new.exe".into(), String::new());
        run_until(&mut app, |app| count(app) != before);
        assert_eq!(app.edits.len(), 1);
        app.execute_confirmation(&Confirmation::RemoveApplication {
            profile: "Starfield".into(),
            program: crate::programs::Program::new("new.exe", None),
        });
        run_until(&mut app, |app| count(app) == before);
        assert_eq!(app.edits.len(), 1);
        assert_eq!(app.edit_text.len(), 1);
    }

    #[test]
    fn installed_games_follow_added_and_removed_applications() {
        use crate::games::{InstalledGame, Launcher};

        let mut app = app();
        run_until(&mut app, |app| app.profile.is_some());
        app.select_profile("Starfield".into());
        run_until(&mut app, |app| app.profile.is_some());
        app.execute_confirmation(&Confirmation::RestoreProfile("Starfield".into()));
        app.start_scan(true);
        run_until(&mut app, |app| !app.scan_in_progress);
        let listed = |app: &InspectorApp| {
            app.modified_profiles
                .as_ref()
                .expect("scanned")
                .iter()
                .any(|name| name == "Starfield")
        };
        assert!(!listed(&app));
        let (sender, receiver) = std::sync::mpsc::channel();
        app.games.start_search(receiver);
        sender
            .send(InstalledGame {
                launcher: Launcher::Steam,
                name: "Mod".into(),
                executables: vec![PathBuf::from("mod.exe")],
            })
            .expect("send");
        drop(sender);
        run_until(&mut app, |app| !app.games.is_searching());
        assert_eq!(app.games.without_profile(), ["Mod"]);
        app.add_application_dialog_confirm("mod.exe".into(), String::new());
        run_until(&mut app, |app| {
            app.games.launchers_of("Starfield") == Some("Steam")
        });
        assert!(app.games.without_profile().is_empty());
        assert!(listed(&app));
        app.execute_confirmation(&Confirmation::RemoveApplication {
            profile: "Starfield".into(),
            program: crate::programs::Program::new("mod.exe", None),
        });
        run_until(&mut app, |app| {
            app.games.launchers_of("Starfield").is_none()
        });
        assert!(!listed(&app));
        assert_eq!(app.games.without_profile(), ["Mod"]);
    }

    /// Regression: Ctrl+R removed what the full scan had found.
    #[test]
    fn a_rescan_keeps_the_scanned_values() {
        let mut app = app();
        run_until(&mut app, |app| app.profile.is_some());
        let scanned = |app: &InspectorApp| {
            let sources = app.profile_meta_service.sources();
            let scanned = sources.scanned.as_ref();
            scanned.map_or(0, ScannedMetaSource::seen_count)
        };
        app.start_scan(false);
        run_until(&mut app, |app| !app.scan_in_progress);
        let before = scanned(&app);
        assert!(before > 0);
        app.rescan();
        run_until(&mut app, |app| !app.scan_in_progress);
        assert_eq!(scanned(&app), before);
    }

    /// Regression: only profiles known from the last scan were exported.
    #[test]
    fn an_export_contains_profiles_created_after_the_scan() {
        let mut app = app();
        run_until(&mut app, |app| app.profile.is_some());
        app.start_scan(true);
        run_until(&mut app, |app| !app.scan_in_progress);
        assert!(!app.modified_profiles.as_ref().expect("scanned").is_empty());
        app.create_profile("Brand New".into());
        let path = std::env::temp_dir().join(format!("nvoxide-all-{}.nip", std::process::id()));
        app.export_customized(path.clone());
        // The file gets its name once it is complete.
        run_until(&mut app, |_| path.exists());
        let exported = crate::nip::NipProfiles::read(&path).expect("read");
        std::fs::remove_file(&path).expect("remove");
        let mut names = exported.profiles.iter().map(|p| p.profile_name.as_str());
        assert!(names.any(|name| name == "Brand New"));
        run_until(&mut app, |app| {
            app.profiles.iter().any(|p| p.name == "Brand New")
        });
    }

    #[test]
    fn a_deletion_counts_once_the_profile_list_lacks_the_profile() {
        let summary = |name: &str| ProfileSummary {
            name: name.into(),
            predefined: false,
            application_count: 0,
            setting_count: 0,
            gpu_support: 0,
        };
        let mut deleting = Some("Doom".to_owned());
        assert_eq!(
            take_confirmed_deletion(&mut deleting, &[summary("Doom"), summary("Quake")]),
            None
        );
        assert!(
            deleting.is_some(),
            "an outdated list keeps the request pending"
        );
        assert_eq!(
            take_confirmed_deletion(&mut deleting, &[summary("DOOM")]).as_deref(),
            Some("Doom")
        );
        assert_eq!(take_confirmed_deletion(&mut deleting, &[]), None);
    }

    #[test]
    fn only_the_requested_profile_is_opened() {
        assert!(answers_request("Game A", false, "Base", "Game A"));
        assert!(!answers_request("Game B", false, "Base", "Game A"));
        assert!(!answers_request("Kenshi", false, "Base", "kenshi"));
        // The global profile must never be shown with the values of another.
        assert!(answers_request(GLOBAL_PROFILE_NAME, true, "Base", "Base"));
        assert!(!answers_request(
            GLOBAL_PROFILE_NAME,
            true,
            "Base",
            "Game A"
        ));
        assert!(answers_request(GLOBAL_PROFILE_NAME, true, "", "Base"));
    }

    #[test]
    fn common_view_keeps_everything_the_user_touched() {
        let profile = profile_with(&[
            state(0x20, SettingLocation::CurrentProfile, true),
            state(0x30, SettingLocation::GlobalProfile, false),
        ]);
        let mut settings = UserSettings::default();
        settings.favorite_setting_ids.items = vec![0x40];
        let mut edits = ProfileEdits::default();
        edits.settings.insert(0x50, SettingEdit::Reset);

        let ids = common_view_ids([0x10], &settings, &edits, Some(&profile));
        // 0x30 is only inherited, so it belongs to the "all" view alone.
        assert_eq!(
            ids.into_iter().collect::<Vec<_>>(),
            [0x10, 0x20, 0x40, 0x50]
        );

        settings.show_active_from_disabled_sources = false;
        let ids = common_view_ids([0x10], &settings, &edits, Some(&profile));
        assert_eq!(ids.into_iter().collect::<Vec<_>>(), [0x10, 0x40, 0x50]);
    }

    #[test]
    fn all_settings_contain_far_more_than_the_common_view() {
        let ids = |bytes: &[u8]| -> HashMap<u32, XmlEntry> {
            parse_csn_bytes(bytes)
                .expect("shipped catalog parses")
                .into_iter()
                .collect()
        };
        // Stale choices from the original application must not limit the view.
        let settings = UserSettings {
            setting_source_common: false,
            setting_source_reference: false,
            ..UserSettings::default()
        };
        let service = |common_only| {
            let sources = MetaSources {
                custom: XmlMetaSource::from_entries(
                    Source::Custom,
                    ids(crate::EMBEDDED_CUSTOM_SETTING_NAMES),
                ),
                driver: crate::meta::DriverMetaSource::new(vec![0x1234_5678]),
                constants: crate::meta::ConstantMetaSource,
                reference: Some(XmlMetaSource::from_entries(
                    Source::Reference,
                    ids(crate::EMBEDDED_REFERENCE),
                )),
                scanned: None,
            };
            DrsMetaService::new(sources, resolution_options_from(&settings, common_only))
        };
        let curated = ids(crate::EMBEDDED_CUSTOM_SETTING_NAMES).len();
        let all = service(false).get_setting_ids();
        assert!(all.len() > curated + 700, "{} of {curated}", all.len());
        assert!(
            all.contains(&0x1234_5678),
            "driver-reported ids are included"
        );
        assert_eq!(
            service(true).get_setting_ids().len(),
            curated,
            "-showOnlyCSN"
        );
    }

    /// Regression: pasting Unicode into the Add Application field used to
    /// panic with `byte index ... is not a char boundary`, because the
    /// `FindFile=` marker was searched in a lowercased copy (whose byte
    /// lengths differ) while the string was sliced on the original.
    #[test]
    fn inline_find_file_survives_non_ascii_input() {
        // 'ẞ' is 3 bytes in UTF-8, its lowercase 'ß' only 2 — the old index
        // pointed into the middle of the original string.
        let (executable, inline_find) = split_inline_find_file("ẞfindfile=x");
        assert_eq!(executable, "ẞ");
        assert_eq!(inline_find.as_deref(), Some("x"));
    }

    #[test]
    fn inline_find_file_matches_case_insensitively_and_keeps_case() {
        let (executable, inline_find) = split_inline_find_file(r#""Game.EXE" FindFILE=C:\Games"#);
        assert_eq!(executable, "Game.EXE");
        assert_eq!(inline_find.as_deref(), Some(r"C:\Games"));
    }

    #[test]
    fn inline_find_file_absent_keeps_whole_input() {
        let (executable, inline_find) = split_inline_find_file("  game.exe  ");
        assert_eq!(executable, "game.exe");
        assert_eq!(inline_find, None);
    }
}
