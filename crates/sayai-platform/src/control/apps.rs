//! Installed-app index and fuzzy matching of a spoken app name.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEntry {
    pub name: String,
    pub path: PathBuf,
}

/// Spoken name -> installed names it may mean, best first.
const ALIASES: &[(&str, &[&str])] = &[
    ("chrome", &["Google Chrome"]),
    ("edge", &["Microsoft Edge"]),
    ("vs code", &["Visual Studio Code"]),
    ("code", &["Visual Studio Code"]),
    ("word", &["Word", "Microsoft Word"]),
    ("excel", &["Excel", "Microsoft Excel"]),
    ("powerpoint", &["PowerPoint", "Microsoft PowerPoint"]),
    ("terminal", &["Terminal", "Windows Terminal"]),
    ("file explorer", &["File Explorer"]),
    ("files", &["File Explorer"]),
    ("explorer", &["File Explorer"]),
    ("settings", &["Settings", "System Settings"]),
    ("notepad", &["Notepad"]),
    ("calculator", &["Calculator"]),
];

fn is_ignored(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with("uninstall")
        || n.ends_with(" help")
        || n.ends_with(" documentation")
        || n.ends_with(" readme")
        || n == "readme"
}

/// Finds the installed app the user most likely meant.
pub fn best_match<'a>(spoken: &str, apps: &'a [AppEntry]) -> Option<&'a AppEntry> {
    let spoken = spoken.trim().to_lowercase();
    if spoken.is_empty() {
        return None;
    }
    let candidates: Vec<(&AppEntry, String)> = apps
        .iter()
        .filter(|a| !is_ignored(&a.name))
        .map(|a| (a, a.name.to_lowercase()))
        .collect();
    let shortest = |pred: &dyn Fn(&str) -> bool| {
        candidates
            .iter()
            .filter(|(_, n)| pred(n))
            .min_by_key(|(a, _)| a.name.len())
            .map(|(a, _)| *a)
    };
    let words: Vec<&str> = spoken.split_whitespace().collect();
    shortest(&|n| n == spoken)
        .or_else(|| shortest(&|n| n.starts_with(&spoken)))
        .or_else(|| shortest(&|n| words.iter().all(|w| n.contains(w))))
        .or_else(|| {
            let targets = ALIASES.iter().find(|(k, _)| *k == spoken)?.1;
            targets
                .iter()
                .find_map(|t| {
                    let t = t.to_lowercase();
                    shortest(&|n| n == t)
                })
                .or_else(|| {
                    targets.iter().find_map(|t| {
                        let t = t.to_lowercase();
                        shortest(&|n| n.starts_with(&t))
                    })
                })
        })
}

/// Collects files with one of `exts` under `root`, at most `depth` folders deep.
fn scan(root: &Path, exts: &[&str], depth: u32, out: &mut Vec<AppEntry>) {
    let Ok(rd) = std::fs::read_dir(root) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase);
        let is_app = ext.as_deref().is_some_and(|e| exts.contains(&e));
        if is_app {
            if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                out.push(AppEntry {
                    name: name.to_string(),
                    path: path.clone(),
                });
            }
        } else if depth > 0 && path.is_dir() {
            scan(&path, exts, depth - 1, out);
        }
    }
}

/// Start Menu shortcuts plus built-ins that have none.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn windows_apps() -> Vec<AppEntry> {
    let mut out = Vec::new();
    for var in ["ProgramData", "APPDATA"] {
        if let Some(base) = std::env::var_os(var) {
            let root = PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs");
            scan(&root, &["lnk", "url", "appref-ms"], 4, &mut out);
        }
    }
    for (name, target) in [
        ("File Explorer", "explorer.exe"),
        ("Settings", "ms-settings:"),
        ("Notepad", "notepad.exe"),
        ("Calculator", "calc.exe"),
        ("Task Manager", "taskmgr.exe"),
    ] {
        if !out.iter().any(|a| a.name.eq_ignore_ascii_case(name)) {
            out.push(AppEntry {
                name: name.to_string(),
                path: PathBuf::from(target),
            });
        }
    }
    out
}

