<p align="center"><img src="assets/nvoxide.svg" width="112" alt="nvoxide icon"></p>

<h1 align="center">nvoxide</h1>

<p align="center">
A Rust rewrite of <a href="https://github.com/Orbmu2k/nvidiaProfileInspector">Nvidia Profile Inspector</a>:
view and edit the per-game settings of the NVIDIA driver, including the ones that the
NVIDIA App and the control panel do not show.
</p>

<p align="center">
<b><a href="https://github.com/aufkrawall/nvoxide/releases">Download</a></b> ·
<a href="CHANGELOG.md">Changelog</a> ·
<a href="docs/technical-overview.md">Technical overview</a>
</p>

![nvoxide listing game profiles, with favorites first and the launchers of installed games](docs/screenshots/main.png)

## Why nvoxide

- **Installer or portable.** A single `nvoxide.exe` without .NET or other runtimes; install it, or just
  extract and start it.
- **Your profiles keep working.** Reads and writes the same `.nip` files, `settings.xml`,
  `CustomSettingNames.xml` and `Reference.xml` as the original, with the same command-line flags.
- **Every known setting.** "All Settings" lists about 950 settings, "Common Settings" the ones you
  usually need. Search covers names, groups and hex or decimal IDs.
- **Finds your games.** The "Installed" filter shows only the profiles of games you have from Steam, Epic,
  GOG, Xbox, EA, Ubisoft and Battle.net, and of others that Windows has recognized as games.
- **Favorite profiles.** Mark the games you play with a star; they are listed first, or show only them.
- **Shows where a value comes from.** Icons tell whether a value is set by you, by the global profile
  or by NVIDIA.
- **Opens even when graphics are broken.** The interface is drawn by the CPU, so it needs no working
  GPU acceleration, and its ClearType text follows your Windows settings.
- **Careful with your data.** Imports are checked completely before anything changes, files are
  written atomically, and `.nip` files sent to a running window always ask before they are applied.

## Support

[![GitHub Sponsors](https://img.shields.io/badge/Sponsor%20on%20GitHub-%23EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white)](https://github.com/sponsors/aufkrawall)
[![Ko-fi](https://img.shields.io/badge/Support%20on%20Ko--fi-%23FF6433?style=for-the-badge&logo=kofi&logoColor=white)](https://ko-fi.com/aufkrawall)
[![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-%23FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black)](https://buymeacoffee.com/aufkrawall)

Support through GitHub Sponsors, Ko-fi, or Buy Me a Coffee helps with development time, hardware, and
tooling. My other open-source projects would also profit from donations; they are listed in
[Other projects](#other-projects).

## Getting started

1. Download nvoxide from the [releases page](https://github.com/aufkrawall/nvoxide/releases):
   - `nvoxide-<version>-windows-x64.msi` installs it with a Start menu entry. A newer version replaces the
     installed one, and Windows' list of installed apps removes it.
   - `nvoxide-<version>-windows-x64-portable.zip` runs from any folder.
2. Start `nvoxide.exe`. It asks for administrator rights, because the driver only accepts changes to
   some older settings from elevated programs. `-noElevate` skips that and makes them read-only.
3. Pick a game profile at the top, change values, then click **Apply Changes**.

Requires 64-bit Windows and an installed NVIDIA driver. The executable is not code-signed, so Windows
SmartScreen may warn on the first start.

> Changes go directly into the driver's profile database. Export your customized profiles first; single
> settings, a profile or all profiles can be reset to NVIDIA's defaults at any time.

### Coming from Nvidia Profile Inspector?

On the first start, nvoxide copies your favorites and options from the original's `settings.xml` to
`%LOCALAPPDATA%\nvoxide`. The original stays installed, unchanged and in charge of `.nip` files, so you
can use both. A `settings.xml` next to `nvoxide.exe` takes priority, so a
portable copy can carry its own settings.

## Command line

```text
nvoxide.exe [options] [profiles.nip ...]
```

| Flag | Meaning |
|------|---------|
| `-silentImport`, `-silent` | Import given `.nip` files without opening the UI |
| `-mergeImport` | Merge imports instead of replace semantics |
| `-replaceImport` | Force replace semantics |
| `-exportCustomized [file]` | Export all customized profiles headlessly |
| `-createCSN [file]` | Write a CustomSettingNames skeleton from driver ids |
| `-showOnlyCSN` | Start with a common-only view |
| `-disableScan` | Skip the startup modified-profiles scan |
| `-useSoftwareRendering`, `-softwareRendering` | Accepted for compatibility; rendering always happens on the CPU |
| `-disableTransparency` | Accepted for compatibility |
| `-mock` | Run against the deterministic mock driver (no GPU needed) |
| `-unregisterFileType` | Remove this program's `.nip` file association (used by the uninstaller) |
| `-noElevate` | Do not relaunch elevated; legacy "01 - Compatibility" settings cannot be written then |

## Building

Requires [Rust](https://rustup.rs) and Python 3.11 or newer. On Windows, Rust's LLVM toolchain is used. It
brings its own linker, so Visual Studio and the Windows SDK are not needed. Set it up once:

```sh
rustup toolchain install stable-x86_64-pc-windows-gnullvm --profile minimal -c clippy -c rustfmt --force-non-host
rustup override set stable-x86_64-pc-windows-gnullvm    # for this folder only
```

```sh
python3 build.py                      # release build, packaged in dist/
python3 build.py --zip --installer    # also creates the portable zip and the installer
cargo test                            # runs without an NVIDIA GPU
```

See the [technical overview](docs/technical-overview.md) for the build options, the setting catalogs and
the code layout.

## Credits

nvoxide is based on [Nvidia Profile Inspector](https://github.com/Orbmu2k/nvidiaProfileInspector) by
Orbmu2k and its contributors, and uses its setting catalogs. The interface is built on
[egui-clearcpu](https://github.com/aufkrawall/egui-clearcpu), a fork of [egui](https://github.com/emilk/egui).

nvoxide is an independent project. It is not affiliated with or endorsed by NVIDIA, or by the authors of
Nvidia Profile Inspector. NVIDIA and GeForce are trademarks of NVIDIA Corporation.

## Other projects

- [green-curve](https://github.com/aufkrawall/green-curve): open-source GPU curve undervolting and overclocking
- [dlssdl](https://github.com/aufkrawall/dlssdl): checks NVIDIA's servers for DLSS and Streamline updates and downloads them
- [rusty-butter-knife](https://github.com/aufkrawall/rusty-butter-knife): NVIDIA driver post-install debloater
- [capture-engine](https://github.com/aufkrawall/capture-engine): game capture, recording, overlays, graphics overrides, and frame pacing for Windows
- [taskman](https://github.com/aufkrawall/taskman): native-feeling Windows Task Manager reimplementation in Rust

More projects are available on [my GitHub profile](https://github.com/aufkrawall?tab=repositories).

## License

MIT, see [LICENSE](LICENSE). Notices for included third-party material are in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
