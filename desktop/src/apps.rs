//! Launch identities come from the OS catalog, never from speech or model text.
use anyhow::{ensure, Result};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct App {
    pub name: String,
    pub path: PathBuf,
    normalized: String,
    chars: usize,
}

fn key(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

#[cfg(target_os = "linux")]
fn desktop_entry(data: &str) -> Option<String> {
    let mut section = false;
    let (mut name, mut app, mut exec) = (None, false, false);
    for line in data.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line == "[Desktop Entry]";
            continue;
        }
        if !section {
            continue;
        }
        match line.split_once('=') {
            Some(("Hidden" | "NoDisplay", "true")) => return None,
            Some(("Type", "Application")) => app = true,
            Some(("Exec", value)) if !value.is_empty() => exec = true,
            Some(("DBusActivatable", "true")) => exec = true,
            Some(("Name", value)) if !value.is_empty() => name = Some(value.to_owned()),
            _ => {}
        }
    }
    if app && exec {
        name
    } else {
        None
    }
}

fn roots() -> Vec<PathBuf> {
    let mut roots = vec![];
    #[cfg(target_os = "linux")]
    {
        if let Some(p) = dirs::data_dir() {
            roots.push(p.join("applications"));
        }
        let paths = std::env::var_os("XDG_DATA_DIRS")
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        roots.extend(
            std::env::split_paths(&paths)
                .filter(|p| p.is_absolute())
                .map(|p| p.join("applications")),
        );
        if let Some(p) = dirs::home_dir() {
            roots.push(p.join(".local/share/flatpak/exports/share/applications"));
        }
        roots.extend([
            "/var/lib/flatpak/exports/share/applications".into(),
            "/var/lib/snapd/desktop/applications".into(),
        ]);
    }
    #[cfg(target_os = "macos")]
    {
        roots.extend([
            PathBuf::from("/Applications"),
            PathBuf::from("/System/Applications"),
        ]);
        if let Some(p) = dirs::home_dir() {
            roots.push(p.join("Applications"));
        }
    }
    #[cfg(windows)]
    for var in ["APPDATA", "ProgramData"] {
        if let Some(p) = std::env::var_os(var) {
            roots.push(PathBuf::from(p).join("Microsoft/Windows/Start Menu/Programs"));
        }
    }
    roots
}

fn entry(p: &Path) -> Option<String> {
    let ext = p.extension()?.to_str()?;
    #[cfg(target_os = "linux")]
    {
        if ext != "desktop" || !p.is_file() || p.metadata().ok()?.len() > 1024 * 1024 {
            return None;
        }
        desktop_entry(&std::fs::read_to_string(p).ok()?)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let good = if cfg!(windows) {
            ext.eq_ignore_ascii_case("lnk") && p.is_file()
        } else {
            ext == "app" && p.is_dir()
        };
        if !good {
            return None;
        }
        Some(p.file_stem()?.to_string_lossy().to_string())
    }
}

pub fn discover() -> Vec<App> {
    let mut entries = vec![];
    let mut seen = HashSet::new();
    for base in roots() {
        for item in WalkDir::new(&base)
            .min_depth(1)
            .max_depth(8)
            .into_iter()
            .filter_entry(|e| {
                !e.path()
                    .parent()
                    .is_some_and(|p| p.extension().is_some_and(|x| x == "app"))
            })
            .flatten()
        {
            let path = item.into_path();
            if cfg!(target_os = "linux")
                && !seen.insert(path.strip_prefix(&base).unwrap_or(&path).to_owned())
            {
                continue;
            }
            if let Some(name) = entry(&path) {
                if let Some(app) = App::new(name, path) {
                    entries.push(app);
                }
            }
        }
    }
    entries.sort_by_cached_key(|a| a.name.to_lowercase());
    entries
}

pub fn matches(catalog: &[App], query: &str) -> Vec<App> {
    let q = key(query.trim_start_matches("the "));
    if q.is_empty() {
        return vec![];
    }
    // Exact names always suppress fuzzy results, including duplicate installs.
    let exact: Vec<_> = catalog
        .iter()
        .filter(|app| app.normalized == q)
        .take(6)
        .cloned()
        .collect();
    if !exact.is_empty() {
        return exact;
    }
    let chars = q.chars().count();
    let mut scores: Vec<_> = catalog
        .iter()
        .filter_map(|app| {
            let n = &app.normalized;
            let score = if q.len() >= 2 && n.starts_with(&q) {
                95
            } else if q.len() >= 3 && n.contains(&q) {
                90
            } else if q.len() > 4 && chars.min(app.chars) * 88 >= chars.max(app.chars) * 62 {
                // Even a perfect overlap cannot recover the length difference.
                (strsim::normalized_levenshtein(&q, n) * 88.) as u8
            } else {
                0
            };
            (score >= 62).then_some((score, app))
        })
        .collect();
    scores.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    scores.into_iter().take(6).map(|(_, a)| a.clone()).collect()
}

impl App {
    fn new(name: String, path: PathBuf) -> Option<Self> {
        let normalized = key(&name);
        if normalized.is_empty() || name.chars().any(char::is_control) {
            return None;
        }
        let chars = normalized.chars().count();
        Some(Self {
            name,
            path,
            normalized,
            chars,
        })
    }

    pub fn launch(&self) -> Result<()> {
        ensure!(
            entry(&self.path).as_ref() == Some(&self.name),
            "App changed. Refresh the list first."
        );
        #[cfg(target_os = "linux")]
        {
            let result = std::process::Command::new("gio")
                .arg("launch")
                .arg(&self.path)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()?;
            ensure!(result.success(), "The desktop couldn't open {}.", self.name);
        }
        #[cfg(not(target_os = "linux"))]
        open::that(&self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        let apps = ["LibreOffice Calc", "LibreOffice", "Ink and Paper"]
            .map(|s| App::new(s.into(), "/dev/null".into()).unwrap());
        assert_eq!(matches(&apps, "libre office").len(), 1);
        assert_eq!(matches(&apps, "libre office")[0].name, "LibreOffice");
        assert_eq!(matches(&apps, "liberal office")[0].name, "LibreOffice");
        assert_eq!(matches(&apps, "the ink and paper")[0].name, "Ink and Paper");
        assert_eq!(matches(&apps, "libre").len(), 2);
        assert_eq!(matches(&apps, "ink")[0].name, "Ink and Paper");
        assert_eq!(matches(&apps, "ink").len(), 1);
        assert!(matches(&apps, "unknown program").is_empty());
    }
    #[test]
    fn duplicate_installs_and_unicode_corrections() {
        let apps = ["Eclair Pro", "Éclair", "É clair", "Éclair Pro", "Eclair"]
            .map(|s| App::new(s.into(), s.into()).unwrap());
        let exact = matches(&apps, "éCLAIR");
        assert_eq!(exact.len(), 2);
        assert_eq!(exact[1].name, "É clair");
        assert_eq!(matches(&apps, "écliar").len(), 0);
        assert_eq!(matches(&apps, "éclaii")[0].name, "Éclair");
        assert!(matches(&apps, "!!!").is_empty());
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn desktop_files() {
        let source = "[Desktop Entry]\nName=Example\nType=Application\nExec=/bin/true\n";
        assert_eq!(
            desktop_entry(&format!("{source}[Desktop Action Foo]\nName=Other")).unwrap(),
            "Example"
        );
        assert_eq!(desktop_entry(&format!("{source}NoDisplay=true")), None);
    }
}
