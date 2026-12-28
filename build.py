#!/usr/bin/env python3
"""Single entry-point builder for nvoxide, a Rust rewrite of Nvidia Profile Inspector.

Cargo/rustc is the build system. On Windows it uses Rust's LLVM toolchain, which brings its
own linker and libraries: no Visual Studio, Windows SDK or .NET is needed. The setup is the
program itself with the documents appended (`src/setup.rs`).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tomllib
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parent
ASSETS = ROOT / "assets"
DIST = ROOT / "dist"
UPSTREAM_COMMIT = "98b37491d3fcf3352fb7c084af11a618a3640f67"
UPSTREAM_RAW = f"https://raw.githubusercontent.com/Orbmu2k/nvidiaProfileInspector/{UPSTREAM_COMMIT}/nvidiaProfileInspector"
RESOURCE_URLS = {
    "CustomSettingNames.xml": f"{UPSTREAM_RAW}/CustomSettingNames.xml",
    "Reference.xml": f"{UPSTREAM_RAW}/Reference.xml",
}
# These files are compiled into the executable and decide setting names, groups,
# descriptions and defaults, so a silent substitution would change application
# behaviour. The URLs above address an immutable commit, which makes the content
# — and therefore these digests — stable. Update them together with
# UPSTREAM_COMMIT, never on their own.
RESOURCE_SHA256 = {
    "CustomSettingNames.xml": "2854c8e73ee763e73475970146b1f80e30e1a02692ab4db85dcdca2b78f8ccc0",
    "Reference.xml": "c8140edf4438bce5c59ba6ba8f03f3de3ab35bf2dc75ba8f69d2627177022fdf",
}

# Unmodified catalogs that earlier builds copied into dist/.
PACKAGED_CATALOG_SHA256 = {
    "CustomSettingNames.xml": {
        "076e7798c439856de6b93a6d4f14330f985db83f77bc84bd5fbb1165ccb27a20",
        RESOURCE_SHA256["CustomSettingNames.xml"],
    },
    "Reference.xml": {RESOURCE_SHA256["Reference.xml"]},
}


# Rust with the LLVM linker and MinGW-w64's libraries instead of Microsoft's.
WINDOWS_TOOLCHAIN = "stable-x86_64-pc-windows-gnullvm"
# Old versions of the dependencies stay in the build folder until it is cleaned.
LARGE_BUILD_FOLDER = 2 * 1024**3


def default_toolchain() -> str | None:
    if os.name != "nt":
        return None
    listed = subprocess.run(["rustup", "toolchain", "list"], capture_output=True, text=True)
    if WINDOWS_TOOLCHAIN in listed.stdout:
        return WINDOWS_TOOLCHAIN
    raise SystemExit(
        f"error: the Rust toolchain {WINDOWS_TOOLCHAIN} is not installed. Install it with\n"
        f"  rustup toolchain install {WINDOWS_TOOLCHAIN} --profile minimal --force-non-host\n"
        "or choose another one with --toolchain."
    )


def warn_about_build_folder() -> None:
    size = sum(path.stat().st_size for path in (ROOT / "target").rglob("*") if path.is_file())
    if size > LARGE_BUILD_FOLDER:
        print(f"note: target/ has {size / 1024**3:.1f} GB; `cargo clean` removes old build files")


def run(cmd: list[str], *, env: dict[str, str] | None = None) -> None:
    print("+", " ".join(str(part) for part in cmd), flush=True)
    subprocess.run([str(part) for part in cmd], cwd=ROOT, check=True, env=env)


def find_cargo() -> tuple[Path, Path]:
    """Locate cargo without relying on an up-to-date shell PATH."""
    names = ("cargo.exe", "cargo") if os.name == "nt" else ("cargo", "cargo.exe")

    def usable(path: Path) -> bool:
        # Rustup proxies share one binary; a plain "cargo" must behave as cargo.
        try:
            probe = subprocess.run(
                [str(path), "--version"], capture_output=True, text=True, timeout=20,
            )
        except (OSError, subprocess.TimeoutExpired):
            return False
        return probe.returncode == 0 and probe.stdout.strip().startswith("cargo ")

    for name in names:
        found = shutil.which(name)
        if found:
            resolved = Path(found).resolve()
            if usable(resolved):
                return resolved, resolved.parent
    # rustup installs into %USERPROFILE%\.cargo\bin; terminals opened before an
    # installation or with a trimmed PATH may not contain it.
    fallback_dir = Path(os.environ.get("USERPROFILE", str(Path.home()))) / ".cargo" / "bin"
    for name in names:
        candidate = fallback_dir / name
        if candidate.is_file() and usable(candidate):
            return candidate, fallback_dir
    raise SystemExit(
        "error: cargo not found.\n"
        "Install Rust via https://rustup.rs, then reopen your terminal or make\n"
        f"sure {fallback_dir} exists and is on PATH."
    )


def verify_digest(path: Path) -> str:
    """Returns the file's sha256, raising when it does not match the pin."""
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    expected = RESOURCE_SHA256.get(path.name)
    if expected and digest != expected:
        raise SystemExit(
            "\n".join(
                [
                    f"error: {path.name} does not match its pinned checksum.",
                    f"  expected sha256 {expected}",
                    f"  actual   sha256 {digest}",
                    "This file is embedded into the executable. Delete it and re-run to",
                    "refetch; if UPSTREAM_COMMIT was changed on purpose, update",
                    "RESOURCE_SHA256 to match.",
                ]
            )
        )
    return digest


