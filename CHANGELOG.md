# Changelog

## Unreleased

First public version: a Rust rewrite of [Nvidia Profile Inspector](https://github.com/Orbmu2k/nvidiaProfileInspector).
The entries describe the differences from the original.

### Added

- **Installed games:** the profile picker can show only the profiles of games installed through Steam, Epic, GOG, Xbox, EA, Ubisoft and Battle.net, and names the launcher next to them. Games outside these launchers are found once they have been started, if Windows recognized them as games. It also reports installed games that the driver has no profile for.
- **Favorite profiles:** a star in the profile picker and next to the open profile marks favorites (`Ctrl+D`). They are listed first, and the picker can show only favorites.
- **"All Settings":** one list with every setting known from the catalogs, the driver and the profile scan, about 950 in total.
- **Column header:** the settings list has a header with dividers that resize the columns; a double-click fits a column to its content.
- **Installer:** nvoxide is available as a Windows Installer package and as a portable zip. The package installs for all users, replaces older versions and removes its `.nip` file association when it is uninstalled. Settings in `%LOCALAPPDATA%\nvoxide` are kept.

### Changed

- **Single file:** `nvoxide.exe` needs no .NET or other runtime. The setting catalogs are built in; a `CustomSettingNames.xml` or `Reference.xml` next to the executable still replaces them.
- **Much faster driver access:** the driver's profile database is loaded once for consecutive operations instead of every time. On a PC with 8,000 profiles, opening a profile takes less than a millisecond instead of 140, and exporting all customized profiles about a second instead of many minutes.
- **Quick start:** on the same PC, the settings are on screen about a quarter of a second after the start. The driver is opened while the window is being created.
- **`nvapi64.dll` only from the Windows folder:** a file of that name next to the program is not loaded.
- **CPU rendering:** the window is drawn without the graphics driver, and its text follows the Windows ClearType settings. `-useSoftwareRendering` is accepted and has no effect.
- **Built without Visual Studio:** the build needs only Rust and Python, neither the .NET SDK nor Microsoft's compiler, linker or Windows SDK.
- **Own settings folder:** settings are kept in `%LOCALAPPDATA%\nvoxide`. The original's `settings.xml` is copied over on the first start and never changed. Favorite profiles are stored next to it in `nvoxide.xml`.
- **`.nip` files keep opening in the original:** if Nvidia Profile Inspector is registered for them, nvoxide leaves that unchanged.
- **`-silent` imports with an open window:** they are handed to the open window, which asks for confirmation.

### Removed

- **Automatic updates:** nvoxide does not download or install updates.
- **Splash screen and window backdrops:** their values in `settings.xml` are kept for the original.
