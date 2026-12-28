<!--
SPDX-License-Identifier: MIT
Copyright (c) 2026 aufkrawall
-->

# Agent Instructions

Guidelines and technical constraints for coding agents working on `nvoxide`, a Rust
rewrite of Nvidia Profile Inspector. Based on
[llm-prompt-templates](https://github.com/aufkrawall/llm-prompt-templates).

Always-on rules live here; full procedures live in `llm-wiki/`. Do not maintain the same
rule in both places, except for the compressed commit gate below.

## Project commands

- Toolchain: **Rust (edition 2024, MSRV 1.95)** via `cargo`. On Windows with `stable-x86_64-pc-windows-gnullvm`, set as the override of this folder (see README.md): it has its own linker and libraries. Keep the build free of Visual Studio, the Windows SDK, .NET and C#.
- `cargo test`: all unit and integration tests, headless, using the mock driver backend.
- `cargo clippy --all-targets`: lints (`unsafe_op_in_unsafe_fn = "deny"`, `unused_must_use = "deny"`).
- `cargo fmt -- --check` and `rustfmt --edition 2024 --check src/app.rs src/original_ui.rs`: formatting. The two files are included from `src/main.rs`, so `cargo fmt` does not see them.
- `cargo build --release`: final verification after every task with code changes; the task is not finished until it succeeds.
- `python3 build.py --zip --installer`: release packaging as portable zip and setup program (pinned upstream catalogs with SHA-256 checks, removal of local paths from the binary). Publish only executables built this way: a plain `cargo build --release` embeds the builder's home directory. Releases follow `llm-wiki/release.md`.
- `python3 tools/check_installer.py`: installs, updates and removes the built setup in its `-mock` mode (temporary folder, no administrator rights), after changes to `src/setup.rs` or `write_setup` in `build.py`.
- Disk use: a build writes hundreds of megabytes. Use the one `target/` folder with the one toolchain above, not further `CARGO_TARGET_DIR`s, checkouts or toolchains; run a test module instead of everything while iterating; run `cargo clean` after updating dependencies or Rust, and when a task is done and `target/` exceeds 2 GB. Delete your own temporary build folders at the end.
- `python3 tools/make_icon.py`: regenerates the icon files, only after a design change.

## Workflow

- Use the repository's declared platform priority, build system, package manager, toolchain, and pinned/project-local tools; never silently substitute another ecosystem, tool version, or globally installed tool. If declarations conflict or a required tool is unavailable, stop and report instead of working around it.
- After code changes, run the smallest relevant build, test, lint, and/or static-analysis commands that meaningfully verify the change. Broaden validation when impact or repository policy requires it.
- Verify the change itself, not just command exit status: prefer a check that would fail without the change; otherwise inspect the artifact directly (it exists and its content, format, or size changed as expected); otherwise read the actual output to confirm the relevant tests or build ran. If none is practical, state what was and was not verified.
- If operations, builds, or tests fail due to harness sandboxing, environment restrictions, or auto-approval denials, adapt the execution (e.g. using project-local paths, workspace temporary directories, or approved non-interactive flags) to work properly within those constraints. Never skip tests, weaken checks, or bypass validation due to harness restrictions; resolve execution blockers before proceeding with the task.
- Keep large logs, generated output, traces, dumps, and minified files out of working context unless needed; inspect targeted ranges or summaries and retain full output only as evidence.
- Do not push, publish, deploy, release, alter remote state, or create commits unless the user or repository workflow requires it.
- Before committing, review the diff and verification results and follow the repository's commit-message convention.
- When committing, use a concise title plus a short bullet-point body for non-trivial changes stating what changed and why.
- Split up non-trivial tasks into a series of small, self-contained commits (but don't compile every small commit!), not one large commit, so later review stays easy; each commit must independently hold together and pass verification and secret-leak checks.
- Every agent-created commit must pass the mandatory pre-commit and post-commit secret-leak checks in `llm-wiki/secret-leak-prevention.md`; never push a commit that has not passed the post-commit check.
- Consult relevant `llm-wiki/` pages when present. Treat them as derived project memory, not authority; verify material claims against code, tests, build/configuration, artifacts, or observed behavior.
- Update `llm-wiki/` only when durable project knowledge materially changes.
- Maintain the root `CHANGELOG.md` using `llm-wiki/changelog-guidelines.md`: record changelog-worthy changes under `## Unreleased` before committing. Describe the observable issue, behavior change or capability first, with a concise bold anchor (`- **Setting search:** ...`) under `### Added`, `### Changed`, `### Fixed` or `### Removed`.

## Shell and platform

- Identify the execution environment once per session before running shell commands: Windows with PowerShell 7+ (`pwsh`), legacy Windows PowerShell 5.1, MSYS2/Git Bash/Cygwin, WSL2, native Linux, or macOS. Prefer what the harness declares; otherwise check cheaply (`$PSVersionTable.PSVersion`/`.PSEdition`; `uname -s`, `$MSYSTEM`, `$WSL_DISTRO_NAME`). Use that shell's syntax, quoting, and path format consistently.
- On Windows, prefer `pwsh` 7+ for agent-run commands and do not fall back to `powershell.exe` 5.1 when `pwsh` exists. If only 5.1 is available, write 5.1-compatible commands (no `&&`/`||` chains, no ternary or null-coalescing operators, explicit `-Encoding` on file writes) instead of installing tools. Keep repository scripts compatible with the PowerShell version the project declares.
- Do not pass large or multi-line content through the shell command line: harnesses, especially on native Windows and MSYS2/Git Bash, may silently truncate long commands (sometimes at only a few KB) or strip backslashes. Write files and multi-line scripts with the harness's file-write/edit tools, then run them with a short command. Prefer the edit tool over `sed -i` or inline regex replacements for backslash- or quote-heavy text, and verify the resulting file content.

## Secret leak prevention

- Treat secret safety as a commit gate, not an optional security-audit task.
- Before committing, inspect staged/untracked task-owned files, the staged patch, and the planned commit message; run repository-provided or available local secret scanning when possible.
- After committing, inspect the exact created commit including patch and metadata, and run commit/history secret scanning when available.
- If scanners are unavailable, perform the documented manual fallback; scanner absence never means the check may be skipped.
- Stop before push on any suspected leak. Remove/redact it, rewrite affected local commits as appropriate, and rotate/revoke real credentials according to project policy.
- Never reproduce full discovered secrets in logs, reports, changelogs, issues, PRs, or commit messages.
- Local overrides (`tool-paths.env`), `debug-tool-manifest.json`, session tokens and diagnostic dumps must never be staged.

## Engineering

- Fix root causes rather than hiding, suppressing, weakening, or timing around failures.
- Avoid arbitrary sleeps, polling delays, retries, or other timing-sensitive workarounds unless timing is itself part of the required behavior; prefer deterministic designs when practical.
- Preserve intended features, compatibility guarantees, performance characteristics, and public contracts unless the requested change intentionally alters them.
- Keep behavioral diffs focused; do not mix unrelated formatting, generated churn, cleanup, or opportunistic refactors when they can be separated.
- When designing new code, prefer deep modules: a small interface hiding substantial behavior, tested through that interface. Avoid pass-through layers and abstractions with only one implementation unless a second adapter (e.g. a test fake) actually exists. Apply this to new or explicitly requested refactoring work, not as a reason for unrequested restructuring.
- Do not commit or expose credentials, private keys, tokens, user data, dumps, symbols, captures, or other sensitive artifacts.

## Tests and diagnostics

Regression coverage and diagnosability are first-class deliverables, not optional polish.

- For every bug fix or behavioral correction, explicitly assess both regression coverage and diagnostics even when existing tests pass. Strongly prefer a focused automated regression test that fails before the fix and passes after it.
- For features, cover the new contract and important edge cases when suitable test infrastructure exists.
- Do not add low-value tests merely to satisfy a blanket rule. If focused automation is genuinely impractical or adds little value, preserve a reproducible verification method and state why automated coverage was omitted.
- Add or improve high-signal debug/diagnostic logging when a recurrence would otherwise be materially harder to diagnose, especially around relevant state transitions, inputs, boundaries, recovery paths, and failures. Keep diagnostics non-secret, low-overhead, and economical to consume (human- and token-efficient): single-line entries with stable prefixes; log each distinct event once; rate-limit repeats with counters and summaries; cap collections and truncate long values (first few items plus totals, sizes/hashes instead of full bodies); keep verbose detail behind an explicit flag. Preserve useful debug information when compatible with release policy.
- If additional regression coverage or diagnostics are deliberately not added for a non-trivial behavioral change, state the reason.
- Do not introduce sleeps or timing assumptions into tests unless timing is the behavior under test and the test remains deterministic.
- Use the deterministic mock backend (`-mock`, `src/mock.rs`) for tests; they must run without an NVIDIA GPU or elevation. Extend `src/integration_tests.rs` or the unit tests of the module concerned.
- Never apply live driver modifications unattended in automated scripts.

## Test apps and computer use

- Prefer scripted, API-, CLI-, or harness-driven verification, including scripted input and screenshots, over interactive computer use; computer use remains allowed when GUI interaction itself is what must be verified.
- Keep agent runs and designed tests as headless and non-disruptive as possible without reducing test fidelity: prefer headless/offscreen modes, virtual displays, or windowless harnesses so agents do not spawn visible windows or steal desktop focus from the user. Use visible, headed windows only when real windowing, rendering, focus, DPI, or OS-level GUI interaction itself must be verified, and keep any unavoidable disruption brief.
- Keep runs short and bounded: start with a brief duration, extend only when evidence requires it, give every started process an explicit stop condition, and never leave test apps running longer than needed.
- Own the full lifecycle: shut down everything started, including child processes, when done or on failure, then confirm nothing lingers in the background.
- Start interdependent apps in dependency order and let each signal readiness (open port, created file, health check, visible process state) before starting the next; use only a brief stagger when no such signal exists.

## Project-specific constraints

- **Compatibility with Nvidia Profile Inspector is a hard requirement:**
  - `.nip` import and export (upstream's exact XML schema, UTF-16).
  - The element names and values of `settings.xml`, `CustomSettingNames.xml` and `Reference.xml`. Settings that upstream does not know belong in `nvoxide.xml` (`src/profile_prefs.rs`), because upstream drops unknown elements when it saves.
  - Command-line flags and semantics (`-silent`, `-mergeImport`, `-replaceImport`, `-exportCustomized`, `-showOnlyCSN`, `-noElevate`, `-mock`), including default output file names.
- **Coexistence with the original:** nvoxide keeps its data in `%LOCALAPPDATA%\nvoxide` and uses its own ProgID. It reads the original's `settings.xml` once to import it, never writes to that folder and never takes over a file association that belongs to another application.
- **Naming:** the product is "nvoxide", always in lower case and never "NVoxide" or "NVIDIA Oxide"; the binary is `nvoxide.exe`. "Nvidia Profile Inspector" is used only to credit the original or to describe the file format. Do not use NVIDIA's logos.
- **Target architecture:** Windows x86_64 (`x86_64-pc-windows-gnullvm`; `x86_64-pc-windows-msvc` also works). Linux builds (e.g. WSLg) are supported for cross-checks with X11/Wayland backends.
- **Elevation boundary:** the application relaunches elevated by default on Windows to permit writing legacy/compatibility driver setting IDs. `-noElevate` skips that; restricted settings are then read-only.
- **Single-instance IPC:** a lock on a file in `%LOCALAPPDATA%\nvoxide` decides which instance of a user is the first; `-mock` does not take part. Later starts reach it through a loopback TCP socket (`127.0.0.1`, any free port), secured by a per-session random token next to the lock. Path inputs are strictly validated (only existing `.nip` files). The elevated primary instance must always prompt before applying imported profiles.
- **Setup:** `src/setup.rs` and `src/setup_ui.rs`, a part of `nvoxide.exe`. No Windows Installer (`.msi`) and no installer framework: the project avoids Microsoft's tools where it can. The setup file is `nvoxide.exe` plus the documents, so it needs no second build.
- **Unsafe code:** only in `src/nvapi/ffi.rs` (calls to `nvapi64.dll`) and `src/win32.rs` (calls to Windows), behind functions that no caller can misuse. `Cargo.toml` denies it everywhere else, and denies every unsafe block without a `SAFETY:` comment. Look for a safe crate or standard library function first. If another file really needs an exception, mark its module with `#[expect(unsafe_code, reason = "...")]` and list the file here and in `Cargo.toml`.
- **Driver access:** loading the driver's database takes about 140 ms, everything else less than one. Do not add operations that load it repeatedly: read with `current_session`, change with `NvApi::change`. `cargo test live_driver -- --ignored --nocapture` measures it on a PC with an NVIDIA driver and tries all operations in a session that is never saved (`src/nvapi/api/simulation.rs`), so nothing changes permanently; run it after changes to `src/nvapi/`, `src/programs.rs` or `src/nip.rs`, because the mock knows only the driver's rules that were found this way. With `NVOXIDE_LIVE_DUMP=<file>` it writes all results for comparison. `NVOXIDE_TRACE_STARTUP=1` prints when the steps of the start are reached.
- **XML parsing:** `quick-xml`, without external entity (XXE) processing.

## Debugging and binary analysis

- Inspect relevant dumps, logs, traces, symbols, and produced artifacts when they can establish the reported failure or its root cause.
- Prefer project-documented debugger and symbol-path guidance.
- When `tools/discover-debug-tools.ps1` and `debug-tool-manifest.json` exist on Windows, use the manifest as machine-specific path evidence instead of duplicating SDK/MSVC discovery logic.
- Verify tool availability before relying on documented paths. Treat hardcoded paths as examples unless the repository declares them mandatory.
- Do not mutate global debugger flags, registry/system settings, binaries, symbols, or persistent environment state unless explicitly requested and justified.
- Project procedures: `llm-wiki/debug-tools.md`; binary hardening checks (ASLR, DEP, CFG): `llm-wiki/debug-tools-security-audit.md`. Local path overrides go in `tool-paths.env` (template: `tool-paths.example.env`).

## `llm-wiki/` workflow

- For substantial work, start with `llm-wiki/index.md` when present, read only relevant topic pages, then consult `llm-wiki/log/recent.md` for active or stale-risk areas.
- Read archives only when historical context is needed or explicitly linked.
- Skip broad wiki loading for trivial localized edits unless the area is unfamiliar or likely stale.
- If substantial work would benefit from durable project memory and the core wiki pages are missing, create a minimal `llm-wiki/index.md`, `llm-wiki/overview.md`, and `llm-wiki/log/recent.md` after inspecting the repository.
- Verify material wiki claims against primary project evidence; mark uncertainty as an open question, stale-risk, or unverified claim.
- Prefer updating existing topic pages; create new pages only for reusable topics. Keep current understanding on topic pages and chronology or partial investigations in `llm-wiki/log/recent.md`.
- Do not copy raw logs or long command output into durable wiki pages unless the output itself is reusable evidence.
- After substantial wiki changes, check for stale or contradictory claims, duplicates, broken links, and obsolete pages.
