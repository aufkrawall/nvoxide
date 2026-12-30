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

![The main window with the list of installed games open, favorites first](docs/screenshots/main.png)

## Features

- **Profiles:** open, create, delete and reset driver profiles, and choose the programs they apply to.
  Profiles can be marked as favorites, or filtered to modified ones and to installed games from
  Steam, Epic, GOG, Xbox, EA, Ubisoft and Battle.net, and others that Windows has recognized as games.
- **Settings:** "Common Settings" lists the ones that are needed most, "All Settings" every known one, about 950.
  Search covers names, groups and hex or decimal IDs. Icons show whether a value is set by you, by the
  global profile or by NVIDIA.
- **Compatible with the original:** reads and writes the same `.nip` files, `settings.xml`,
  `CustomSettingNames.xml` and `Reference.xml`, and accepts the same command-line flags.
- **Single executable:** needs no .NET or other runtime. Available as a setup or as a portable zip.
- **Rendering** defaults to the CPU. You can also use Direct3D 12 on Windows or Vulkan on Linux.
- **Windows 11 backdrops** show through the title bar and toolbar. Text on opaque panels
  follows the Windows ClearType settings, even when the window uses Mica.
- **Imports:** files are checked completely before anything changes. Files that are handed to an open window are
  only applied after you confirm.

## Donations

nvoxide is free. If you want to support its development, you can do so here:

[![GitHub Sponsors](https://img.shields.io/badge/Sponsor%20on%20GitHub-%23EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white)](https://github.com/sponsors/aufkrawall)
[![Ko-fi](https://img.shields.io/badge/Support%20on%20Ko--fi-%23FF6433?style=for-the-badge&logo=kofi&logoColor=white)](https://ko-fi.com/aufkrawall)
[![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-%23FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black)](https://buymeacoffee.com/aufkrawall)

## Getting started

1. Download nvoxide from the [releases page](https://github.com/aufkrawall/nvoxide/releases):
   - `nvoxide-<version>-windows-x64-setup.exe` installs it. A newer setup updates the installed version, and
     Windows' list of installed apps removes it. For scripts, `/S` installs without a window.
   - `nvoxide-<version>-windows-x64-portable.zip` runs from any folder.
2. Start `nvoxide.exe`. It asks for administrator rights, because the driver only accepts changes to
   some older settings from elevated programs. `-noElevate` skips that and makes them read-only.
3. Pick a game profile at the top, change values, then click **Apply Changes**.

Requires 64-bit Windows and an installed NVIDIA driver. The executable is not code-signed, so Windows
SmartScreen may warn on the first start. See also [Antivirus warnings](#antivirus-warnings).

> Changes go directly into the driver's profile database. Export your customized profiles first. Single
> settings, a profile or all profiles can be reset to NVIDIA's defaults.

At the start, nvoxide asks GitHub whether there is a newer version. It downloads and installs nothing, and the
check can be switched off in About. Apart from that, it makes no connections to the internet.

### Antivirus warnings

Antivirus programs may report nvoxide although it is harmless. Such false positives are common for new
programs with few users and no digital signature, especially if they ask for administrator rights or, like the
setup, carry other files inside. Names such as "generic", "heuristic", "ML" or "suspicious" usually mean a guess,
not a known virus.

If you get a warning:

1. Make sure that the file comes from the [releases page](https://github.com/aufkrawall/nvoxide/releases) of this
   project. Do not use copies from other sites.
2. Compare its checksum with the `.sha256` file next to the download. In PowerShell:

   ```powershell
   Get-FileHash .\nvoxide-<version>-windows-x64-setup.exe
   ```

   This shows that the download is complete and unchanged, not that a program is safe.
3. If both are right, report the file to the maker of your antivirus program as a false positive, for
   Microsoft Defender [here](https://www.microsoft.com/en-us/wdsi/filesubmission). That helps other users too.

If you allow the file, make an exception for this one file only, and leave the protection switched on. If you
would rather not trust the download, you can [build nvoxide yourself](#building).

### Use next to Nvidia Profile Inspector

On the first start, nvoxide copies your favorites and options from the original's `settings.xml` to
`%LOCALAPPDATA%\nvoxide`. It does not change the original or its `.nip` file association, so you can use both.
A `settings.xml` next to `nvoxide.exe` takes priority, so a portable copy can have its own settings.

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
| `-useSoftwareRendering`, `-softwareRendering` | Use the CPU renderer (default) |
| `-useGpuRendering` | Use Direct3D 12 on Windows or Vulkan on Linux |
| `-disableTransparency` | Make the whole window opaque for this run |
| `-mock` | Run against the deterministic mock driver (no GPU needed) |
| `-uninstall` | Remove an installed nvoxide; with `/S` without a window |
| `-noElevate` | Do not relaunch elevated; legacy "01 - Compatibility" settings cannot be written then |

Right-click the theme button to choose a **Window backdrop** in About.
If the window started opaque, enabling transparency takes effect on the next launch.
On Windows 11 22H2 or newer with transparency enabled, `Win11BackdropMode` in
`settings.xml` defaults to Mica Alt (`Default` or `Tabbed`). Set it to `MainWindow`
for standard Mica, `Acrylic` for desktop blur or `Disabled` for an opaque window.
On Wayland, enabled modes use translucency and request blur from the compositor.

## Building

Requires [Rust](https://rustup.rs) and Python 3.11 or newer. On Windows, Rust's LLVM toolchain is used. It
brings its own linker, so Visual Studio and the Windows SDK are not needed. Set it up once:

```sh
rustup toolchain install stable-x86_64-pc-windows-gnullvm --profile minimal -c clippy -c rustfmt --force-non-host
rustup override set stable-x86_64-pc-windows-gnullvm    # for this folder only
```

```sh
python3 build.py                      # release build, packaged in dist/
python3 build.py --zip --installer    # also creates the portable zip and the setup
cargo test                            # runs without an NVIDIA GPU
```

See the [technical overview](docs/technical-overview.md) for the build options, the setting catalogs and
the code layout.

## Contributing

Bug fixes are welcome as pull requests. Please read [CONTRIBUTING.md](CONTRIBUTING.md) first, especially before
working on a new feature.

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
- [taskman](https://github.com/aufkrawall/taskman): reimplementation of the Windows Task Manager in Rust

More projects are available on [my GitHub profile](https://github.com/aufkrawall?tab=repositories).

## License

MIT, see [LICENSE](LICENSE). Notices for included third-party material are in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
