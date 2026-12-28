<!--
SPDX-License-Identifier: MIT
Copyright (c) 2026 aufkrawall
-->

# Release procedure

Releases are built on the maintainer's PC, not by GitHub. `build.py` keeps local paths and the user name out
of the files. Pushing, tagging and publishing need the maintainer's explicit approval.

## Prepare

1. `cargo audit` (install it with `cargo install cargo-audit`): replace vulnerable and yanked versions with
   `cargo update -p <crate>`.
2. Set `version` in `Cargo.toml` and run `cargo check`, which also updates `Cargo.lock`. Versions have the form
   `major.minor.patch`; the update check ignores tags with anything else in them.
3. In `CHANGELOG.md`, rename `## Unreleased` to `## <version> - <date>`.
4. Retake `docs/screenshots/main.png` if the interface has changed visibly. Use `-mock`, so the picture shows no
   games or profiles of the PC.
5. Run the checks from `AGENTS.md` and, on a PC with an NVIDIA driver,
   `cargo test live_driver -- --ignored`, best also as administrator. It saves nothing in the driver.
6. Commit with the checks from [secret-leak-prevention.md](secret-leak-prevention.md).

## Build and test

The working tree must be clean, so that the files match the tagged commit.

```sh
python3 build.py --zip --installer --locked
python3 tools/check_installer.py
```

This creates the setup, the portable zip and a `.sha256` file for each. `build.py` stops if a packaged file
contains the home, project or Cargo folder, or a path with the user name. Never upload an executable
from `cargo build`: it contains such paths.

Then install the setup once by hand and start the installed program. The automatic test covers neither the
request for administrator rights nor the window.

## Publish

1. Scan the commits that will be pushed, for example with
   `gitleaks git --redact --log-opts="origin/main..HEAD" .`, and push `main`.
2. Save the section of the version from `CHANGELOG.md` as a file outside the repository and create a draft. The
   tag `v<version>` is created when the draft is published.

   ```sh
   gh release create v<version> --draft --target <commit> --title "nvoxide <version>" --notes-file <file> \
     nvoxide-<version>-windows-x64-setup.exe nvoxide-<version>-windows-x64-setup.exe.sha256 \
     nvoxide-<version>-windows-x64-portable.zip nvoxide-<version>-windows-x64-portable.zip.sha256
   ```

3. Check the text and the files of the draft, then publish it: `gh release edit v<version> --draft=false`.
4. Download the files from the public page and compare their SHA-256 with the local ones. Older versions of
   nvoxide now report the new one in About.

A published version is never replaced: fix problems with a new version.

## Only for the first release

- Make the repository public before publishing the release, because the update check has no access to a private
  one.
- Set the description and the topics, and enable private vulnerability reporting, which `CONTRIBUTING.md`
  mentions.