def download(url: str, target: Path, *, force: bool) -> None:
    if target.exists() and not force:
        # Still verify: a stale or tampered asset must not slip into the binary.
        verify_digest(target)
        return
    target.parent.mkdir(parents=True, exist_ok=True)
    tmp = target.with_suffix(target.suffix + ".tmp")
    print(f"fetch {url}", flush=True)
    req = urllib.request.Request(url, headers={"User-Agent": "nvoxide-build"})
    try:
        with urllib.request.urlopen(req, timeout=45) as response, tmp.open("wb") as out:
            shutil.copyfileobj(response, out)
        if tmp.stat().st_size < 128:
            raise RuntimeError(f"downloaded resource is unexpectedly small: {target.name}")
        # Check before publishing the file, so a mismatch never leaves a bad
        # asset behind for the next (possibly --offline) build to pick up.
        digest = verify_digest(tmp)
        tmp.replace(target)
    finally:
        tmp.unlink(missing_ok=True)
    print(f"  {target.name}: {target.stat().st_size:,} bytes sha256={digest}")


def fetch_resources(force: bool) -> None:
    for name, url in RESOURCE_URLS.items():
        download(url, ASSETS / name, force=force)


def verify_offline_resources() -> None:
    """`--offline` still must not embed an unverified catalog."""
    for name in RESOURCE_URLS:
        path = ASSETS / name
        if path.exists():
            verify_digest(path)


def cargo_home(env: dict[str, str]) -> Path:
    return Path(env.get("CARGO_HOME") or Path.home() / ".cargo").resolve()


def remap_flags(env: dict[str, str]) -> list[str]:
    """Keeps local directories, and with them the user name, out of the binary."""
    return [
        f"--remap-path-prefix={cargo_home(env)}=cargo",
        f"--remap-path-prefix={ROOT}=nvoxide",
    ]


def host_triple(cargo_bin: Path, toolchain: str | None, env: dict[str, str]) -> str:
    cmd = [str(cargo_bin)] + ([f"+{toolchain}"] if toolchain else []) + ["-vV"]
    output = subprocess.run(cmd, capture_output=True, text=True, check=True, env=env).stdout
    for line in output.splitlines():
        if line.startswith("host: "):
            return line.removeprefix("host: ").strip()
    raise SystemExit("error: cargo did not report its host target")


def check_no_local_paths(path: Path) -> None:
    """Refuses to package a file that contains folders or the user name of the builder."""
    data = path.read_bytes().lower()
    user = Path.home().name
    private = {
        "the path of your home directory": str(Path.home()),
        "the path of this project": str(ROOT),
        "the path of your Cargo directory": str(cargo_home(os.environ.copy())),
        "a path with your user name": f"\\{user}\\",
    }
    for what, text in private.items():
        text = text.lower()
        for form in {text, text.replace("\\", "/"), text.replace("\\", "\\\\")}:
            if form.encode() in data or form.encode("utf-16-le") in data:
                raise SystemExit(
                    f"error: {path.name} contains {what}.\n"
                    "Unset RUSTFLAGS if it is set: it overrides the path remapping of this script."
                )


def write_checksum(path: Path) -> None:
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    target = path.with_name(path.name + ".sha256")
    target.write_text(f"{digest}  {path.name}\n", encoding="utf-8", newline="\n")
    print(f"wrote {path}\n  sha256 {digest}")


