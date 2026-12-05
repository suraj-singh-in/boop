//! Installed-app index and fuzzy matching of a spoken app name.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEntry {
    pub name: String,
    pub path: PathBuf,
}

fn is_ignored(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with("uninstall")
        || n.ends_with(" help")
        || n.ends_with(" documentation")
        || n.ends_with(" readme")
        || n == "readme"
}

/// Lowercase words of a name, splitting on anything that isn't a letter or digit.
fn words_of(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// A spoken word names a word of the app: it starts it ("chrome" in "Google Chrome",
/// "calc" in "Calculator"), or is its plural ("files" for "File").
fn word_matches(spoken: &str, name_word: &str) -> bool {
    name_word.starts_with(spoken)
        || (spoken.len() == name_word.len() + 1
            && spoken.ends_with('s')
            && spoken.starts_with(name_word))
}

/// Every spoken word matches a word of the name, in order; a spoken word may also be the
/// initials of consecutive name words ("vs" for "Visual Studio").
fn words_match(spoken: &[String], name: &[String], allow_initials: bool) -> bool {
    fn go(spoken: &[String], name: &[String], initials: bool) -> bool {
        let Some((first, rest)) = spoken.split_first() else {
            return true;
        };
        (0..name.len()).any(|i| {
            if word_matches(first, &name[i]) && go(rest, &name[i + 1..], initials) {
                return true;
            }
            if initials && first.len() >= 2 && i + first.len() <= name.len() {
                let abbrev: String = name[i..i + first.len()]
                    .iter()
                    .filter_map(|w| w.chars().next())
                    .collect();
                if abbrev == *first && go(rest, &name[i + first.len()..], initials) {
                    return true;
                }
            }
            false
        })
    }
    go(spoken, name, allow_initials)
}

/// One matching rule over the lowercase words of an app name.
type Tier<'a> = dyn Fn(&[String]) -> bool + 'a;

/// Finds the installed app the user most likely meant, from the OS's own app list —
/// no built-in table. Best tier wins; within a tier, the shortest name.
pub fn best_match<'a>(spoken: &str, apps: &'a [AppEntry]) -> Option<&'a AppEntry> {
    let spoken_words = words_of(spoken);
    if spoken_words.is_empty() {
        return None;
    }
    let spoken_flat = spoken_words.join(" ");
    let candidates: Vec<(&AppEntry, Vec<String>)> = apps
        .iter()
        .filter(|a| !is_ignored(&a.name))
        .map(|a| (a, words_of(&a.name)))
        .collect();
    let tiers: [&Tier; 5] = [
        // 1. The same name.
        &|n| n.join(" ") == spoken_flat,
        // 2. The name starts with what was said ("spotify" → "Spotify Premium").
        &|n| n.join(" ").starts_with(&spoken_flat),
        // 3. Each spoken word starts a word of the name ("chrome" → "Google Chrome").
        &|n| words_match(&spoken_words, n, false),
        // 4. …or is the initials of some of them ("vs code" → "Visual Studio Code").
        &|n| words_match(&spoken_words, n, true),
        // 5. The spoken words appear anywhere in the name.
        &|n| {
            let flat = n.join(" ");
            spoken_words.iter().all(|w| flat.contains(w.as_str()))
        },
    ];
    tiers.iter().find_map(|tier| {
        candidates
            .iter()
            .filter(|(_, n)| tier(n))
            .min_by_key(|(a, _)| a.name.len())
            .map(|(a, _)| *a)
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

/// Start Menu shortcuts plus every app in the Start menu's own list.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn windows_apps() -> Vec<AppEntry> {
    let mut out = Vec::new();
    for var in ["ProgramData", "APPDATA"] {
        if let Some(base) = std::env::var_os(var) {
            let root = PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs");
            scan(&root, &["lnk", "url", "appref-ms"], 4, &mut out);
        }
    }
    // Store / MSIX apps (e.g. Claude) have no shortcut file; the Start menu's own app
    // list (shell:AppsFolder) has them, opened by their app id.
    #[cfg(windows)]
    for app in apps_folder() {
        if !out.iter().any(|a| a.name.eq_ignore_ascii_case(&app.name)) {
            out.push(app);
        }
    }
    out
}

/// Every app in the Start menu's "All apps" list (shell:AppsFolder), including Store
/// apps, as `shell:AppsFolder\<app id>` paths that ShellExecute opens like the Start
/// menu does. Runs on its own thread so COM can use the apartment the shell expects.
#[cfg(windows)]
fn apps_folder() -> Vec<AppEntry> {
    std::thread::Builder::new()
        .name("sayai-appsfolder".into())
        .spawn(apps_folder_on_this_thread)
        .ok()
        .and_then(|h| h.join().ok())
        .unwrap_or_default()
}

#[cfg(windows)]
fn apps_folder_on_this_thread() -> Vec<AppEntry> {
    use windows::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetKnownFolderItem,
        KF_FLAG_DEFAULT, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    };

    fn name_of(item: &IShellItem, kind: SIGDN) -> Option<String> {
        // SAFETY: GetDisplayName returns a CoTaskMem string we own and free here.
        unsafe {
            let p = item.GetDisplayName(kind).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        }
    }

    let mut out = Vec::new();
    // SAFETY: COM is initialised on this fresh thread and released before it ends; the
    // interfaces are released (dropped) before CoUninitialize.
    unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return out;
        }
        if let Ok(folder) =
            SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)
        {
            if let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) {
                loop {
                    let mut batch: [Option<IShellItem>; 1] = [None];
                    let mut fetched = 0_u32;
                    if items.Next(&mut batch, Some(&mut fetched)).is_err() || fetched == 0 {
                        break;
                    }
                    let Some(item) = batch[0].take() else { break };
                    if let (Some(name), Some(id)) = (
                        name_of(&item, SIGDN_NORMALDISPLAY),
                        name_of(&item, SIGDN_PARENTRELATIVEPARSING),
                    ) {
                        if !name.trim().is_empty() && !id.trim().is_empty() {
                            out.push(AppEntry {
                                name,
                                path: PathBuf::from(format!("shell:AppsFolder\\{id}")),
                            });
                        }
                    }
                    if out.len() > 2_000 {
                        break; // a sane cap
                    }
                }
            }
        }
        CoUninitialize();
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
    fn common_names_resolve_without_a_lookup_table() {
        let l = apps(&[
            "Google Chrome",
            "Windows Terminal",
            "Visual Studio Code",
            "Visual Studio Installer",
            "File Explorer",
            "Calculator",
            "Claude",
        ]);
        assert_eq!(name("chrome", &l), Some("Google Chrome"));
        assert_eq!(name("vs code", &l), Some("Visual Studio Code"));
        assert_eq!(name("code", &l), Some("Visual Studio Code"));
        assert_eq!(name("terminal", &l), Some("Windows Terminal"));
        assert_eq!(name("files", &l), Some("File Explorer"));
        assert_eq!(name("explorer", &l), Some("File Explorer"));
        assert_eq!(name("calc", &l), Some("Calculator"));
        assert_eq!(name("Claude.", &l), Some("Claude"));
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

/// Real app list on this machine (run by hand: `cargo test -p sayai-platform
/// lists_real_apps -- --ignored --nocapture`). Nothing is opened.
#[cfg(all(test, windows))]
mod real_apps {
    use super::*;

    #[test]
    #[ignore = "reads this machine's Start menu"]
    fn lists_real_apps() {
        let apps = windows_apps();
        println!("{} apps", apps.len());
        for spoken in [
            "claude", "chrome", "notepad", "settings", "vs code", "files", "calc", "boop",
        ] {
            let hit = best_match(spoken, &apps).map(|a| (a.name.clone(), a.path.clone()));
            println!("{spoken:>8} -> {hit:?}");
        }
        assert!(apps.len() > 10);
    }
}
