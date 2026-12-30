# Architecture and rendering

The [technical overview](../docs/technical-overview.md) describes the driver, formats
and application. The native window has three decisions that must agree.

1. Before opening the window, `src/main.rs` chooses the renderer and asks
   `src/backdrop.rs` for the startup mode. An opaque launch can use the cheaper
   opaque presenter. Enabling transparency then needs a new window.
2. The fork reports whether the root surface accepts premultiplied pixels.
   `OriginalInspectorApp` enables the material only after that and the platform
   request both succeed. `NVOXIDE_TRACE_STARTUP=1` identifies the fallback taken.
   On Windows, set egui's theme preference along with the visuals. Otherwise its
   first `ViewportCommand::SetTheme` can overwrite DWM's light or dark tint.
3. The central panel covers the window. Only `chrome_fill` clears pixels before
   tinting the title and toolbar. Keep solid fills behind dense text so the
   renderer can use LCD coverage. The app supplies stripe order and text settings
   through `src/text_rendering.rs`. The fork decides coverage per pixel.

Known Windows behavior, not a bug to fix here: about 0.3 s after maximizing or
restoring, the tinted title bar and toolbar change brightness in one step, and the
Acrylic blur appears only when the animation ends. DWM renders a window differently
while it animates it. Windows PowerShell with a transparent window does the same
(user report, 2026-12-31). The step was measured on a desktop composed in 16-bit float;
other desktops are unchecked. Only alpha 0 or 255 avoids it, which costs the theme
colors, so that was rejected. DirectComposition opacity, composite mode and swap chain
color space made no difference. GDI captures are 8-bit and miss the step. Use Desktop
Duplication (`DuplicateOutput1`) with an FP16 format.

Use the same egui-clearcpu revision throughout the Cargo graph. The sibling fork's
`scripts/local-checkout.toml` can override it for development. That removes the
source revisions from the lock file, so check the resolved sources before release.
