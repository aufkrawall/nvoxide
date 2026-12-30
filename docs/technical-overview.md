# Technical overview

nvoxide is a complete Rust rewrite of
[Nvidia Profile Inspector](https://github.com/Orbmu2k/nvidiaProfileInspector) ("upstream" below). It
talks to the same driver interface (NVAPI DRS through NVIDIA's `nvapi64.dll`) and contains no C# or C
sources.

## Features

* Profile list with the global driver profile, user profiles, predefined profiles. Unlike
  upstream, it includes predefined profiles without applications.
* Favorite profiles, kept in `nvoxide.xml` next to `settings.xml`, because upstream drops elements it
  does not know when it saves `settings.xml`.
* Installed games: found through the data the launchers leave on the PC, and through the list of games
  that Windows has recognized when they were started (`HKCU\System\GameConfigStore`; entries without a
  title id are ignored, because they include video players). Read-only, without network access.
  The driver then names the profile for each executable (`DRS_FindApplicationByName`), so the result
  matches what it applies when the game starts. Each drive is searched on its own thread, because a
  sleeping hard disk can take half a minute to answer. Games outside the launchers are missing until
  they have been started once and Windows has recognized them.
  `cargo test live_detection -- --ignored --nocapture` prints what is found on a PC.
* Per-profile application management incl. `FindFile`/`fileInFolder` hints,
  browse dialog and inline `game.exe FindFile=...` inputs.
* Setting table grouped like upstream (favorites first), with hidden-setting dev mode,
  hex IDs and copy-to-clipboard on double-click. The list is virtualized, so
  "All Settings" scrolls as smoothly as the common view.
* Editable value cells: pick a predefined value from the dropdown or type a raw
  value (`0x00000001`, `4096`, `AA-BB-CC`) exactly like upstream's editable combo.
* Every known setting id is read with `DRS_GetSetting`, so rows show the value
  actually in force (profile → global → base) instead of looking unset, with the
  leading icon reporting where it came from (NVIDIA / user / global / unassigned).
* Keyboard navigation through the settings list (arrows, Home/End) with the
  selection scrolled into view.
* Search matches names, groups, hex (`0x…`) and decimal setting IDs, with a
  match count and `Esc` to clear; group filter includes a ⭐ Favorites entry.
* Common Settings / All Settings / group view next to the search field, a filter flyout
  (dropdown value sources, value-merging options, restore defaults) and a modified-only toggle.
* Keyboard shortcuts matching upstream: `Ctrl+F` search, `Ctrl+S` apply,
  `Ctrl+R` rescan, `Ctrl+Alt+D` developer mode, `Esc` clear search. New: `Ctrl+D` marks the
  profile as a favorite.
* Five metadata sources exactly like upstream's `DrsSettingsMetaService`
  (`CustomSettingNames.xml`, live driver queries, embedded NVIDIA constant tables from
  NvApiDriverSettings.h, optional `Reference.xml`, plus profile-scan results) with
  configurable value sources, value merging, app-list suffixing and raw-value
  prefixes.
* Modified-profile scan (`DrsScannerService` port) reporting progress in the toolbar.
* Bit Value Editor for bitmask settings — compatibility bits, SLI/flag settings and
  free-form integer settings — with `Reference.xml`-derived bit names, an editable
  hex field (with decimal readout and copy), a bit filter, select-all and
  `Esc` to close. Plain enumerations keep the button disabled, as upstream.
* Import/export of `.nip` files (XML in upstream's exact schema, UTF-16 encoded) with
  replace-vs-merge prompt on drag&drop or file picker; the prompt preselects the
  persisted preference (or `-mergeImport`/`-replaceImport` for startup files) and
  remembers the choice. Export of the current profile can include NVIDIA
  predefined values; plus export of all customized profiles and NVIDIA
  text-format import/export.
* Restore of single/all profiles, create/delete of custom profiles.
* Programs of a profile (`src/programs.rs`): the driver refuses an entry that a more general one, such as
  `game.exe` or `g*.exe`, already covers in any profile. More general entries are therefore taken out for a
  moment and put back, within one session that is saved only as a whole.
* DLSS `${DlssVersion}`-style placeholders resolved from NGX config.
* Persistent favorites, filter options, source selections, themes, density,
  update channel and import/export preferences via
  upstream-compatible `settings.xml`.
* Themes: Dark, Midnight, Slate Light, Clean White; Modern/Compact density.
* The default CPU renderer and optional Direct3D 12 or Vulkan renderer use
  [egui-clearcpu](https://github.com/aufkrawall/egui-clearcpu). Text follows Windows
  ClearType or the horizontal RGB/BGR order reported by Fontconfig on Linux.
  Opaque panels retain subpixel text, including faded labels. Glyph pixels over a
  translucent background use grayscale so the compositor can blend them with one alpha.
* On Windows 11 22H2 and later, `Win11BackdropMode` selects Mica Alt (`Default` or
  `Tabbed`), Mica (`MainWindow`), Acrylic or an opaque window (`Disabled`). The
  title bar and toolbar expose the material. Wayland uses premultiplied surfaces and
  requests compositor blur. `-disableTransparency` forces the opaque path on either platform.
* `-mock` backend generating a deterministic fake driver state so everything above can
  run without NVIDIA hardware or inside CI (`cargo test` covers it end to end).

## Single instance and elevation

Launching the application while it is already running hands the `.nip` files on the
command line to the running instance and shows its window instead of opening a second one.
Whether it is running is decided by a lock on a file in the current user's
`%LOCALAPPDATA%\nvoxide`, which Windows releases when the process ends. The hand-off
goes over a loopback socket on any free port, so it is authenticated with a random
per-session token stored next to the lock, the paths are validated
(existing `.nip` files only), and the running instance still shows the normal
replace-vs-merge import prompt — the primary instance holds an administrator token and
must never apply driver changes unattended.

By default the application relaunches itself elevated once at startup, because the
driver rejects writes for legacy/compatibility setting ids from non-elevated processes.
Pass `-noElevate` to skip that; those rows are then dimmed and explain themselves.

## Not ported

* The in-place update installer (`IUpdateInstaller` / `InplaceUpdateInstaller`):
  nothing is ever downloaded or installed. The release check itself is ported
  (`src/updates.rs`): at the start, `curl.exe` from Windows reads the list of releases from
  GitHub, and a newer one is reported in About. It can be switched off there; `-mock` never checks.
* The startup splash screen. The window opens at once and shows loading progress in the
  settings list; `DisableSplashScreen` round-trips in `settings.xml` without effect.
* `SettingsFilterMode` is a legacy leftover upstream still serializes but no
  longer reads (zero references in the current upstream tree); it round-trips
  here for file compatibility only — the source-filter flyout replaced it.

## Build details

`build.py` fetches `CustomSettingNames.xml` and `Reference.xml` from the pinned
upstream commit into `assets/` and verifies each against a pinned SHA-256 before
using it (the commit URL is immutable, so the digests are stable). They are embedded
into the executable at compile time and not shipped as separate files. A file with the
same name next to the exe replaces the embedded copy as a whole, so a forgotten old copy
hides newer settings; About → Setting catalogs shows which one is in use. Use `--offline` to skip fetching — the
checksums are still enforced. Use `--native-cpu` for a host-tuned binary and
`--zip` for a distributable archive; the archive is a build output and is not
committed to the repository. `build.py` also removes local directory names from the binary and
refuses to package files that still contain your home, project or Cargo folder or a path with your
user name; a plain `cargo build --release` does not. Next to each package it writes a `.sha256` file.

Direct cargo usage also works: `cargo build --release`.

On Windows, `build.py` builds with `stable-x86_64-pc-windows-gnullvm`: Rust's LLVM linker with the
MinGW-w64 libraries that come with that toolchain (`.cargo/config.toml`). The executable uses the C
runtime that is part of Windows 10 and later. `build_resources.rs` writes the icon and the version
information as a resource file, without a resource compiler. Of Microsoft's software, the build uses
only what Windows itself contains, and the open-source `windows` crates (MIT or Apache-2.0) with the
declarations of the system functions. Microsoft's toolchain works as well:
`python3 build.py --toolchain stable-x86_64-pc-windows-msvc`.

### Setup program

`build.py --installer` appends the documents, their sizes and a mark to `nvoxide.exe`. A program that finds
this attachment on itself acts as the setup and installs itself without the attachment, so the installed
files are the same as those in the portable zip (`src/setup.rs`). The window runs with normal rights. It
starts a second process with administrator rights for the changes, which is the same as a silent run with
`/S`, and gets the result through the exit code. While the setup runs, its file is locked against changes.

The installed program removes itself with `-uninstall`. Windows cannot delete a running program, so it moves
itself out of the folder and is deleted at the next restart. `-mock` tries the setup in a temporary folder
without administrator rights; `tools/check_installer.py` uses it.

### Disk space

A release and a test build together take about 1 GB in `target/`. Old versions of dependencies stay
there after updates; `cargo clean` removes them.

## Where setting names and values come from

| Source | What it is | Common Settings | All Settings | Fills dropdowns by default |
|--------|------------|-----------------|--------------|----------------------------|
| `CustomSettingNames.xml` | Upstream's curated list with groups and descriptions | yes | yes | yes |
| Driver | Setting ids and values reported by the installed driver | no | yes | no |
| NVIDIA SDK constants | Tables from `NvApiDriverSettings.h` | no | yes | yes |
| `Reference.xml` | Large, older list of names and bit masks; also names the bits in the Bit Editor | no | yes | yes |
| Profile scan | Values found in the driver's own profiles | no | yes | yes |

Common Settings also shows favorites, pending edits and the settings that the selected
profile defines itself. Settings that the catalogs mark as hidden need developer mode in
both views. The dropdown sources can be changed with the filter button next to the search
field. Unlike upstream, there are no separate switches for the listed settings; their
values in `settings.xml` are kept.

## Code layout

The code layout mirrors the original module structure:

| Rust module | Origin (C#) |
|-------------|-------------|
| `src/nvapi.rs`, `src/nvapi/` | `Native/NVAPI/NvapiDrsWrapper.cs`: `ffi` wraps the library, `api` has the operations, `dump` reads the text export |
| `src/startup_trace.rs` | new: times of the start, with `NVOXIDE_TRACE_STARTUP=1` |
| `src/win32.rs` | new: safe wrappers around Windows functions |
| `src/driver.rs` | UI↔worker command/event plumbing |
| `src/mock.rs` | `NvapiDrsWrapper.Mock.cs` |
| `src/driver_constants.rs` | `Native/NVAPI/NvApiDriverSettings.h` (generated tables) |
| `src/meta.rs` | `Common/Meta/*` five-source resolution engine |
| `src/decrypt.rs` | `Common/DrsDecrypterService.cs` |
| `src/settings.rs` | `Common/Helper/UserSettings.cs` |
| `src/dlss.rs` | `Common/Helper/DlssHelper.cs` |
| `src/drs_util.rs` | `Common/DrsUtil.cs` |
| `src/nip.rs` | `Common/Import/*` XML import/export |
| `src/games.rs` | new: installed games and their profiles |
| `src/profile_prefs.rs` | new: favorite profiles and the profile picker's list |
| `src/app.rs` | `UI/ViewModels/MainViewModel.cs` + views |
| `src/single_instance.rs` | `App.xaml.cs` single-instance hand-off |
| `src/elevation.rs` | the WPF application manifest's `requireAdministrator` |
| `src/elevated_output.rs` | none; messages of a command that runs as administrator |
| `src/backdrop.rs` | Native backdrop selection and fallback |
| `src/text_rendering.rs` | ClearType and Fontconfig text settings |
| `src/file_assoc.rs` | `Common/Helper/FileAssociationHelper.cs` |

All NVAPI FFI is `unsafe` internally but encapsulated behind safe APIs (`Backend`,
`NvApi`); application logic contains no `unsafe` blocks. Struct sizes are pinned by
unit tests matching NVIDIA's headers.
