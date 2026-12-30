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

Use the same egui-clearcpu revision throughout the Cargo graph. The sibling fork's
`scripts/local-checkout.toml` can override it for development. That removes the
source revisions from the lock file, so check the resolved sources before release.