def cargo(args: argparse.Namespace) -> Path | None:
    cargo_bin, cargo_dir = find_cargo()

    env = os.environ.copy()
    # Make sibling tools (clippy-driver, gcc for GNU targets, ...) resolvable too.
    env["PATH"] = str(cargo_dir) + os.pathsep + env.get("PATH", "")

    cmd = [cargo_bin]
    if args.toolchain:
        cmd.append(f"+{args.toolchain}")
    cmd += ["build" if not args.check else "check"]
    if args.release:
        cmd.append("--release")
    if args.target:
        cmd += ["--target", args.target]
    if args.locked:
        cmd.append("--locked")
    # Passed as --config and not as RUSTFLAGS: that variable would replace the
    # flags in .cargo/config.toml (the static C runtime) instead of adding to them.
    rustflags = remap_flags(env)
    if args.native_cpu and not args.target:
        rustflags.append("-Ctarget-cpu=native")
    triple = args.target or host_triple(cargo_bin, args.toolchain, env)
    quoted = ", ".join(f"'{flag}'" for flag in rustflags)
    cmd += ["--config", f"target.{triple}.rustflags=[{quoted}]"]
    run(cmd, env=env)

    if args.check:
        return None
    profile = "release" if args.release else "debug"
    base = ROOT / "target"
    if args.target:
        base /= args.target
    is_windows = ("windows" in args.target) if args.target else sys.platform.startswith("win")
    exe = base / profile / ("nvoxide.exe" if is_windows else "nvoxide")
    if not exe.exists():
        # The common case is Windows host without an explicit target.
        candidate = base / profile / "nvoxide.exe"
        if candidate.exists():
            exe = candidate
    return exe


# Licences that an MIT-licensed program may include. A dependency that offers none of
# them stops the packaging.
ACCEPTED_LICENSES = {
    "0BSD", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "BSL-1.0", "ISC", "MIT",
    "OFL-1.1", "Ubuntu-font-1.0", "Unicode-3.0", "Unlicense", "Zlib",
}
LICENSES_NAME = "THIRD-PARTY-LICENSES.txt"
LICENSE_FILE_PREFIXES = ("licen", "copying", "notice", "unlicen")


def license_accepted(expression: str) -> bool:
    """Every part joined by AND must offer an accepted licence."""
    return all(
        any(name.strip(" ()") in ACCEPTED_LICENSES for name in part.replace("/", " OR ").split(" OR "))
        for part in expression.split(" AND ")
    )


def linked_packages(args: argparse.Namespace) -> list[dict]:
    """The packages compiled into the executable, without build tools and tests."""
    cargo_bin, _ = find_cargo()
    triple = args.target or host_triple(cargo_bin, args.toolchain, os.environ.copy())
    cmd = [str(cargo_bin)] + ([f"+{args.toolchain}"] if args.toolchain else [])
    cmd += ["metadata", "--format-version", "1", "--locked", "--filter-platform", triple]
    output = subprocess.run(cmd, cwd=ROOT, capture_output=True, check=True).stdout
    metadata = json.loads(output)
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    root = metadata["resolve"]["root"]
    seen, pending = {root}, [root]
    while pending:
        for dependency in nodes[pending.pop()]["deps"]:
            linked = any(kind["kind"] is None for kind in dependency["dep_kinds"])
            if linked and dependency["pkg"] not in seen:
                seen.add(dependency["pkg"])
                pending.append(dependency["pkg"])
    found = [packages[package] for package in seen - {root}]
    return sorted(found, key=lambda package: (package["name"], package["version"]))


def license_files(package: dict) -> list[Path]:
    """Licence files of a package, or of the repository it is a part of."""
    folder = Path(package["manifest_path"]).parent
    fonts = sorted((folder / "fonts").glob("*.txt"))
    for candidate in (folder, folder.parent, folder.parent.parent):
        files = sorted(
            path
            for path in candidate.iterdir()
            if path.is_file() and path.name.lower().startswith(LICENSE_FILE_PREFIXES)
        )
        if files or not (package["source"] or "").startswith("git+"):
            return files + fonts
    return fonts


def rust_license(args: argparse.Namespace) -> str:
    """The Apache licence of the standard library, which comes with the toolchain."""
    cmd = ["rustc"] + ([f"+{args.toolchain}"] if args.toolchain else []) + ["--print", "sysroot"]
    sysroot = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout.strip()
    path = Path(sysroot) / "share/doc/rust/licenses/Apache-2.0.txt"
    if not path.is_file():
        raise SystemExit(f"error: {path} is missing; install the rust-docs component of the toolchain")
    return path.read_text(encoding="utf-8").replace("\r\n", "\n").strip()


