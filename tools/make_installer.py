"""Writes the Windows Installer package (.msi) of nvoxide.

Uses only what Windows ships: `makecab` and `msi.dll`. The package installs for all
users into Program Files, because nvoxide runs elevated and its executable must not be
replaceable by programs without administrator rights.
"""
from __future__ import annotations

import ctypes
from ctypes import wintypes
import hashlib
from pathlib import Path
import subprocess
import tempfile
import uuid

# Identifies nvoxide across versions, so a newer package replaces the installed one.
# Never change it.
UPGRADE_CODE = "{6F0B3C0A-5D0E-4E59-9C1B-7B1D5F0E2A64}"
PROJECT_URL = "https://github.com/aufkrawall/nvoxide"

# https://learn.microsoft.com/windows/win32/msi/database-tables
SCHEMA = {
    "Property": "`Property` CHAR(72) NOT NULL, `Value` LONGCHAR NOT NULL LOCALIZABLE PRIMARY KEY `Property`",
    "Directory": "`Directory` CHAR(72) NOT NULL, `Directory_Parent` CHAR(72), `DefaultDir` CHAR(255) NOT NULL LOCALIZABLE PRIMARY KEY `Directory`",
    "Component": "`Component` CHAR(72) NOT NULL, `ComponentId` CHAR(38), `Directory_` CHAR(72) NOT NULL, `Attributes` SHORT NOT NULL, `Condition` CHAR(255), `KeyPath` CHAR(72) PRIMARY KEY `Component`",
    "Feature": "`Feature` CHAR(38) NOT NULL, `Feature_Parent` CHAR(38), `Title` CHAR(64) LOCALIZABLE, `Description` CHAR(255) LOCALIZABLE, `Display` SHORT, `Level` SHORT NOT NULL, `Directory_` CHAR(72), `Attributes` SHORT NOT NULL PRIMARY KEY `Feature`",
    "FeatureComponents": "`Feature_` CHAR(38) NOT NULL, `Component_` CHAR(72) NOT NULL PRIMARY KEY `Feature_`, `Component_`",
    "File": "`File` CHAR(72) NOT NULL, `Component_` CHAR(72) NOT NULL, `FileName` CHAR(255) NOT NULL LOCALIZABLE, `FileSize` LONG NOT NULL, `Version` CHAR(72), `Language` CHAR(20), `Attributes` SHORT, `Sequence` LONG NOT NULL PRIMARY KEY `File`",
    "Media": "`DiskId` SHORT NOT NULL, `LastSequence` LONG NOT NULL, `DiskPrompt` CHAR(64) LOCALIZABLE, `Cabinet` CHAR(255), `VolumeLabel` CHAR(32), `Source` CHAR(72) PRIMARY KEY `DiskId`",
    "Icon": "`Name` CHAR(72) NOT NULL, `Data` OBJECT NOT NULL PRIMARY KEY `Name`",
    "Shortcut": "`Shortcut` CHAR(72) NOT NULL, `Directory_` CHAR(72) NOT NULL, `Name` CHAR(128) NOT NULL LOCALIZABLE, `Component_` CHAR(72) NOT NULL, `Target` CHAR(72) NOT NULL, `Arguments` CHAR(255), `Description` CHAR(255) LOCALIZABLE, `Hotkey` SHORT, `Icon_` CHAR(72), `IconIndex` SHORT, `ShowCmd` SHORT, `WkDir` CHAR(72) PRIMARY KEY `Shortcut`",
    "Upgrade": "`UpgradeCode` CHAR(38) NOT NULL, `VersionMin` CHAR(20), `VersionMax` CHAR(20), `Language` CHAR(255), `Attributes` LONG NOT NULL, `Remove` CHAR(255), `ActionProperty` CHAR(72) NOT NULL PRIMARY KEY `UpgradeCode`, `VersionMin`, `VersionMax`, `Language`, `Attributes`",
    "LaunchCondition": "`Condition` CHAR(255) NOT NULL, `Description` CHAR(255) NOT NULL LOCALIZABLE PRIMARY KEY `Condition`",
    "CustomAction": "`Action` CHAR(72) NOT NULL, `Type` SHORT NOT NULL, `Source` CHAR(72), `Target` CHAR(255) PRIMARY KEY `Action`",
}
SEQUENCE = "`Action` CHAR(72) NOT NULL, `Condition` CHAR(255), `Sequence` SHORT PRIMARY KEY `Action`"

