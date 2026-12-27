//! DLSS snippet version helper (port of `Common/Helper/DlssHelper.cs`).
//!
//! Reads installed NGX model versions from
//! `%ProgramData%\NVIDIA\NGX\models\nvngx_config.txt` so descriptions containing
//! `${DlssVersion}`, `${DlssgVersion}`, `${DlssdVersion}` or `${DlssnrVersion}`
//! can display the locally installed version.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

fn ngx_config_path() -> Option<PathBuf> {
    let base = std::env::var("ProgramData").ok().or_else(|| {
        std::env::var("SystemDrive")
            .ok()
            .map(|drive| format!("{drive}\\ProgramData"))
    })?;
    Some(PathBuf::from(base).join(r"NVIDIA\NGX\models\nvngx_config.txt"))
}

/// Minimal INI parser mirroring upstream's `IniParser` behavior.
pub struct IniParser {
    data: BTreeMap<String, BTreeMap<String, String>>,
}

impl IniParser {
    pub fn load(path: &Path) -> IniParser {
        let mut data: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        if let Ok(content) = std::fs::read_to_string(path) {
            let mut section: Option<String> = None;
            for line in content.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                    continue;
                }
                if line.starts_with('[') && line.ends_with(']') {
                    let name = line[1..line.len() - 1].trim().to_lowercase();
                    data.entry(name.clone()).or_default();
                    section = Some(name);
                    continue;
                }
                if let Some(current) = &section
                    && let Some(index) = line.find('=')
                {
                    let key = line[..index].trim().to_lowercase();
                    let value = line[index + 1..].trim();
                    data.entry(current.clone())
                        .or_default()
                        .insert(key, value.to_owned());
                }
            }
        }
        Self { data }
    }

    pub fn value(&self, section: &str, key: &str) -> Option<&str> {
        self.data
            .get(&section.to_lowercase())
            .and_then(|entries| entries.get(&key.to_lowercase()))
            .map(String::as_str)
    }

    pub fn sections(&self) -> Vec<&str> {
        self.data.keys().map(String::as_str).collect()
    }
}

struct NgxVersions {
    by_snippet: BTreeMap<String, String>,
}

impl NgxVersions {
    fn fetch() -> Self {
        let mut by_snippet = BTreeMap::new();
        if let Some(path) = ngx_config_path() {
            let ini = IniParser::load(&path);
            for section in ini.sections() {
                if let Some(version) = ini.value(section, "app_E658700") {
                    let normalized = normalize_version(version.trim());
                    by_snippet.insert(section.to_string(), normalized);
                }
            }
        }
        Self { by_snippet }
    }
}

// `System.Version.ToString()` keeps at most the components that were written
// (a file containing "1.2" stays "1.2", a full four-part version is printed
// whole). A value with non-numeric components carries no version information
// and must not render as a wrong `0` digit, so it becomes "unknown".
fn normalize_version(raw: &str) -> String {
    let mut parts = Vec::new();
    for part in raw.split('.').filter(|part| !part.is_empty()) {
        match part.parse::<u32>() {
            Ok(number) => parts.push(number.to_string()),
            // Not a parseable version: report unknown instead of a zero part.
            Err(_) => return "unknown".into(),
        }
    }
    if parts.is_empty() {
        "unknown".into()
    } else {
        parts.join(".")
    }
}

/// The NGX config file is tiny, but the version lookup runs for every
/// rendered description; the cache is refreshed once it is older than two
/// minutes so a DLSS update picked up mid-session is seen without rereading
/// the file on every frame (it used to be memoized for the process lifetime).
const CACHE_TTL: Duration = Duration::from_secs(2 * 60);

/// Memoized NGX versions with the time of the last read.
struct VersionCache {
    fetched_at: Instant,
    by_snippet: BTreeMap<String, String>,
}

