//! Embeds the runtime metadata resources so a single executable needs no side files,
//! matching the original WPF application which ships them as EmbeddedResource.
//! Files fetched into `assets/` by `build.py` are preferred verbatim.

use std::path::Path;

use build_resources::resource_file;

mod build_resources;

fn main() {
    println!("cargo:rerun-if-changed=assets/CustomSettingNames.xml");
    println!("cargo:rerun-if-changed=assets/Reference.xml");
    println!("cargo:rerun-if-changed=assets/nvoxide.png");
    println!("cargo:rerun-if-changed=assets/icon_predefined.png");
    println!("cargo:rerun-if-changed=assets/icon_globe.png");
    println!("cargo:rerun-if-changed=assets/icon_person.png");
    println!("cargo:rerun-if-changed=assets/icon_gear.png");
    println!("cargo:rerun-if-changed=src/app.rs");
    println!("cargo:rerun-if-changed=src/original_ui.rs");

    let custom = embed_or_empty(
        "assets/CustomSettingNames.xml",
        "EMBEDDED_CUSTOM_SETTING_NAMES",
    );
    let reference = embed_or_empty("assets/Reference.xml", "EMBEDDED_REFERENCE");
    let logo = embed_or_empty("assets/nvoxide.png", "EMBEDDED_APP_ICON_PNG");
    let icon_predefined =
        embed_or_empty("assets/icon_predefined.png", "EMBEDDED_ICON_PREDEFINED_PNG");
    let icon_globe = embed_or_empty("assets/icon_globe.png", "EMBEDDED_ICON_GLOBE_PNG");
    let icon_person = embed_or_empty("assets/icon_person.png", "EMBEDDED_ICON_PERSON_PNG");
    let icon_gear = embed_or_empty("assets/icon_gear.png", "EMBEDDED_ICON_GEAR_PNG");

    let out_dir = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let destination = Path::new(&out_dir).join("embedded_assets.rs");
    let generated =
        format!("{custom}{reference}{logo}{icon_predefined}{icon_globe}{icon_person}{icon_gear}");
    if std::fs::write(&destination, generated).is_err() {
        panic!("failed to write {}", destination.display());
    }

    // The presentation wrapper lives in the same Rust module as InspectorApp so it
    // can reuse the existing private model/driver helpers without widening their
    // visibility. include! cannot consume app.rs's leading inner doc comment, so
    // make a byte-for-byte build copy with only that comment converted to a normal
    // comment. The checked-in app.rs remains the canonical implementation.
    let app_source = std::fs::read_to_string("src/app.rs").expect("read src/app.rs");
    let app_source = app_source.replacen("//!", "//", 1);
    let app_destination = Path::new(&out_dir).join("app_legacy.rs");
    if std::fs::write(&app_destination, app_source).is_err() {
        panic!("failed to write {}", app_destination.display());
    }

    embed_windows_resources(Path::new(&out_dir));
    provide_unused_libraries(Path::new(&out_dir));
}

/// Gives the executable its icon and the name that Explorer, Task Manager and the
/// UAC prompt show.
fn embed_windows_resources(out_dir: &Path) {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=assets/nvoxide.ico");
    let version = std::env::var("CARGO_PKG_VERSION").expect("set by cargo");
    let part = |name: &str| {
        let value = std::env::var(format!("CARGO_PKG_VERSION_{name}")).expect("set by cargo");
        value.parse().expect("version numbers up to 65535")
    };
    let resources = resource_file(
        &std::fs::read("assets/nvoxide.ico").expect("read the icon"),
        [part("MAJOR"), part("MINOR"), part("PATCH"), 0],
        &[
            ("FileDescription", "nvoxide"),
            ("FileVersion", &version),
            ("LegalCopyright", "MIT License"),
            ("OriginalFilename", "nvoxide.exe"),
            ("ProductName", "nvoxide"),
            ("ProductVersion", &version),
        ],
    );
    let path = out_dir.join("nvoxide.res");
    std::fs::write(&path, resources).expect("write the resources");
    println!("cargo:rustc-link-arg-bins={}", path.display());

    // Windows looks for libraries in the folder of the program first. nvoxide runs with
    // administrator rights, also from a download folder, so it may only load Windows' own.
    const SYSTEM_FOLDER_ONLY: &str = "/dependentloadflag:0x800";
    let through_mingw_linker = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");
    let prefix = if through_mingw_linker { "-Xlink=" } else { "" };
    println!("cargo:rustc-link-arg-bins={prefix}{SYSTEM_FOLDER_ONLY}");
}

/// Some crates name these libraries although their functions come from elsewhere. Rust's
/// LLVM toolchain has no import libraries for them, so the linker gets empty ones.
fn provide_unused_libraries(out_dir: &Path) {
    if std::env::var("CARGO_CFG_TARGET_ABI").as_deref() != Ok("llvm") {
        return;
    }
    for name in ["advapi32", "gdi32", "shell32"] {
        std::fs::write(out_dir.join(format!("lib{name}.a")), "!<arch>\n").expect("write library");
    }
    println!("cargo:rustc-link-search=native={}", out_dir.display());
}

fn embed_or_empty(path: &str, out_var: &str) -> String {
    // concat!(env!("CARGO_MANIFEST_DIR"), ...) resolves at compile time, so the
    // location of OUT_DIR does not matter.
    if Path::new(path).is_file() {
        format!(
            "pub static {out_var}: &[u8] = include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{path}\"));\n"
        )
    } else {
        eprintln!("cargo:warning=metadata resource {path} not found; building without it");
        format!("pub static {out_var}: &[u8] = &[];\n")
    }
}
