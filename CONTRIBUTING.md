# Contributing

nvoxide is maintained by one person in their spare time. If something bothers you, the best way to get it
changed is a pull request.

## Bugs

Obvious bugs that can be reproduced may get fixed by the maintainer, but there is no promise. In general,
please fix bugs yourself and send a pull request.

A bug report is still useful if others can reproduce the problem. Include the nvoxide, driver and Windows
versions, the exact steps, and what you expected instead. Reports without that may be closed.

Please report security problems privately, with "Report a vulnerability" in the repository's Security tab.

## Which pull requests get merged

| Pull request | Chance |
|--------------|--------|
| Fix for an obvious bug | High |
| Additional feature that fits the project | Medium: depends on how well it fits and how much maintenance it needs |
| Feature outside the scope of the project | Low |

The scope is viewing and editing the profiles and settings of the NVIDIA driver, compatible with Nvidia
Profile Inspector. Overclocking, monitoring, driver installation and other GPU tools are outside of it.

For anything larger than a bug fix, open an issue before you write code. That avoids work on something that
will not be merged. A pull request can be declined even if the code is good, because every feature has to be
maintained afterwards. You are free to keep it in a fork.

## Quality

A change has to be finished when it is merged. It must not leave rough edges in the interface or other
unpolished behavior, and that applies to bug fixes as well. For changes that users can see, check:

- Layout, spacing, icons and wording match the rest of the program, without flicker, jumping or cut-off text.
- It works in all four themes, in both densities, at different window sizes and at display scales such as 100%,
  125% and 150%.
- Mouse and keyboard both work, including Esc and clicks outside of lists.
- Buttons that cannot be used are grayed out and say why. Errors and empty lists have a clear message.
- Starting, scrolling and opening profiles do not get slower.

If something is missing or unfinished, say so in the pull request instead of leaving it to be found.

## What lowers the chances

- **New dependencies.** The project does not want any more of them. Use the standard library or what is
  already in `Cargo.toml`.
- **Broken compatibility** with the `.nip` files, `settings.xml`, setting catalogs or command line of Nvidia
  Profile Inspector.
- **A build that needs more** than Rust and Python, such as Visual Studio or .NET.
- **Several topics in one pull request,** or reformatting and refactoring next to the actual change.

## Before you open a pull request

1. Explain the problem and how the change solves it. For a visible change, add screenshots from
   before and after.
2. Add a test that fails without the change, if that is practical. Tests use the mock driver and need no
   NVIDIA GPU; `nvoxide.exe -mock` starts the program with it.
3. Run the checks:

   ```sh
   cargo test
   cargo clippy --all-targets
   cargo fmt -- --check
   rustfmt --edition 2024 --check src/app.rs src/original_ui.rs
   ```

4. If users will notice the change, add a line under `## Unreleased` in [CHANGELOG.md](CHANGELOG.md); add
   that heading at the top if it is missing.
5. If the change touches driver access, say which GPU and driver version you tried it with.

[README.md](README.md#building) explains the build, the [technical overview](docs/technical-overview.md) the
code. [AGENTS.md](AGENTS.md) has the detailed technical rules, for people as well as for coding agents. You may
use such tools, but you must understand and have tested what you submit.

Contributions are published under the [MIT license](LICENSE) of the project.
