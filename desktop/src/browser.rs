//! Browser targets are either a validated HTTPS host or a fixed blank tab.
//! Never pass raw dictation to a shell or interpret it as a URL scheme.
use anyhow::{ensure, Result};
use serde_json::{json, Value};

fn host(phrase: &str) -> Option<String> {
    let normalized = phrase
        .replace(" dot ", ".")
        .replace(". ", ".")
        .replace(" .", ".");
    let domain = match normalized.as_str() {
        "new york times.com"
        | "newyork times.com"
        | "the new york times.com"
        | "n y times.com"
        | "n y t i m e s.com" => "nytimes.com".to_owned(),
        "you tube.com" => "youtube.com".to_owned(),
        "git hub.com" => "github.com".to_owned(),
        _ => normalized,
    };
    let (_, suffix) = domain.rsplit_once('.')?;
    if domain.len() > 253
        || !matches!(
            suffix,
            "com"
                | "org"
                | "net"
                | "edu"
                | "gov"
                | "io"
                | "ai"
                | "co"
                | "dev"
                | "app"
                | "us"
                | "uk"
                | "ca"
                | "de"
                | "info"
                | "me"
                | "tv"
                | "news"
                | "xyz"
                | "fr"
                | "au"
        )
    {
        return None;
    }
    domain
        .split('.')
        .all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        .then_some(domain)
}

pub fn parse(s: &str) -> Option<Value> {
    let (phrase, browser) = if let Some(prefix) = s.strip_suffix(" in firefox") {
        (prefix, "Firefox")
    } else if let Some(prefix) = s
        .strip_suffix(" in chrome")
        .or_else(|| s.strip_suffix(" in google chrome"))
    {
        (prefix, "Chrome")
    } else {
        (s, "")
    };
    let url = if !browser.is_empty() && crate::commands::new_tab(phrase) {
        "about:blank".to_owned()
    } else {
        let phrase = [
            "open ",
            "visit ",
            "go to ",
            "navigate to ",
            "take me to ",
            "search for ",
            "search ",
        ]
        .iter()
        .find_map(|prefix| phrase.strip_prefix(prefix))
        .unwrap_or(phrase);
        let domain = host(
            phrase
                .strip_prefix("https://")
                .unwrap_or(phrase)
                .trim_end_matches('/'),
        )?;
        format!("https://{domain}/")
    };
    Some(json!({"action":"website","value":url,"browser":browser}))
}

pub fn open(url: &str, browser: &str) -> Result<()> {
    use std::process::{Command, Stdio};
    if browser.is_empty() {
        open::that_detached(url)?;
        return Ok(());
    }
    ensure!(matches!(browser, "Firefox" | "Chrome"), "Unknown browser");
    let firefox = browser == "Firefox";
    #[cfg(target_os = "linux")]
    let mut command = {
        let names: &[&str] = if firefox {
            &["firefox", "firefox-esr"]
        } else {
            &["google-chrome", "google-chrome-stable"]
        };
        let path = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .filter(|dir| dir.is_absolute())
            .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
            .find(|exe| exe.is_file())
            .ok_or_else(|| anyhow::anyhow!("{browser} is unavailable"))?;
        Command::new(path)
    };
    #[cfg(windows)]
    let mut command = {
        let file = if firefox {
            r"Mozilla Firefox\firefox.exe"
        } else {
            r"Google\Chrome\Application\chrome.exe"
        };
        let path = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
            .iter()
            .filter_map(std::env::var_os)
            .map(|p| std::path::PathBuf::from(p).join(file))
            .find(|exe| exe.is_file())
            .ok_or_else(|| anyhow::anyhow!("{browser} is unavailable"))?;
        Command::new(path)
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut cmd = Command::new("/usr/bin/open");
        cmd.args([
            "-b",
            if firefox {
                "org.mozilla.firefox"
            } else {
                "com.google.Chrome"
            },
        ]);
        cmd
    };
    #[cfg(not(target_os = "macos"))]
    if firefox {
        command.arg("-new-tab");
    }
    let mut child = command
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    #[cfg(target_os = "macos")]
    ensure!(child.wait()?.success(), "{browser} could not open the page");
    #[cfg(not(target_os = "macos"))]
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spoken_hosts_and_tabs() {
        for alias in [
            "open a new tap",
            "create a new tab",
            "open a tab",
            "open a fresh tab",
        ] {
            for browser in ["Firefox", "Chrome"] {
                let step = crate::commands::route(&format!("{alias} in {browser}")).unwrap();
                assert_eq!(step["value"], "about:blank");
                assert_eq!(step["browser"], browser);
            }
        }
        for s in [
            "new york times dot com",
            "n y times dot com",
            "go to nytimes.com",
            "search new york times dot com",
        ] {
            assert_eq!(parse(s).unwrap()["value"], "https://nytimes.com/");
        }
        assert_eq!(
            parse("open a new tab in firefox").unwrap()["browser"],
            "Firefox"
        );
        assert_eq!(
            parse("open example dot org in chrome").unwrap()["value"],
            "https://example.org/"
        );
        for s in [
            "open a new tab",
            "file:///x.com",
            "x.com/?v=.net",
            "a..com",
            "x.com@foo.com",
            "foo.com:80",
            "go to -x.org",
            "javascript:foo.com",
            "visit localhost",
            "type hello dot com",
        ] {
            assert!(parse(s).is_none(), "{s}");
        }
    }
}
