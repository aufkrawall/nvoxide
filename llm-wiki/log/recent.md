# Recent verification

## 2026-12-30

Windows mock runs checked DWM material selection, dark and light tint, opaque launch
options and top-left resizing. WSLg buffer samples showed matching title bar and
settings row alpha on CPU and Vulkan.
The fork's hardware tests compare dual-source and separate-channel rendering on
glyphs crossing a transparent boundary. Compositor-specific blur, monitor scaling
and the appearance of inactive windows still need visual checks on target desktops.
