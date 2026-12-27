#!/usr/bin/env python3
"""Runs the built setup in its `-mock` mode: install, update, remove.

That mode uses a temporary folder and a registry key of the user, so it needs no
administrator rights and does not touch an installed nvoxide. Run `python3 build.py --zip
--installer` first.
"""

from __future__ import annotations

import subprocess
import tempfile
import winreg
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MOCK = Path(tempfile.gettempdir()) / "nvoxide-mock-setup"
FOLDER = MOCK / "Program Files/nvoxide"
KEY = r"Software\nvoxide-mock-setup"


def newest(pattern: str) -> Path:
    return max(ROOT.glob(pattern), key=lambda path: path.stat().st_mtime)


def check(what: str, passed: bool) -> None:
    print("ok" if passed else "FAILED", what)
    if not passed:
        raise SystemExit(1)


def registered() -> dict[str, object]:
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, KEY) as key:
            return {name: value for name, value, _ in (winreg.EnumValue(key, i) for i in range(winreg.QueryInfoKey(key)[1]))}
    except FileNotFoundError:
        return {}


def run(command: str) -> int:
    return subprocess.run(command, timeout=30).returncode


def shortcuts() -> set[str]:
    return {path.parent.name for path in MOCK.glob("*/nvoxide.lnk")}


def main() -> None:
    setup = newest("nvoxide-*-setup.exe")
    with zipfile.ZipFile(newest("nvoxide-*-portable.zip")) as archive:
        portable = {name: archive.read(name) for name in archive.namelist()}
    check("no earlier test is left", not MOCK.exists() and not registered())

    check("install", run(f'"{setup}" /S -mock') == 0)
    installed = {path.name: path.read_bytes() for path in FOLDER.iterdir()}
    check("installed files are those of the portable package", installed == portable)
    check("entry in the list of apps", registered().get("DisplayVersion") in setup.name)
    check("shortcut only in the Start menu", shortcuts() == {"Start menu"})

    check("update", run(f'"{setup}" /S -mock -desktop -noStartMenu') == 0)
    check("changed shortcuts", shortcuts() == {"Desktop"})
    check("update again", run(f'"{setup}" /S -mock') == 0)
    check("kept shortcuts", shortcuts() == {"Desktop"})
    check("unknown argument is refused", run(f'"{setup}" /S -mock -instal') != 0)

    check("remove", run(str(registered()["QuietUninstallString"])) == 0)
    check("nothing left", not FOLDER.exists() and not shortcuts() and not registered())
    # The running uninstaller moves itself away. Deleting it at the next restart needs
    # administrator rights, which this test does not have.
    for path in sorted(MOCK.rglob("*"), reverse=True):
        path.unlink() if path.is_file() else path.rmdir()
    MOCK.rmdir()


if __name__ == "__main__":
    main()
