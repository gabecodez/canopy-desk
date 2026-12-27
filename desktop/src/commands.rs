//! Local, deterministic command routing. This language is never interpreted as
//! shell input. Model output has a separate, narrower validator in model.rs.
use serde_json::{json, Value};

const NUMBERS: [&str; 9] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];
pub const KEYS: &[&str] = &[
    "copy",
    "cut",
    "paste",
    "undo",
    "save",
    "find",
    "refresh",
    "select all",
    "new tab",
    "next tab",
    "previous tab",
    "reopen tab",
    "back",
    "forward",
    "zoom in",
    "zoom out",
    "reset zoom",
    "redo",
    "downloads",
    "history",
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

// Voice and typed shortcuts do not widen the screen agent's key schema.
pub const DIRECT_KEYS: &[&str] = &[
    "close tab",
    "close app",
    "bookmark page",
    "hard refresh",
    "next match",
    "previous match",
    "new document",
    "save as",
    "paste plain text",
    "previous field",
    "switch window",
    "previous word",
    "next word",
    "select previous word",
    "select next word",
    "start of line",
    "end of line",
    "select to start of line",
    "select to end of line",
    "start of document",
    "end of document",
];

pub(crate) fn number(word: &str) -> Option<usize> {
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

pub(crate) fn new_tab(phrase: &str) -> bool {
    matches!(
        phrase,
        "new tab"
            | "new tap"
            | "open a new tap"
            | "open a tab"
            | "create a new tab"
            | "open a fresh tab"
            | "open a new tab"
            | "open new tab"
            | "open another tab"
    )
}

fn single(s: &str) -> Option<Value> {
    match s {
        "hello canopy" | "hi canopy" | "hey canopy" | "hello" => {
            return with_value("local", "hello", 16)
        }
        "thank you" | "thanks canopy" | "thank you canopy" => {
            return with_value("local", "thanks", 16)
        }
        "how do i use the grid" | "grid help" => return with_value("local", "grid", 16),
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
        "show grade" | "show the grade" | "show grit" | "show grid please" | "bring up grid"
        | "show the grid" | "open the grid" | "bring up the grid" | "show mouse grid" => {
            "show grid"
        }
        "close the grid" | "hide the grid" | "dismiss the grid" => "hide grid",
        "select everything" | "select all text" | "highlight everything" => "select all",
        "copy that" | "copy it" | "copy the selection" => "copy",
        "paste it" | "paste that" => "paste",
        "undo that" | "undo the last change" => "undo",
        "save this" | "save the document" | "save my work" => "save",
        "switch to the next tab" | "go to the next tab" | "switch tabs" => "next tab",
        "switch to the previous tab" | "go to the previous tab" | "last tab" => "previous tab",
        "reopen the last tab" | "reopen closed tab" | "restore tab" | "undo close tab" => {
            "reopen tab"
        }
        "close this window" | "close window" | "close the window" | "close the app"
        | "close this app" | "close program" | "close this program" | "quit app"
        | "quit this app" | "close application" | "close current app" => "close app",
        "close this tab" | "close the current tab" => "close tab",
        "bookmark this page" | "add a bookmark" => "bookmark page",
        "reload without cache" | "force reload" => "hard refresh",
        "find next" | "next result" => "next match",
        "find previous" | "previous result" => "previous match",
        "create a new document" | "open a new document" => "new document",
        "save a copy" => "save as",
        "paste as plain text" | "paste without formatting" => "paste plain text",
        "next field" => "tab",
        "switch windows" | "switch apps" => "switch window",
        "word left" | "go back one word" => "previous word",
        "word right" | "go forward one word" => "next word",
        "select the previous word" | "highlight previous word" => "select previous word",
        "select the next word" | "highlight next word" => "select next word",
        "go to the start of the line" | "beginning of line" => "start of line",
        "go to the end of the line" => "end of line",
        "select to the start of the line" => "select to start of line",
        "select to the end of the line" => "select to end of line",
        "top of document" | "beginning of document" => "start of document",
        "bottom of document" => "end of document",
        "go back" | "go back a page" => "back",
        "go forward" | "go forward a page" => "forward",
        "show downloads" | "open downloads" => "downloads",
        "show history" | "show browser history" => "history",
        "make the page bigger" => "zoom in",
        "make the page smaller" => "zoom out",
        "actual size" | "reset the zoom" => "reset zoom",
        phrase if new_tab(phrase) => "new tab",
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
        "stop speaking" => "stop talking",
        "single click" | "left click" => "click",
        "clear all marks" => "clear marks",
        _ => s,
    };
    if matches!(
        cmd,
        "show grid"
            | "hide grid"
            | "stop"
            | "stop talking"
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
    if KEYS.contains(&key) || DIRECT_KEYS.contains(&key) {
        return with_value("key", key, 30);
    }
    // No supported command takes more than five words.
    let mut words = [""; 5];
    let mut len = 0;
    for word in cmd.split_whitespace() {
        *words.get_mut(len)? = word;
        len += 1;
    }
    match &words[..len] {
        ["scroll", dir, n, "times"] if matches!(*dir, "up" | "down") => {
            Some(json!({"action":format!("scroll {dir}"),"count":number(n)?}))
        }
        ["mark" | "return", slot] => Some(json!({"action":words[0],"slot":number(slot)?})),
        ["go", "to", "mark", slot] | ["return", "to", "mark", slot] => {
            Some(json!({"action":"return","slot":number(slot)?}))
        }
        ["tab", n] | ["switch" | "go", "to", "tab", n] => {
            with_value("key", &format!("tab {}", number(n)?), 5)
        }
        ["right" | "double", "click", n] | ["right" | "double", "click", "on", n] => {
            Some(json!({"action":format!("{} click",words[0]), "cell":number(n)?}))
        }
        ["move", "to", n]
        | ["zoom", "into" | "in", n]
        | ["click", "on", n]
        | ["move" | "zoom" | "click", n] => Some(json!({"action":words[0],"cell":number(n)?})),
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
        let query = if let Some(q) = rest
            .strip_prefix(site)
            .and_then(|s| s.strip_prefix(" for "))
        {
            q.to_string()
        } else if let Some((item, extra)) = [" on ", " at "].iter().find_map(|pre| {
            rest.match_indices(pre).find_map(|(i, _)| {
                rest[i + pre.len()..]
                    .strip_prefix(site)
                    .map(|extra| (&rest[..i], extra))
            })
        }) {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryMode {
    Command,
    Ask,
    Screen,
}

impl EntryMode {
    pub fn parse(self, input: &str) -> Option<Value> {
        let text = input.trim();
        match self {
            Self::Command => route(text),
            Self::Ask => route(&format!("ask {text}")),
            Self::Screen => route(&format!("assist {text}")),
        }
    }
}

// Keep direct controls and literal payloads out of intent inference. A
// politely phrased request can otherwise fall through to the question handler.
pub fn needs_guess(step: &Value, text: &str, uncertain: bool) -> bool {
    match step["action"].as_str() {
        Some("ask") => {
            let lower = text.to_ascii_lowercase();
            ["can you ", "could you ", "would you "]
                .iter()
                .any(|p| lower.starts_with(p))
        }
        Some("key") if matches!(step["value"].as_str(), Some("close app" | "close tab")) => false,
        Some("key" | "scroll up" | "scroll down" | "show grid" | "hide grid" | "zoom") => uncertain,
        Some("move" | "click" | "right click" | "double click") => {
            uncertain && step["cell"].is_number()
        }
        _ => false,
    }
}

// Explicit screen references take priority over installed app names. Ordinary
// "open Firefox", web addresses, grid numbers and dictation keep their routes.
fn article(s: &str) -> Option<Value> {
    let (verb, rest) = s.split_once(' ')?;
    let on = rest.starts_with("on ");
    let rest = strip(rest, &["on ", "up "]);
    let words = rest.split_whitespace();
    let named = words.clone().any(|w| {
        matches!(
            w,
            "article" | "story" | "headline" | "link" | "news" | "screen" | "page"
        )
    });
    let quoted = rest.starts_with(['"', '“']);
    let screen_request = match verb {
        "read" => true,
        "click" => on || named || quoted || words.count() >= 2,
        "open" => named || quoted || rest.starts_with("the one about "),
        _ => false,
    };
    if !screen_request || s.contains(" then ") {
        return None;
    }
    let mut step = with_value("article", s, 400)?;
    step["read"] = json!(verb == "read");
    Some(step)
}

pub fn route(input: &str) -> Option<Value> {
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
    if let Some(step) = single(s)
        .or_else(|| crate::browser::parse(s))
        .or_else(|| article(s))
        .or_else(|| search(s))
    {
        return Some(step);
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
    let app = strip(s, &["open up ", "open ", "launch ", "start ", "run "]);
    if app != s
        && app
            .chars()
            .all(|c| c.is_alphanumeric() || " .-+'()&".contains(c))
    {
        return with_value("launch", app, 120);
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
    .any(|p| {
        input
            .get(..p.len())
            .is_some_and(|s| s.eq_ignore_ascii_case(p))
    }) {
        return with_value("ask", input, 2000);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn article_and_close_commands_preserve_other_routes() {
        for phrase in [
            "click on the article about rail travel",
            "open the story about birds",
            "open “City Trees”",
            "click on City Trees",
            "click on Elections",
            "read me the top headline",
            "read what is on my screen",
        ] {
            let step = route(phrase).unwrap();
            assert_eq!(step["action"], "article", "{phrase}");
            assert_eq!(step["read"], phrase.starts_with("read"));
        }
        assert_eq!(route("close this program").unwrap()["value"], "close app");
        assert_eq!(route("open firefox").unwrap()["action"], "launch");
        assert_eq!(route("open nytimes.com").unwrap()["action"], "website");
        assert_eq!(route("open news dot com").unwrap()["action"], "website");
        assert_eq!(route("click on six").unwrap()["cell"], 6);
        assert_eq!(route("type open the story").unwrap()["action"], "type");
        assert!(route("click two then copy").is_none());
    }
    #[test]
    fn only_ambiguous_commands_need_inference() {
        for phrase in [
            "stop",
            "stop talking",
            "cancel",
            "type copy",
            "ask can you copy",
            "assist click here",
            "what is the capital of France",
            "open Firefox",
        ] {
            assert!(!needs_guess(&route(phrase).unwrap(), phrase, true));
        }
        for phrase in ["copy", "zoom five", "right click four", "scroll down"] {
            let step = route(phrase).unwrap();
            assert!(needs_guess(&step, phrase, true));
            assert!(!needs_guess(&step, phrase, false));
        }
        let phrase = "could you bring back that page I just closed";
        assert!(needs_guess(&route(phrase).unwrap(), phrase, false));
    }
    #[test]
    fn expanded_commands_have_stable_actions() {
        for &name in DIRECT_KEYS {
            assert_eq!(
                route(name),
                Some(json!({"action":"key","value":name})),
                "{name}"
            );
        }
        for (spoken, canonical) in [
            ("switch to tab four", "tab 4"),
            ("go to tab nine", "tab 9"),
            ("paste without formatting", "paste plain text"),
            ("find next", "next match"),
            ("zoom into five", "zoom 5"),
            ("move to two", "move 2"),
            ("click on one", "click 1"),
        ] {
            assert_eq!(route(spoken).unwrap(), route(canonical).unwrap());
        }
        assert_eq!(
            route("double click on five"),
            Some(json!({"action":"double click","cell":5}))
        );
        assert_eq!(
            route("right click 3"),
            Some(json!({"action":"right click","cell":3}))
        );
        for phrase in [
            "tab 10",
            "tab zero",
            "double click ten",
            "right click 0",
            "close tab then copy",
        ] {
            assert!(route(phrase).is_none(), "{phrase}");
        }
    }
    #[test]
    fn typed_requests_keep_the_selected_intent() {
        for phrase in [
            "open LibreOffice",
            "zoom 5",
            "select all then copy",
            "type Hi, Ana!",
        ] {
            let typed = EntryMode::Command.parse(phrase).unwrap();
            assert_eq!(Some(typed), route(phrase));
        }
        for (mode, action) in [(EntryMode::Ask, "ask"), (EntryMode::Screen, "assist")] {
            assert_eq!(
                mode.parse("  open Notes  ").unwrap(),
                json!({"action":action,"value":"open Notes"})
            );
            assert!(mode.parse(" ").is_none());
            assert!(mode.parse(&"a".repeat(2001)).is_none());
            assert!(mode.parse("first\nsecond").is_none());
        }
    }
    #[test]
    fn route_boundaries_and_search_modifiers() {
        assert_eq!(
            route("move one two three four").unwrap()["cells"],
            json!([1, 2, 3, 4])
        );
        assert!(route("move one two three four five").is_none());
        assert_eq!(route("find jazz at youtube").unwrap()["site"], "youtube");
        assert_eq!(
            route("look for a mug on amazon.com that is blue").unwrap()["value"],
            "blue mug"
        );
        assert_eq!(
            route("WHY are leaves green?").unwrap()["value"],
            "WHY are leaves green?"
        );
        assert!(route("ééééé").is_none());
    }

    #[test]
    fn browser_shortcuts_and_literal_text() {
        for phrase in [
            "open a new tab",
            "open a new tap",
            "next tab",
            "previous tab",
            "reopen closed tab",
            "go back",
            "go forward",
            "zoom in",
            "zoom out",
            "reset zoom",
            "show downloads",
            "show history",
        ] {
            assert_eq!(route(phrase).unwrap()["action"], "key", "{phrase}");
        }
        assert_eq!(
            route("New York Times dot com").unwrap()["value"],
            "https://nytimes.com/"
        );
        assert_eq!(
            route("type New York Times dot com").unwrap()["value"],
            "New York Times dot com"
        );
        assert_eq!(route("show the grade").unwrap()["action"], "show grid");
    }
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
        assert_eq!(
            route("Please open LibreOffice").unwrap()["value"],
            "libreoffice"
        );
        assert_eq!(
            route("Launch Something Unlisted").unwrap()["action"],
            "launch"
        );
        for rejected in [
            "open ../cmd",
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