COSTING = [("CostInitialize", None, 800), ("FileCost", None, 900), ("CostFinalize", None, 1000)]
CHECKS = [
    ("FindRelatedProducts", None, 25),
    ("RefuseDowngrade", "NEWERVERSION", 30),
    ("LaunchConditions", None, 100),
    ("ValidateProductID", None, 700),
]
SEQUENCES = {
    "InstallUISequence": [*CHECKS, *COSTING, ("ExecuteAction", None, 1300)],
    "InstallExecuteSequence": [
        *CHECKS,
        *COSTING,
        ("SetInstallLocation", None, 1010),
        ("InstallValidate", None, 1400),
        ("RemoveExistingProducts", None, 1450),
        ("InstallInitialize", None, 1500),
        ("ProcessComponents", None, 1600),
        ("UnpublishFeatures", None, 1800),
        ("UnregisterFileType", 'REMOVE="ALL" AND NOT UPGRADINGPRODUCTCODE', 1900),
        ("RemoveShortcuts", None, 3200),
        ("RemoveFiles", None, 3500),
        ("InstallFiles", None, 4000),
        ("CreateShortcuts", None, 4500),
        ("RegisterUser", None, 6000),
        ("RegisterProduct", None, 6100),
        ("PublishFeatures", None, 6300),
        ("PublishProduct", None, 6400),
        ("InstallFinalize", None, 6600),
    ],
    "AdminUISequence": [*COSTING, ("ExecuteAction", None, 1300)],
    "AdminExecuteSequence": [
        *COSTING,
        ("InstallValidate", None, 1400),
        ("InstallInitialize", None, 1500),
        ("InstallAdminPackage", None, 3900),
        ("InstallFiles", None, 4000),
        ("InstallFinalize", None, 6600),
    ],
}


class Database:
    """The few functions of msi.dll that writing a package needs."""

    CREATE = 3
    MODIFY_INSERT = 1

    def __init__(self, path: Path) -> None:
        self.msi = ctypes.WinDLL("msi")
        handle = wintypes.ULONG
        for name, arguments in {
            "MsiOpenDatabaseW": [wintypes.LPCWSTR, ctypes.c_void_p, ctypes.POINTER(handle)],
            "MsiDatabaseOpenViewW": [handle, wintypes.LPCWSTR, ctypes.POINTER(handle)],
            "MsiViewExecute": [handle, handle],
            "MsiViewModify": [handle, ctypes.c_int, handle],
            "MsiRecordSetStringW": [handle, wintypes.UINT, wintypes.LPCWSTR],
            "MsiRecordSetInteger": [handle, wintypes.UINT, ctypes.c_int],
            "MsiRecordSetStreamW": [handle, wintypes.UINT, wintypes.LPCWSTR],
            "MsiGetSummaryInformationW": [handle, wintypes.LPCWSTR, wintypes.UINT, ctypes.POINTER(handle)],
            "MsiSummaryInfoSetPropertyW": [
                handle, wintypes.UINT, wintypes.UINT, ctypes.c_int, ctypes.c_void_p, wintypes.LPCWSTR,
            ],
            "MsiSummaryInfoPersist": [handle],
            "MsiDatabaseCommit": [handle],
            "MsiCloseHandle": [handle],
        }.items():
            function = getattr(self.msi, name)
            function.argtypes, function.restype = arguments, wintypes.UINT
        self.msi.MsiCreateRecord.argtypes = [wintypes.UINT]
        self.msi.MsiCreateRecord.restype = handle
        self.handle = handle()
        self.call("MsiOpenDatabaseW", str(path), self.CREATE, ctypes.byref(self.handle))

    def call(self, name: str, *arguments: object) -> None:
        status = getattr(self.msi, name)(*arguments)
        if status:
            raise SystemExit(f"error: {name} failed with code {status} for {arguments[1:]}")

    def execute(self, query: str, row: tuple | None = None) -> None:
        view = wintypes.ULONG()
        self.call("MsiDatabaseOpenViewW", self.handle, query, ctypes.byref(view))
        try:
            self.call("MsiViewExecute", view, 0)
            if row is not None:
                record = self.msi.MsiCreateRecord(len(row))
                for index, value in enumerate(row, 1):
                    if isinstance(value, Path):
                        self.call("MsiRecordSetStreamW", record, index, str(value))
                    elif isinstance(value, int):
                        self.call("MsiRecordSetInteger", record, index, value)
                    elif value is not None:
                        self.call("MsiRecordSetStringW", record, index, value)
                self.call("MsiViewModify", view, self.MODIFY_INSERT, record)
                self.msi.MsiCloseHandle(record)
        finally:
            self.msi.MsiCloseHandle(view)

    def table(self, name: str, columns: str, rows: list[tuple]) -> None:
        self.execute(f"CREATE TABLE `{name}` ({columns})")
        for row in rows:
            self.execute(f"SELECT * FROM `{name}`", row)

    def finish(self, summary: dict[int, str | int]) -> None:
        information = wintypes.ULONG()
        self.call("MsiGetSummaryInformationW", self.handle, None, len(summary), ctypes.byref(information))
        for key, value in summary.items():
            text = isinstance(value, str)
            kind = 30 if text else (2 if key == 1 else 3)
            self.call(
                "MsiSummaryInfoSetPropertyW",
                information, key, kind, 0 if text else value, None, value if text else None,
            )
        self.call("MsiSummaryInfoPersist", information)
        self.msi.MsiCloseHandle(information)
        self.call("MsiDatabaseCommit", self.handle)
        self.msi.MsiCloseHandle(self.handle)