/// `.app` bundles in the standard application folders.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn mac_apps() -> Vec<AppEntry> {
    let mut roots = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/System/Applications"),
        PathBuf::from("/System/Applications/Utilities"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join("Applications"));
    }
    let mut out = Vec::new();
    for root in roots {
        scan(&root, &["app"], 1, &mut out);
    }
    out
}

/// The app index for this OS, re-scanned at most once a minute.
#[cfg(any(windows, target_os = "macos"))]
pub fn cached_apps() -> Vec<AppEntry> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<(Instant, Vec<AppEntry>)>> = Mutex::new(None);
    let mut guard = CACHE.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((at, apps)) = guard.as_ref() {
        if at.elapsed() < Duration::from_secs(60) {
            return apps.clone();
        }
    }
    #[cfg(windows)]
    let apps = windows_apps();
    #[cfg(target_os = "macos")]
    let apps = mac_apps();
    *guard = Some((Instant::now(), apps.clone()));
    apps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps(names: &[&str]) -> Vec<AppEntry> {
        names
            .iter()
            .map(|n| AppEntry {
                name: (*n).to_string(),
                path: PathBuf::from(format!("/x/{n}")),
            })
            .collect()
    }

    fn name<'a>(spoken: &str, list: &'a [AppEntry]) -> Option<&'a str> {
        best_match(spoken, list).map(|a| a.name.as_str())
    }

    #[test]
    fn exact_beats_prefix() {
        let l = apps(&["Word Count", "Word"]);
        assert_eq!(name("WORD", &l), Some("Word"));
    }

    #[test]
    fn prefix_beats_contains_and_ties_pick_shortest() {
        let l = apps(&[
            "My Spotify Tool",
            "Spotify Premium Extra",
            "Spotify Premium",
        ]);
        assert_eq!(name("spotify", &l), Some("Spotify Premium"));
    }

    #[test]
    fn all_words_must_appear() {
        let l = apps(&["Visual Studio Code", "Visual Studio"]);
        assert_eq!(name("studio code", &l), Some("Visual Studio Code"));
        assert_eq!(name("studio python", &l), None);
    }

    #[test]
    fn aliases_resolve() {
        let l = apps(&["Google Chrome", "Windows Terminal", "Visual Studio Code"]);
        assert_eq!(name("chrome", &l), Some("Google Chrome"));
        assert_eq!(name("vs code", &l), Some("Visual Studio Code"));
        assert_eq!(name("terminal", &l), Some("Windows Terminal"));
        let l = apps(&["Microsoft Edge", "System Settings"]);
        assert_eq!(name("edge", &l), Some("Microsoft Edge"));
        assert_eq!(name("settings", &l), Some("System Settings"));
    }

    #[test]
    fn ignores_uninstallers_and_docs() {
        let l = apps(&[
            "Uninstall Chrome",
            "Chrome Help",
            "Chrome Documentation",
            "Chrome Readme",
        ]);
        assert_eq!(name("chrome", &l), None);
        let l = apps(&["Uninstall Foo", "Foo"]);
        assert_eq!(name("foo", &l), Some("Foo"));
    }

    #[test]
    fn no_match_and_empty_input() {
        let l = apps(&["Notepad"]);
        assert_eq!(name("photoshop", &l), None);
        assert_eq!(name("  ", &l), None);
    }

    #[test]
    fn scan_respects_depth_and_extensions() {
        let dir = std::env::temp_dir().join(format!("boop-apps-{}", std::process::id()));
        let deep = dir.join("a").join("b");
        let _ = std::fs::create_dir_all(&deep);
        let _ = std::fs::write(dir.join("One.lnk"), b"");
        let _ = std::fs::write(dir.join("notes.txt"), b"");
        let _ = std::fs::write(deep.join("Two.URL"), b"");
        let mut out = Vec::new();
        scan(&dir, &["lnk", "url"], 1, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "One");
        out.clear();
        scan(&dir, &["lnk", "url"], 2, &mut out);
        assert_eq!(out.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
