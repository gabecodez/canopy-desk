//! Local, deterministic command routing. This language is never interpreted as
//! shell input. Model output has a separate, narrower validator in core.py.
use serde_json::{json, Value};
use std::ffi::{c_char, CStr, CString};

const NUMBERS: [&str; 9] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];
const KEYS: &[&str] = &[
    "copy",
    "cut",
    "paste",
    "undo",
    "save",
    "find",
    "refresh",
    "select all",
    "new tab",
    "address bar",
    "bold",
    "italic",
    "underline",
    "new window",
    "print",
    "enter",
    "tab",
    "space",
    "escape",
    "backspace",
    "left",
    "right",
    "up",
    "down",
    "home",
    "end",
];

fn number(word: &str) -> Option<usize> {
    NUMBERS
        .iter()
        .position(|&v| v == word)
        .map(|n| n + 1)
        .or_else(|| {
            word.parse::<usize>()
                .ok()
                .filter(|n| word.len() == 1 && (1..=9).contains(n))
        })
}

fn strip<'a>(text: &'a str, prefixes: &[&str]) -> &'a str {
    prefixes
        .iter()
        .find_map(|p| text.strip_prefix(p))
        .unwrap_or(text)
}

fn with_value(action: &str, value: &str, max: usize) -> Option<Value> {
    if value.trim().is_empty() || value.chars().count() > max {
        return None;
    }
    Some(json!({"action":action,"value":value}))
}

fn single(s: &str) -> Option<Value> {
    match s {
        "time" | "what time is it" | "what's the time" | "tell me the time" => {
            return with_value("local", "clock", 16)
        }
        "what day is it" | "what is today's date" | "what is the date" | "today's date" => {
            return with_value("local", "date", 16)
        }
        "help" | "what can you do" | "what do you do" | "help me" => {
            return with_value("local", "help", 16)
        }
        _ => (),
    }
    let cmd = match s {
        "show the grid" | "open the grid" | "bring up the grid" | "show mouse grid" => "show grid",
        "close the grid" | "hide the grid" | "dismiss the grid" => "hide grid",
        "select everything" | "select all text" | "highlight everything" => "select all",
        "copy that" | "copy it" | "copy the selection" => "copy",
        "paste it" | "paste that" => "paste",
        "undo that" | "undo the last change" => "undo",
        "save this" | "save the document" | "save my work" => "save",
        "open a new tab" | "open new tab" | "open another tab" => "new tab",
        "open a new window" | "open new window" => "new window",
        "go to the address bar" | "focus the address bar" => "address bar",
        "reload" | "reload the page" | "refresh the page" => "refresh",
        "make it bold" | "make that bold" => "bold",
        "make it italic" | "italicize it" => "italic",
        "underline it" => "underline",
        "go to the top" | "go to the start" | "jump to the top" => "home",
        "go to the bottom" | "jump to the bottom" => "end",
        "scroll the page down" | "page down" => "scroll down",
        "scroll the page up" | "page up" => "scroll up",
        "stop listening" | "never mind" => "stop",
        "single click" | "left click" => "click",
        "clear all marks" => "clear marks",
        _ => s,
    };
    if matches!(
        cmd,
        "show grid"
            | "hide grid"
            | "stop"
            | "cancel"
            | "click"
            | "double click"
            | "right click"
            | "scroll up"
            | "scroll down"
            | "clear marks"
    ) {
        return Some(json!({"action":cmd}));
    }
    let key = strip(cmd, &["press the ", "press ", "hit "]);
    if KEYS.contains(&key)
        || (cfg!(windows)
            && matches!(
                key,
                "back" | "forward" | "next tab" | "switch window" | "redo"
            ))
    {
        return with_value("key", key, 30);
    }
    let words: Vec<_> = cmd.split_whitespace().collect();
    match words.as_slice() {
        ["scroll", dir, n, "times"] if matches!(*dir, "up" | "down") => {
            Some(json!({"action":format!("scroll {dir}"),"count":number(n)?}))
        }
        ["mark" | "return", slot] => Some(json!({"action":words[0],"slot":number(slot)?})),
        ["go", "to", "mark", slot] | ["return", "to", "mark", slot] => {
            Some(json!({"action":"return","slot":number(slot)?}))
        }
        ["move" | "zoom" | "click", n] => Some(json!({"action":words[0],"cell":number(n)?})),
        ["move", path @ ..] if (2..=4).contains(&path.len()) => {
            let cells: Option<Vec<_>> = path.iter().map(|word| number(word)).collect();
            Some(json!({"action":"path","cells":cells?}))
        }
        _ => None,
    }
}