def make_cabinet(files: list[Path], folder: Path) -> Path:
    directives = folder / "files.ddf"
    lines = [
        ".OPTION EXPLICIT",
        ".Set CabinetNameTemplate=nvoxide.cab",
        f'.Set DiskDirectoryTemplate="{folder}"',
        ".Set MaxDiskSize=0",
        ".Set Cabinet=on",
        ".Set Compress=on",
        ".Set CompressionType=LZX",
        ".Set CompressionMemory=21",
        f".Set RptFileName={folder / 'report.txt'}",
        f".Set InfFileName={folder / 'files.inf'}",
        *(f'"{path}" file{index}' for index, path in enumerate(files, 1)),
    ]
    directives.write_text("\n".join(lines) + "\n", encoding="mbcs")
    subprocess.run(["makecab", "/V0", "/F", str(directives)], check=True, stdout=subprocess.DEVNULL)
    return folder / "nvoxide.cab"


def short_name(index: int, path: Path) -> str:
    stem, suffix = path.stem.upper(), path.suffix.upper()
    if len(stem) <= 8 and stem.isalnum() and len(suffix) <= 4:
        return path.name
    return f"FILE~{index}{suffix[:4]}|{path.name}"


def write_msi(
    target: Path, version: str, files: list[Path], icon: Path, *, test_name: str | None = None
) -> None:
    """Packages `files`; the first one is the executable.

    `test_name` makes a package for the current user that needs no administrator rights
    and leaves an installed nvoxide alone. It is for trying the installer, not for release.
    """
    contents = hashlib.sha256()
    for path in files:
        contents.update(path.name.encode() + b"\0" + path.read_bytes())
    # The same contents give the same package; other contents never share an identity.
    identity = f"{test_name or 'nvoxide'} {version} {contents.hexdigest()}"
    product_code = "{" + str(uuid.uuid5(uuid.NAMESPACE_URL, identity)).upper() + "}"
    package_code = "{" + str(uuid.uuid5(uuid.NAMESPACE_URL, identity + " package")).upper() + "}"
    name = test_name or "nvoxide"
    upgrade_code = UPGRADE_CODE
    if test_name:
        upgrade_code = "{" + str(uuid.uuid5(uuid.NAMESPACE_URL, test_name)).upper() + "}"

    def component_id(path: Path) -> str:
        return "{" + str(uuid.uuid5(uuid.NAMESPACE_URL, f"{PROJECT_URL}#{upgrade_code}{path.name}")).upper() + "}"

    keys = [f"file{index}" for index in range(1, len(files) + 1)]
    components = [f"component{index}" for index in range(1, len(files) + 1)]
    properties = {
        "ProductName": name,
        "ProductVersion": version,
        "ProductCode": product_code,
        "ProductLanguage": "1033",
        "Manufacturer": "aufkrawall",
        "UpgradeCode": upgrade_code,
        "SecureCustomProperties": "OLDERVERSION;NEWERVERSION",
        # Without "a", files of the version being replaced could be counted as present.
        "REINSTALLMODE": "amus",
        "ARPNOMODIFY": "1",
        "ARPNOREPAIR": "1",
        "ARPPRODUCTICON": "nvoxide.ico",
        "ARPURLINFOABOUT": PROJECT_URL,
    }
    if not test_name:
        properties["ALLUSERS"] = "1"

    target.unlink(missing_ok=True)
    with tempfile.TemporaryDirectory() as temporary:
        cabinet = make_cabinet(files, Path(temporary))
        rows = {
            "Property": list(properties.items()),
            "Directory": [
                ("TARGETDIR", None, "SourceDir"),
                ("ProgramFiles64Folder", "TARGETDIR", "."),
                ("INSTALLDIR", "ProgramFiles64Folder", name if len(name) <= 8 else f"NVOXTEST|{name}"),
                ("ProgramMenuFolder", "TARGETDIR", "."),
            ],
            # 256: 64-bit component.
            "Component": [
                (component, component_id(path), "INSTALLDIR", 256, None, key)
                for component, path, key in zip(components, files, keys)
            ],
            "Feature": [("Main", None, name, None, 1, 1, "INSTALLDIR", 0)],
            "FeatureComponents": [("Main", component) for component in components],
            # 512: the file must be there for the program to work.
            "File": [
                (
                    key, component, short_name(index, path), path.stat().st_size,
                    f"{version}.0" if index == 1 else None, "1033" if index == 1 else None, 512, index,
                )
                for index, (key, component, path) in enumerate(zip(keys, components, files), 1)
            ],
            "Media": [(1, len(files), None, "#nvoxide.cab", None, None)],
            "Icon": [("nvoxide.ico", icon)],
            "Shortcut": [
                (
                    "StartMenu", "ProgramMenuFolder", name if len(name) <= 8 else f"NVOXTEST|{name}",
                    components[0], "[#file1]", None, "Edit the per-game settings of the NVIDIA driver",
                    None, None, None, None, "INSTALLDIR",
                )
            ],
            # 512: including this version. 2: only detect.
            "Upgrade": [
                (upgrade_code, None, version, None, 512, None, "OLDERVERSION"),
                (upgrade_code, version, None, None, 2, None, "NEWERVERSION"),
            ],
            "LaunchCondition": [("VersionNT64", "nvoxide needs a 64-bit version of Windows.")],
            "CustomAction": [
                ("RefuseDowngrade", 19, None, "A newer version of nvoxide is already installed."),
                ("SetInstallLocation", 51, "ARPINSTALLLOCATION", "[INSTALLDIR]"),
                # 18: an installed program. 64: its failure must not block the removal.
                ("UnregisterFileType", 18 + 64, "file1", "-unregisterFileType"),
            ],
        }
        database = Database(target)
        for table, columns in SCHEMA.items():
            database.table(table, columns, rows[table])
        for table, actions in SEQUENCES.items():
            database.table(table, SEQUENCE, actions)
        database.execute("SELECT `Name`, `Data` FROM `_Streams`", ("nvoxide.cab", cabinet))
        database.finish(
            {
                1: 1252,
                2: "Installation Database",
                3: name,
                4: "aufkrawall",
                5: "Installer",
                6: f"Installs {name} {version}",
                7: "x64;1033",
                9: package_code,
                14: 500,
                # 2: compressed. 8: needs no administrator rights.
                15: 2 + (8 if test_name else 0),
                18: "nvoxide build.py",
                19: 2,
            }
        )