fn versions() -> &'static Mutex<Option<VersionCache>> {
    static VERSIONS: Mutex<Option<VersionCache>> = Mutex::new(None);
    &VERSIONS
}

/// Whether the cache is missing or older than [`CACHE_TTL`].
fn cache_needs_refresh(cache: Option<&VersionCache>) -> bool {
    match cache {
        None => true,
        Some(cached) => cached.fetched_at.elapsed() >= CACHE_TTL,
    }
}

fn latest_version(snippet: &str) -> String {
    let mut cache = versions().lock().unwrap_or_else(|guard| guard.into_inner());
    if cache_needs_refresh(cache.as_ref()) {
        *cache = Some(VersionCache {
            fetched_at: Instant::now(),
            by_snippet: NgxVersions::fetch().by_snippet,
        });
    }
    cache
        .as_ref()
        .and_then(|cached| cached.by_snippet.get(snippet).cloned())
        .unwrap_or_else(|| "unknown".into())
}

/// Replaces the `${Dlss...}` placeholders inside setting descriptions.
pub fn replace_dlss_versions(text: &str) -> String {
    if text.is_empty() {
        return text.to_owned();
    }
    text.replace("${DlssVersion}", &latest_version("dlss"))
        .replace("${DlssgVersion}", &latest_version("dlssg"))
        .replace("${DlssdVersion}", &latest_version("dlssd"))
        .replace("${DlssnrVersion}", &latest_version("dlssnr"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_parser_reads_sections_and_keys_case_insensitively() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("npi-ini-{}.ini", std::process::id()));
        std::fs::write(
            &path,
            "[snippet_1]\napp_e658700=10.2.1.5\n; comment\n# comment\n[DLSS]\nkey=value\n",
        )
        .unwrap();
        let ini = IniParser::load(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(ini.value("SNIPPET_1", "APP_E658700"), Some("10.2.1.5"));
        assert_eq!(ini.value("dlss", "Key"), Some("value"));
        assert!(ini.value("missing", "x").is_none());
    }

    #[test]
    fn replaces_placeholders_when_unknown_snippets_resolve_to_unknown() {
        let result = replace_dlss_versions("Show ${DlssVersion} and ${DlssgVersion}");
        assert!(result.contains("unknown") || !result.contains("${DlssVersion}"));
    }

    /// A new upstream placeholder would otherwise reach the UI verbatim.
    #[test]
    fn every_placeholder_in_the_shipped_catalog_is_replaced() {
        let catalog = String::from_utf8_lossy(crate::EMBEDDED_CUSTOM_SETTING_NAMES);
        for line in catalog.lines().filter(|line| line.contains("${")) {
            let replaced = replace_dlss_versions(line);
            assert!(!replaced.contains("${"), "unhandled placeholder: {line}");
        }
    }

    #[test]
    fn normalize_version_treats_non_numeric_parts_as_unknown() {
        assert_eq!(normalize_version("10.2.1.5"), "10.2.1.5");
        assert_eq!(normalize_version("1.2"), "1.2");
        assert_eq!(normalize_version("10..2"), "10.2");
        assert_eq!(normalize_version(""), "unknown");
        assert_eq!(normalize_version("not.a.version"), "unknown");
        assert_eq!(normalize_version("10.x"), "unknown");
    }

    #[test]
    fn version_cache_refreshes_when_missing_or_stale() {
        let now = Instant::now();
        let fresh = VersionCache {
            fetched_at: now,
            by_snippet: BTreeMap::new(),
        };
        assert!(!cache_needs_refresh(Some(&fresh)));
        assert!(cache_needs_refresh(None));
        // Hosts with less than the TTL of uptime cannot backdate an Instant.
        if let Some(stale_at) = now.checked_sub(CACHE_TTL + Duration::from_secs(1)) {
            let stale = VersionCache {
                fetched_at: stale_at,
                by_snippet: BTreeMap::new(),
            };
            assert!(cache_needs_refresh(Some(&stale)));
        }
    }
}