def write_licenses(target: Path, args: argparse.Namespace) -> None:
    """Collects the notices that the licences of the dependencies ask to be passed on."""
    texts: dict[str, list[str]] = {}
    lines = ["Software included in nvoxide", "", "Package, version, licence, source:", ""]
    refused = []
    for package in linked_packages(args):
        label = f"{package['name']} {package['version']}"
        expression = package["license"] or "unknown"
        if not license_accepted(expression):
            refused.append(f"{label}: {expression}")
        lines.append(f"- {label}, {expression}, {package['repository'] or 'crates.io'}")
        for path in license_files(package):
            text = path.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()
            texts.setdefault(text, []).append(f"{label} ({path.name})")
    if refused:
        raise SystemExit("error: licences to review before publishing:\n  " + "\n  ".join(refused))
    if "gnullvm" in (args.target or args.toolchain or ""):
        lines.append("- MinGW-w64 runtime, see below, https://www.mingw-w64.org")
        lines.append("- LLVM libunwind, Apache-2.0 WITH LLVM-exception, https://llvm.org")
        runtime = (ROOT / "licenses/MinGW-w64-runtime.txt").read_text(encoding="utf-8").strip()
        texts.setdefault(runtime, []).append("MinGW-w64 runtime")
    lines.append("- Rust standard library, MIT OR Apache-2.0, https://github.com/rust-lang/rust")
    texts.setdefault(rust_license(args), []).append("Rust standard library, Copyright (c) The Rust Project Contributors")
    for text, users in texts.items():
        lines += ["", "=" * 80, *users, "=" * 80, "", text]
    target.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")


def write_setup(target: Path, exe: Path, documents: list[Path]) -> None:
    """The program, the documents, their sizes and a mark; `src/setup.rs` reads it."""
    contents = [path.read_bytes() for path in (exe, *documents)]
    sizes = struct.pack(f"<{len(contents)}Q", *map(len, contents))
    target.write_bytes(b"".join(contents) + sizes + b"nvoxide setup 01")


def package(exe: Path, args: argparse.Namespace) -> None:
    if not exe.exists():
        raise FileNotFoundError(f"built executable not found: {exe}")
    DIST.mkdir(parents=True, exist_ok=True)
    out_exe = DIST / exe.name
    shutil.copy2(exe, out_exe)
    # The catalogs are embedded in the executable. A loose copy next to it would
    # override the embedded one and go stale on the next update, so remove the
    # copies that earlier builds placed here, but never a file the user edited.
    for name, digests in PACKAGED_CATALOG_SHA256.items():
        stale = DIST / name
        if not stale.is_file():
            continue
        if hashlib.sha256(stale.read_bytes()).hexdigest() in digests:
            stale.unlink()
        else:
            print(f"warning: {stale} is customized and overrides the embedded catalog")
    documents = ("README.md", "LICENSE", "THIRD-PARTY-NOTICES.md")
    for name in documents:
        shutil.copy2(ROOT / name, DIST / name)
    write_licenses(DIST / LICENSES_NAME, args)
    names = (exe.name, *documents, LICENSES_NAME)
    for name in names:
        check_no_local_paths(DIST / name)
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    version = manifest["package"]["version"]
    if args.zip:
        zip_path = ROOT / f"nvoxide-{version}-windows-x64-portable.zip"
        with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
            # Only what is packaged above: dist/ may also hold a settings.xml or
            # a customized catalog from running the application there.
            for name in names:
                zf.write(DIST / name, name)
        write_checksum(zip_path)
    if args.installer:
        setup_path = ROOT / f"nvoxide-{version}-windows-x64-setup.exe"
        write_setup(setup_path, out_exe, [DIST / name for name in names[1:]])
        write_checksum(setup_path)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--debug", dest="release", action="store_false", help="build debug instead of release")
    parser.set_defaults(release=True)
    parser.add_argument("--check", action="store_true", help="cargo check only")
    parser.add_argument("--target", help="Rust target triple, e.g. x86_64-pc-windows-gnu")
    parser.add_argument("--toolchain", help=f"rustup toolchain name; on Windows {WINDOWS_TOOLCHAIN} by default")
    parser.add_argument("--locked", action="store_true", help="pass --locked to Cargo")
    parser.add_argument("--offline", action="store_true", help="do not download upstream metadata")
    parser.add_argument("--refresh-metadata", action="store_true", help="redownload pinned metadata")
    parser.add_argument("--native-cpu", action="store_true", help="enable -C target-cpu=native for a host-only build")
    parser.add_argument("--no-package", action="store_true")
    parser.add_argument("--zip", action="store_true", help="also produce the portable release zip")
    parser.add_argument("--installer", action="store_true", help="also produce the setup program for Windows")
    args = parser.parse_args()

    if not args.toolchain and not args.target:
        args.toolchain = default_toolchain()
    if args.offline:
        verify_offline_resources()
    else:
        fetch_resources(force=args.refresh_metadata)
    exe = cargo(args)
    if exe is not None and not args.no_package:
        package(exe, args)
    warn_about_build_folder()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
