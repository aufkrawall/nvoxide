# Changelog

## 0.1.14 - 2026-12-30

### Added

- **Translucent title bar and toolbar:** Windows 11 22H2 and later use Mica Alt by default. Choose Mica, Acrylic or Off in About. Windows' own transparency setting is respected, and `-disableTransparency` turns the effect off for one run.
- **Drawing with the GPU:** `-useGpuRendering` uses Direct3D 12 on Windows or Vulkan on Linux. The CPU stays the default.
- **Wayland transparency:** the title bar and toolbar show the compositor background. Both renderers use Fontconfig's horizontal RGB or BGR order for subpixel text on opaque panels.

### Changed

- **Favorite settings:** they are sorted by name. They were sorted by their original groups, which the favorites do not show, so the order looked random.
- **View of the settings list:** nvoxide starts with the view you chose last, such as "All Settings", "Favorites" or a group, instead of always "Common Settings".

## 0.1.13 - 2026-12-29

### Changed

- **Description box:** it is only as high as its text, up to three lines as before. A setting that you select at the bottom of the list stays visible above it.
- **"Discard" button:** it was called "Reset", which sounded like going back to the defaults. It still discards the changes that are not applied yet.
- **"Defaults" menu:** its entries say that they reset one or all profiles to NVIDIA's defaults, and the question before it names the profile.

### Fixed

- **Unavailable buttons of the toolbar:** they are clearly dimmer than the others. "Discard" looked almost the same with and without changes.
- **Menus of the toolbar:** "Defaults", "Export" and "Import" are only as wide as their text. The other menus are no longer wider than intended either.

## 0.1.12 - 2026-12-29

### Added

- **Modified profiles:** the profile list has a "Modified" filter for your own profiles and those with changed settings or added applications.

### Changed

- **Order of the profile list:** "All profiles" starts with favorites, installed games and modified profiles. The other profiles follow in alphabetical order.
- **Setting names:** they have the same color as the icon in front of them, like in the original: green for values from NVIDIA, blue for values from the global profile. Changes that are not applied yet also show the icon for your own values.
- **"Reset" button:** its tooltip explains that it only discards changes that are not applied yet, and how to undo applied ones.

## 0.1.11 - 2026-12-29

### Changed

- **Selected setting:** the highlighted line is slightly taller, without moving the lines around it.

### Fixed

- **Minimize, maximize and close:** moving the mouse while one of these buttons is pressed no longer moves the window. The button works if the mouse is still on it when you release.
- **Selecting a setting:** its value no longer jumps to the right and down, and is vertically centered in its field.
- **Tearing:** small windows, and windows that were hidden or covered, no longer show parts of two pictures now and then.

## 0.1.10 - 2026-12-29

### Fixed

- **Crash when opening About or another dialog:** nvoxide closed without a message if Windows was set to light mode for apps.

## 0.1.9 - 2026-12-28

### Fixed

- **Removing the last application of a profile:** profiles of NVIDIA were missing in the profile list after a restart. The list now also shows NVIDIA's profiles that have no applications.

## 0.1.8 - 2026-12-28

### Changed

- **"Apply Changes":** the button is bold while there are changes to apply.

### Fixed

- **Resetting a changed setting:** the arrow turns gray as soon as you click it, not only after the change was applied.

## 0.1.7 - 2026-12-28

### Fixed

- **Selected setting:** it no longer looks like a changed one. Bold, bright text now only marks values that you have changed.

## 0.1.6 - 2026-12-28

### Changed

- **Opening another profile:** if changes to the open profile were not applied yet, nvoxide asks before it discards them. Before, they were lost without a message.

### Fixed

- **Deleting a profile:** the buttons of the question had no effect, so no profile could be deleted.
- **Typing a value:** the list of values closes when you press Enter.
- **New profile with a name that exists already:** the message says so instead of showing an error number, and the open profile stays open with its changes.
- **Commands with administrator rights:** their messages, such as the reason why an import failed, also appear when Windows had to start the command as administrator. Before, only the exit code was reported.
- **About:** Escape closes it.

## 0.1.5 - 2026-12-28

### Changed