fn search(s: &str) -> Option<Value> {
    let rest = ["search for ", "look for ", "find ", "search "]
        .iter()
        .find_map(|p| s.strip_prefix(p))?;
    for site in ["amazon", "youtube", "wikipedia", "google", "maps"] {
        let prefix = format!("{site} for ");
        let tail = format!(" on {site}");
        let suffix = format!(" at {site}");
        let query = if let Some(q) = rest.strip_prefix(&prefix) {
            q.to_string()
        } else if let Some((item, extra)) =
            rest.split_once(&tail).or_else(|| rest.split_once(&suffix))
        {
            let extra = extra.strip_prefix(".com").unwrap_or(extra);
            if !extra.is_empty() && !extra.starts_with(' ') {
                continue;
            }
            let modifier = strip(
                extra.trim(),
                &["that is ", "that's ", "which is ", "that are ", "in "],
            );
            let item = if site == "amazon" {
                strip(item, &["a ", "an ", "the "])
            } else {
                item
            };
            format!("{modifier} {item}").trim().to_owned()
        } else {
            continue;
        };
        let mut step = with_value("search", &query, 250)?;
        if site != "amazon" {
            step["site"] = json!(site);
        }
        return Some(step);
    }
    if s.starts_with("search for ") || s.starts_with("search the web for ") {
        let query = strip(rest, &["the web for "]);
        let mut step = with_value("search", query, 250)?;
        step["site"] = json!("google");
        return Some(step);
    }
    None
}

fn route(input: &str) -> Option<Value> {
    let input = input.trim();
    if input.len() > 10000 || input.chars().any(char::is_control) {
        return None;
    }
    // Strip only ASCII prefixes. Keep spelling, repetitions, spacing and
    // punctuation of dictated text and model questions intact.
    let mut text = input;
    for prefix in ["please ", "could you ", "can you ", "would you ", "please "] {
        if text
            .get(..prefix.len())
            .is_some_and(|s| s.eq_ignore_ascii_case(prefix))
        {
            text = text[prefix.len()..].trim_start();
        }
    }
    for (prefix, action, max) in [
        ("type ", "type", 1000),
        ("dictate ", "type", 1000),
        ("ask ", "ask", 2000),
        ("assist ", "assist", 2000),
    ] {
        if text
            .get(..prefix.len())
            .is_some_and(|s| s.eq_ignore_ascii_case(prefix))
        {
            return with_value(action, &text[prefix.len()..], max);
        }
    }
    let lower = text.to_lowercase();
    let s = lower.trim_end_matches(['.', '!', '?']).trim();
    if let Some(step) = single(s).or_else(|| search(s)) {
        return Some(step);
    }
    let app = strip(
        s,
        &["open the ", "launch the ", "open ", "launch ", "start "],
    );
    if app != s
        && matches!(
            app,
            "calculator" | "text editor" | "file manager" | "downloads folder" | "browser"
        )
    {
        return with_value("launch", app, 32);
    }
    // Bounded shortcut chains. Never infer text, Enter, clicks, app launches
    // or screen sharing as part of a chain. The UI reviews the entire plan.
    if s.contains(" then ") {
        let mut steps = Vec::new();
        for part in s.split(" then ") {
            let step = single(part.trim_end_matches(" and").trim_end_matches(',').trim())?;
            if steps.len() == 4
                || !((step["action"] == "key"
                    && matches!(
                        step["value"].as_str()?,
                        "select all"
                            | "copy"
                            | "paste"
                            | "bold"
                            | "italic"
                            | "underline"
                            | "save"
                            | "new tab"
                            | "address bar"
                            | "find"
                            | "home"
                            | "end"
                    ))
                    || step["action"] == "scroll up"
                    || step["action"] == "scroll down")
            {
                return None;
            }
            steps.push(step);
        }
        return Some(json!({"action":"sequence","steps":steps}));
    }
    if [
        "what ",
        "why ",
        "when ",
        "how ",
        "who ",
        "where ",
        "which ",
        "can you ",
        "could you ",
        "would you ",
        "explain ",
        "tell me ",
        "find ",
    ]
    .iter()
    .any(|p| input.to_lowercase().starts_with(p))
    {
        return with_value("ask", input, 2000);
    }
    None
}

/// # Safety
/// Input must be a live NUL-terminated UTF-8 string. The caller releases
/// a non-null result exactly once via command_free.
#[no_mangle]
pub unsafe extern "C" fn command_parse(input: *const c_char) -> *mut c_char {
    if input.is_null() {
        return std::ptr::null_mut();
    }
    CStr::from_ptr(input)
        .to_str()
        .ok()
        .and_then(route)
        .and_then(|value| CString::new(value.to_string()).ok())
        .map_or(std::ptr::null_mut(), CString::into_raw)
}

/// # Safety
/// Pass only a pointer returned by command_parse, once.
#[no_mangle]
pub unsafe extern "C" fn command_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn intent_boundaries() {
        assert_eq!(
            route("Could you please open a new tab?").unwrap()["value"],
            "new tab"
        );
        assert_eq!(
            route("type Hi THEN click!").unwrap()["value"],
            "Hi THEN click!"
        );
        assert_eq!(
            route("select everything and then copy it").unwrap()["steps"][1]["value"],
            "copy"
        );
        assert_eq!(
            route("find a cup on amazon that is red").unwrap()["value"],
            "red cup"
        );
        assert_eq!(
            route("search youtube for slow jazz").unwrap()["site"],
            "youtube"
        );
        for rejected in [
            "open cmd",
            "launch calculator; echo bad",
            "copy then click",
            "paste then enter",
            "move zero",
            "copy then copy then copy then copy then copy",
        ] {
            assert!(route(rejected).is_none(), "{rejected}");
        }
    }
}
