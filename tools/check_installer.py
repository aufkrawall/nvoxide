"""Tries the installer: unpacks the release package, then installs, upgrades and removes
a test package.

The test package installs for the current user only, into a temporary folder, and needs no
administrator rights. An installed nvoxide is not touched. Run `python3 build.py --installer`
first.
"""
from __future__ import annotations

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import winreg

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from tools.make_installer import write_msi  # noqa: E402

FILES = ("nvoxide.exe", "README.md", "LICENSE", "THIRD-PARTY-NOTICES.md", "THIRD-PARTY-LICENSES.txt")
NAME = "nvoxide installer test"
SHORTCUT = Path(os.environ["APPDATA"]) / "Microsoft/Windows/Start Menu/Programs" / f"{NAME}.lnk"
UNINSTALL = r"Software\Microsoft\Windows\CurrentVersion\Uninstall"


def msiexec(*arguments: object) -> int:
    command = ["msiexec", *map(str, arguments), "/qn", "/norestart"]
    return subprocess.run(command, timeout=120).returncode


def listed_versions() -> list[str]:
    """Versions of the test package in the list of installed apps."""
    versions = []
    for hive in (winreg.HKEY_CURRENT_USER, winreg.HKEY_LOCAL_MACHINE):
        with winreg.OpenKey(hive, UNINSTALL) as key:
            for index in range(winreg.QueryInfoKey(key)[0]):
                with winreg.OpenKey(key, winreg.EnumKey(key, index)) as entry:
                    try:
                        if winreg.QueryValueEx(entry, "DisplayName")[0] == NAME:
                            versions.append(winreg.QueryValueEx(entry, "DisplayVersion")[0])
                    except FileNotFoundError:
                        continue
    return versions


def expect(step: str, actual: object, expected: object) -> None:
    if actual != expected:
        raise SystemExit(f"FAILED {step}: {actual!r} instead of {expected!r}")
    print(f"ok {step}")


def main() -> None:
    dist = ROOT / "dist"
    release = max(ROOT.glob("nvoxide-*.msi"), key=lambda path: path.stat().st_mtime)
    expect("nothing installed before", (listed_versions(), SHORTCUT.exists()), ([], False))
    with tempfile.TemporaryDirectory() as temporary:
        folder = Path(temporary).resolve()
        expect("unpack release", msiexec("/a", release, f"TARGETDIR={folder / 'unpacked'}"), 0)
        unpacked = {path.name: path.read_bytes() for path in (folder / "unpacked/nvoxide").iterdir()}
        expect("unpacked files", unpacked, {name: (dist / name).read_bytes() for name in FILES})

        packages = {}
        for version in ("0.1.0", "0.2.0"):
            packages[version] = folder / f"{version}.msi"
            sources = [dist / name for name in FILES]
            write_msi(packages[version], version, sources, ROOT / "assets/nvoxide.ico", test_name=NAME)
        installed = folder / "installed"

        def state() -> tuple:
            files = {path.name for path in installed.iterdir()} if installed.exists() else set()
            return files, SHORTCUT.exists(), listed_versions()

        try:
            for step, version in (("install", "0.1.0"), ("upgrade", "0.2.0")):
                expect(step, msiexec("/i", packages[version], f"INSTALLDIR={installed}"), 0)
                expect(f"{step} result", state(), (set(FILES), True, [version]))
            refused = msiexec("/i", packages["0.1.0"], f"INSTALLDIR={installed}")
            expect("downgrade refused", refused, 1603)
            expect("downgrade result", state(), (set(FILES), True, ["0.2.0"]))
        finally:
            for version in listed_versions():
                removed = msiexec("/x", packages[version])
                print(f"removed {version}: {removed}")
        expect("nothing left", state(), (set(), False, []))


if __name__ == "__main__":
    main()