- **Importing or exporting from the command line:** if Windows has to ask for administrator rights, the command now ends when the work is done and reports whether it succeeded. Before, it ended at once, and an exported file did not exist yet.
- **Import and export in one command:** both are now done by the command itself, also while the nvoxide window is open. Before, the open window took over the import, and the export was skipped. The import also asks for administrator rights now, so it no longer leaves out settings that need them.

### Fixed

- **Running commands as administrator:** if Windows cannot report the result, nvoxide warns you and returns an error. It no longer risks running the same import twice.
- **Exporting all customized profiles:** profiles that were created or changed after the last scan were missing. The export now reads the current state of all profiles.
- **Exporting profiles with other applications:** a game profile of NVIDIA was missing in the export if you had only added applications to it.
- **Modified profiles:** scans and the list in the status bar now include profiles where you only added applications.
- **Installed games:** adding or removing an application updates the matching profiles and launcher names without another search.
- **Damaged or unrelated .nip files:** nvoxide checks the entire XML document before importing. A second root or a misspelled list of settings could previously cause Replace to empty a profile.
- **Moving an application to another profile by import:** depending on the order of the profiles in the file, the application ended up in neither of them.
- **Conflicts during Replace:** if every requested application belongs to another profile, the existing profile keeps its applications and settings. The import reports which profiles it skipped.
- **"Replace" import:** entries of an application that need another file in the same folder than those in the import stayed in the profile.
- **Importing several files at once:** entries for the same application with different required files, including entries without a requirement, are kept in either file order.
- **Adding or removing an application:** changes to settings that were not applied yet were lost.
- **Refresh (Ctrl+R):** the values and profile names found by the first scan disappeared from the value lists.
- **New profiles:** they were missing in the profile list until the next refresh. If a profile cannot be created, nvoxide returns to an existing one.
- **Opening a .nip file while nvoxide is running:** the import suggests the mode that was used last, not always "Replace".
- **Files that the running nvoxide cannot open:** missing files, and more than 64 at once, were left out without a message. Now nothing is imported and a message says why.
- **Profiles whose names differ only in upper and lower case:** they shared their favorite star, the mark of the selected profile and the launcher names.
- **"Retry connection":** after a failed start, the driver version and the names of settings could stay missing.

## 0.1.4 - 2026-12-28

### Changed

- **Lists and menus:** a right click closes them without selecting anything, also when the pointer is inside. Before, this only worked outside.

## 0.1.3 - 2026-12-28

### Fixed

- **Search field:** the mouse pointer is an arrow over the x that clears the search, not the text cursor.

## 0.1.2 - 2026-12-28

### Fixed

- **"Another instance appears to be running":** nvoxide did not start if another program, another Windows user or nvoxide with `-mock` used the same network port. It no longer depends on a certain port.
- **Starting nvoxide a second time:** the open window comes to the front, also when it is minimized, and before Windows asks for administrator rights again.
- **Message when nvoxide does not respond:** it follows the dark or light mode of Windows and is sharp on scaled displays.
- **Resetting settings that need administrator rights:** some of them kept their value, without an error message.
- **Resetting a setting:** until the change was applied, the row showed zero instead of the value that NVIDIA or the global profile gives it.
- **Value lists:** a number that is used by profiles is listed once with the names of the profiles, not a second time without them.
- **Scrolling in value lists:** the row at the top or bottom no longer flickers when the mouse wheel moves the list.
- **Unknown settings:** a value without a name was shown twice in the same row.
- **Profile list:** the entry under the mouse stands out clearly from the background.
- **Update check:** its result shows immediately, not only after the next mouse movement or key press.

## 0.1.1 - 2026-12-28

### Changed

- **Adding applications:** if a program already belongs to another profile, the message names that profile instead of an error number.
- **Import messages:** an import says how many settings it skipped because the driver does not have them or because they need administrator rights.

### Fixed

- **Resetting a setting:** a value that NVIDIA itself had set in a game profile disappeared after changing and resetting it. It now comes back, also when a "replace" import resets it.
- **Import with a program from another profile:** one such program stopped the import of the whole file. Now everything else is imported, and a window lists the programs that were left out.
- **Programs with a condition:** applications that need a certain file in their folder could not be removed, and neither could profiles that contain them. If a program had several of them, an import used the first one for all.
- **Programs with wildcards and paths:** entries such as `gimp*.exe` in any profile no longer prevent importing or adding a program with a more precise name or path.
- **Profile names that differ only in upper and lower case:** an import mixed up their settings.
- **Wrong files:** importing a file that contains no profiles, such as a saved web page, reports an error instead of success.

## 0.1.0 - 2026-12-28

First version: a Rust rewrite of [Nvidia Profile Inspector](https://github.com/Orbmu2k/nvidiaProfileInspector).
The entries describe the differences from the original.

### Added

- **Installed games:** the profile picker can show only the profiles of games installed through Steam, Epic, GOG, Xbox, EA, Ubisoft and Battle.net, and names the launcher next to them. Games outside these launchers are found once they have been started, if Windows recognized them as games. It also reports installed games that the driver has no profile for.
- **Favorite profiles:** a star in the profile picker and next to the open profile marks favorites (`Ctrl+D`). They are listed first, and the picker can show only favorites.
- **"All Settings":** one list with every setting known from the catalogs, the driver and the profile scan, about 950 in total.
- **Column header:** the settings list has a header with dividers that resize the columns; a double-click fits a column to its content.
- **Setup program:** nvoxide is available as a setup program and as a portable zip. The setup is written in Rust like nvoxide itself, installs for all users, updates an installed version and creates the shortcuts you choose. `/S` installs without a window. Removing nvoxide also removes its `.nip` file association; settings in `%LOCALAPPDATA%\nvoxide` are kept.
- **Libraries only from Windows:** nvoxide loads system libraries only from Windows' own folder, so a file planted next to it in a download folder does not get administrator rights.
- **Value lists:** a click anywhere in the value of the selected setting opens the list of values, not only on the arrow; typing a value still works. While the list is open, the mouse wheel moves the highlighted entry wherever the pointer is, and a click anywhere takes it; Esc cancels. Small movements of the mouse do not change it.
- **Adding applications:** after choosing a program, you decide whether the profile applies to its file name in any folder or only to this one file. The button in the title bar is grayed out for the global profile, which applies to all programs.
- **Scroll bars:** always visible, wide enough to grab and beside the entries instead of on top of them. Lists are no longer shaded at the top and bottom.
- **Description box:** a click on its title collapses it, and nvoxide remembers that.

### Changed

- **Single file:** `nvoxide.exe` needs no .NET or other runtime. The setting catalogs are built in; a `CustomSettingNames.xml` or `Reference.xml` next to the executable still replaces them.
- **Much faster driver access:** the driver's profile database is loaded once for consecutive operations instead of every time. On a PC with 8,000 profiles, opening a profile takes less than a millisecond instead of 140, and exporting all customized profiles about a second instead of many minutes.
- **Quick start:** on the same PC, the settings are on screen about a quarter of a second after the start. The driver is opened while the window is being created.
- **`nvapi64.dll` only from the Windows folder:** a file of that name next to the program is not loaded.
- **CPU rendering:** the window is drawn without the graphics driver, and its text follows the Windows ClearType settings. Scrolling follows the refresh rate of the monitor and uses several CPU cores in large windows, and every picture is shown as a whole. `-useSoftwareRendering` is accepted and has no effect.
- **Built without Visual Studio:** the build needs only Rust and Python, neither the .NET SDK nor Microsoft's compiler, linker or Windows SDK.
- **Own settings folder:** settings are kept in `%LOCALAPPDATA%\nvoxide`. The original's `settings.xml` is copied over on the first start and never changed. Favorite profiles are stored next to it in `nvoxide.xml`.
- **`.nip` files keep opening in the original:** if Nvidia Profile Inspector is registered for them, nvoxide leaves that unchanged.
- **`-silent` imports with an open window:** they are handed to the open window, which asks for confirmation.

### Removed

- **Automatic updates:** nvoxide does not download or install updates. It asks GitHub at the start whether there is a newer version and then colors the About button; this can be switched off in About.
- **Splash screen and window backdrops:** their values in `settings.xml` are kept for the original.
