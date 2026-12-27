#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod apps;
mod article;
mod audio;
mod browser;
mod commands;
mod guide;
mod input;
mod instance;
mod model;
mod overlay;
mod ripple;
mod ui;

use anyhow::{anyhow, bail, ensure, Result};
use commands::EntryMode;
use eframe::egui::{self, ViewportCommand as View};
use enigo::{Enigo, Mouse};
use input::{Glide, Keys};
use overlay::{Area, Overlay};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

fn config() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".canopy-desk.json")
}
fn settings() -> Value {
    std::fs::read(config())
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .filter(Value::is_object)
        .unwrap_or(json!({}))
}
fn save(s: &Value) {
    if let Ok(data) = serde_json::to_vec_pretty(s) {
        let _ = std::fs::write(config(), data);
    }
}
fn later(ms: u64) -> Instant {
    Instant::now() + Duration::from_millis(ms)
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mic {
    Off,
    Opening,
    Hearing,
    Finishing,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Welcome,
    Bubble,
    Desk,
    Settings,
    Review,
}

enum Approval {
    Launch(Vec<apps::App>),
    Search(String),
    Website(String, String),
    Direct(Value, Option<(i32, i32)>),
    Model {
        article: Option<article::Task>,
        visual: bool,
        goal: String,
        api: Option<model::Api>,
    },
    Proposal(Value, (i32, i32)),
}
enum GuessSource {
    Typed,
    Spoken,
    // Preserve the ordinary recognition fallback when the model abstains.
    Retry { candidate: String, uncertain: bool },
}
enum Update {
    Apps(Vec<apps::App>),
    Refreshed(Vec<apps::App>, Option<String>),
    Captured,
    Progress(String),
    Installed,
    Warmed,
    Reply(Value),
    DirectPage(Value),
    Suggested(String, Result<Option<String>>, GuessSource),
    Error(String),
}
struct JobResult(u64, Update);

struct Desk {
    instance: instance::Instance,
    input: Enigo,
    screen: Area,
    overlay: Overlay,
    keys: Keys,
    shortcuts: Receiver<Keys>,
    binding: Arc<Mutex<(String, bool)>>,
    audio: audio::Audio,
    mic: Mic,
    controls: bool,
    tutorial: Option<u8>,
    lesson_voice: bool,
    settings_tab: usize,
    continuous: bool,
    hold: bool,
    speaking: bool,
    review_listen: bool,
    listen_at: Instant,
    grid: Option<Area>,
    marks: [Option<(i32, i32)>; 9],
    glide: Option<Glide>,
    impact: Option<ripple::Ripple>,
    wave: Option<ripple::Wave>,
    pending: Option<Approval>,
    review: String,
    selected: usize,
    return_page: Page,
    page: Page,
    previous: Option<Page>,
    prefs: Value,
    entry: String,
    entry_mode: EntryMode,
    focus_entry: bool,
    notice: String,
    response: String,
    catalog: Arc<[apps::App]>,
    preview: String,
    correction: Option<(EntryMode, String)>,
    mode: usize,
    custom: model::Api,
    approved_api: Option<model::Api>,
    approved_pointer: Option<(i32, i32)>,
    transparent: bool,
    capturing: bool,
    mascot_tip: Option<(i32, i32)>,
    layout: ui::PanelLayout,
    engine: Arc<Mutex<model::Engine>>,
    ready: bool,
    warm: bool,
    goal: String,
    article: Option<article::Task>,
    history: Vec<Value>,
    visual: bool,
    tx: Sender<JobResult>,
    rx: Receiver<JobResult>,
    serial: u64,
    stop: Arc<AtomicBool>,
    busy: bool,
    guessing: bool,
    queue: std::collections::VecDeque<Value>,
    next: Instant,
    after_visual: bool,
    smoke: bool,
    started: Instant,
    smoke_stage: usize,
    dragging: bool,
}

fn screen_point(screen: Area, x: u64, y: u64) -> (i32, i32) {
    (
        screen.0 + (x as i32 * (screen.2 - 1) + 500) / 1000,
        screen.1 + (y as i32 * (screen.3 - 1) + 500) / 1000,
    )
}

fn target_point(step: &Value, screen: Area) -> Option<(i32, i32)> {
    Some(screen_point(
        screen,
        step["x"].as_u64()?,
        step["y"].as_u64()?,
    ))
}

// Preview the same pixel coordinates that execute() will use.
fn describe_step(step: &Value, screen: Area) -> String {
    let action = step["action"].as_str().unwrap_or_default();
    if let Some((x, y)) = target_point(step, screen) {
        return format!("{action} at ({x}, {y})");
    }
    match action {
        "type" => format!("Type “{}”", step["value"].as_str().unwrap_or_default()),
        "key" => format!("Press {}", step["value"].as_str().unwrap_or_default()),
        _ => action.into(),
    }
}

fn listen_at_launch(prefs: &Value, smoke: bool) -> bool {
    !smoke && prefs["guided_setup"] == true && prefs["listen_on_start"] != false
}

fn initial_page(prefs: &Value, smoke: bool) -> Page {
    if !smoke && prefs["guided_setup"] != true {
        Page::Welcome
    } else if prefs["floating"] == false {
        Page::Desk
    } else {
        Page::Bubble
    }
}

fn approvals(prefs: &Value, sensitive: bool) -> bool {
    if sensitive {
        prefs["review_sensitive"] != false
    } else {
        prefs["review_voice"] == true
    }
}

impl Desk {
    fn new(ctx: &egui::Context, smoke: bool, instance: instance::Instance) -> Result<Self> {
        let input = Enigo::new(&enigo::Settings {
            linux_delay: 2,
            ..Default::default()
        })?;
        let (w, h) = input.main_display()?;
        let mut prefs = if smoke { json!({}) } else { settings() };
        if (prefs["setup_done"] != true && prefs["talk_key"] == "F8")
            || !input::BUTTONS.contains(&prefs["talk_key"].as_str().unwrap_or(""))
        {
            prefs["talk_key"] = json!(input::DEFAULT_TALK);
        }
        let binding = Arc::new(Mutex::new((
            prefs["talk_key"].as_str().unwrap().to_owned(),
            prefs["function_keys"] == true,
        )));
        let (notify, shortcuts) = mpsc::channel();
        let key = binding.clone();
        let wake = ctx.clone();
        thread::spawn(move || {
            let Some(device) = device_query::DeviceState::checked_new() else {
                return;
            };
            let mut prev = Keys::default();
            let mut modifier = input::Modifier::default();
            loop {
                let now = {
                    let binding = key.lock().unwrap();
                    input::poll(&device, &binding.0, binding.1, &mut modifier)
                };
                if now.approve != prev.approve || now.talk != prev.talk || now.stop != prev.stop {
                    if notify.send(now).is_err() {
                        break;
                    }
                    wake.request_repaint();
                }
                prev = now;
                thread::sleep(Duration::from_millis(14));
            }
        });
        let (tx, rx) = mpsc::channel();
        let index = tx.clone();
        thread::spawn(move || {
            let _ = index.send(JobResult(0, Update::Apps(apps::discover())));
        });
        let ready = model::installed();
        let page = initial_page(&prefs, smoke);
        Ok(Self {
            instance,
            input,
            screen: Area(0, 0, w, h),
            overlay: Overlay::new()?,
            keys: Keys::default(),
            shortcuts,
            binding,
            audio: audio::Audio::new(
                !smoke && prefs["natural_voice"] != false && prefs["read_aloud"] != false,
                ctx.clone(),
            ),
            mic: Mic::Off,
            controls: false,
            tutorial: None,
            lesson_voice: false,
            settings_tab: 0,
            continuous: listen_at_launch(&prefs, smoke),
            hold: false,
            speaking: false,
            review_listen: false,
            listen_at: Instant::now(),
            grid: None,
            marks: [None; 9],
            glide: None,
            impact: None,
            wave: None,
            pending: None,
            review: String::new(),
            selected: 0,
            return_page: page,
            page,
            previous: None,
            prefs,
            entry: String::new(),
            entry_mode: EntryMode::Command,
            focus_entry: false,
            notice: String::new(),
            response: String::new(),
            catalog: Arc::default(),
            preview: String::new(),
            correction: None,
            mode: 0,
            custom: model::Api::default(),
            approved_api: None,
            approved_pointer: None,
            transparent: false,
            capturing: false,
            mascot_tip: None,
            layout: ui::PanelLayout::default(),
            engine: Arc::default(),
            ready,
            warm: false,
            goal: String::new(),
            article: None,
            history: vec![],
            visual: false,
            tx,
            rx,
            serial: 1,
            stop: Arc::default(),
            busy: false,
            guessing: false,
            queue: Default::default(),
            next: Instant::now(),
            after_visual: false,
            smoke,
            started: Instant::now(),
            smoke_stage: 0,
            dragging: false,
        })
    }
    fn persist(&self) {
        if !self.smoke {
            save(&self.prefs);
        }
    }
    fn motion(&self) -> bool {
        self.prefs["motion"] != false
    }
    fn button(&self) -> &str {
        self.prefs["talk_key"]
            .as_str()
            .unwrap_or(input::DEFAULT_TALK)
    }
    fn approval_key(&self) -> &'static str {
        if self.prefs["function_keys"] == true {
            "F9"
        } else {
            "Ctrl+Space"
        }
    }
    fn finish_setup(&mut self) {
        self.leave_lesson();
        if self.prefs["guided_setup"] == true {
            self.tutorial = None;
            self.page = Page::Settings;
            return;
        }
        self.prefs["guided_setup"] = json!(true);
        self.prefs["setup_done"] = json!(true);
        self.persist();
        self.page = initial_page(&self.prefs, self.smoke);
        self.continuous = listen_at_launch(&self.prefs, self.smoke);
        self.tutorial = None;
    }

    fn listen_for_controls(&mut self, reviewing: bool) {
        if self.smoke || self.speaking {
            return;
        }
        self.controls = true;
        self.hold = false;
        self.mic = Mic::Opening;
        self.preview.clear();
        self.audio.submit(audio::Job::Controls { reviewing });
    }
    fn cancel_controls(&mut self) {
        if self.controls {
            self.audio.cancel();
            self.controls = false;
            self.mic = Mic::Off;
        }
    }

    fn end_voice(&mut self) {
        if std::mem::take(&mut self.guessing) {
            self.stop.store(true, Relaxed);
            self.stop = Arc::default();
            self.serial += 1;
            self.busy = false;
            self.notice.clear();
            self.correction = None;
        }
        self.controls = false;
        self.audio.cancel();
        self.preview.clear();
        self.mic = Mic::Off;
        self.speaking = false;
        self.review_listen = false;
        self.continuous = false;
    }
    fn stop(&mut self) {
        self.overlay.restore_cursor();
        self.capturing = false;
        self.stop.store(true, Relaxed);
        self.stop = Arc::default();
        self.serial += 1;
        self.correction = None;
        self.history.clear();
        self.goal.clear();
        self.article = None;
        self.review.clear();
        self.end_voice();
        self.queue.clear();
        self.approved_pointer = None;
        self.approved_api = None;
        self.glide = None;
        self.impact = None;
        self.wave = None;
        self.grid = None;
        self.busy = false;
        self.after_visual = false;
        self.visual = false;
        self.response.clear();
        if self.pending.take().is_some() {
            self.page = self.return_page;
        }
        self.notice = "Stopped".into();
    }
    fn available(&self) -> bool {
        self.pending.is_none()
            && !self.busy
            && !self.after_visual
            && !self.visual
            && !self.speaking
            && self.queue.is_empty()
            && self.glide.is_none()
            && self.impact.is_none()
            && self.mic == Mic::Off
    }
    fn start(&mut self, hold: bool) {
        if self.speaking {
            self.audio.cancel();
            self.speaking = false;
        }
        if !self.available() {
            return;
        }
        self.hold = hold;
        self.mic = Mic::Opening;
        self.preview.clear();
        self.audio.submit(audio::Job::Listen {
            hold,
            pointer: self.prefs["pointer"] == true,
            apps: Arc::clone(&self.catalog),
        });
    }
    fn toggle(&mut self) {
        if self.continuous || self.mic != Mic::Off || self.busy || self.pending.is_some() {
            self.stop();
        } else {
            self.notice.clear();
            self.continuous = true;
            self.start(false);
        }
    }
    fn keys(&mut self, now: Keys) -> Result<()> {
        let old = self.keys;
        self.keys = now;
        if self.page == Page::Welcome {
            if now.stop && !old.stop && self.tutorial.is_some() {
                self.leave_lesson();
            }
            return Ok(());
        }
        if now.stop {
            if !old.stop {
                self.stop();
            }
            return Ok(());
        }
        if !cfg!(target_os = "linux") && now.approve && !old.approve {
            return self.approve();
        }
        if self.page == Page::Settings {
            return Ok(());
        }
        if now.talk && !old.talk {
            if self.pending.is_some() {
                if self.speaking || self.review_listen {
                    self.review_listen = true;
                } else {
                    self.listen_for_controls(true);
                }
                return Ok(());
            }
            if self.visual {
                self.stop();
            }
            if self.continuous {
                self.stop();
            } else if self.prefs["activation"] == "continuous" {
                self.toggle();
            } else {
                self.notice.clear();
                self.start(self.prefs["activation"] != "tap");
            }
        }
        if !now.talk && old.talk && self.hold && matches!(self.mic, Mic::Opening | Mic::Hearing) {
            self.audio.control.cancel();
            self.mic = Mic::Finishing;
        }
        Ok(())
    }
    // Prompts are fixed local phrases, never the contents of a user's request.
    // Keep the approval recognizer closed through playback and its audio tail.
    fn cue(&mut self, line: &'static str) -> bool {
        if self.smoke || self.prefs["read_aloud"] == false || self.speaking {
            return false;
        }
        self.cancel_controls();
        self.speaking = true;
        self.audio.submit(audio::Job::Say(
            line.into(),
            false,
            self.prefs["natural_voice"] != false,
        ));
        true
    }
    fn cancel_review_audio(&mut self) {
        self.review_listen = false;
        self.cancel_controls();
        if self.speaking {
            self.audio.cancel();
            self.speaking = false;
        }
    }
    fn ask(&mut self, approval: Approval, description: String) {
        if self.page != Page::Review {
            self.return_page = self.page;
        }
        self.page = Page::Review;
        self.pending = Some(approval);
        self.review = description;
        self.cancel_review_audio();
        let choose = matches!(self.pending, Some(Approval::Launch(_)));
        self.selected = if choose { usize::MAX } else { 0 };
        let close =
            matches!(&self.pending,Some(Approval::Direct(step,_)) if step["value"]=="close app");
        let line = if choose {
            guide::CHOOSE
        } else if !self.continuous {
            guide::MANUAL
        } else if close {
            guide::CLOSE
        } else {
            guide::REVIEW
        };
        if self.cue(line) {
            self.review_listen = self.continuous;
        } else if self.continuous {
            self.listen_for_controls(true);
        }
    }
    fn edit_request(&mut self) {
        if !self.entry.is_empty() {
            return;
        }
        let Some((mode, text)) = self.correction.take() else {
            return;
        };
        self.stop();
        self.entry_mode = mode;
        self.entry = text;
        self.page = Page::Desk;
        self.focus_entry = true;
        self.notice = if mode == EntryMode::Screen {
            "Edit the goal to start a new task. Check your sharing settings before sending."
        } else {
            "Edit your request, then press Enter to send."
        }
        .into();
    }
    fn dismiss(&mut self) {
        self.cancel_review_audio();
        self.correction = None;
        self.pending = None;
        self.page = self.return_page;
        self.visual = false;
        self.article = None;
        self.notice = "Skipped".into();
        self.listen_at = later(250);
    }
    fn approve(&mut self) -> Result<()> {
        if matches!(self.pending, Some(Approval::Launch(_))) && self.selected == usize::MAX {
            return Ok(());
        }
        let Some(approval) = self.pending.take() else {
            return Ok(());
        };
        self.cancel_review_audio();
        self.page = self.return_page;
        self.correction = None;
        self.listen_at = later(450);
        self.perform(approval)
    }
    fn perform(&mut self, approval: Approval) -> Result<()> {
        match approval {
            Approval::Launch(list) => {
                let app = list
                    .get(self.selected)
                    .ok_or_else(|| anyhow!("Pick an application"))?;
                self.grid = None;
                app.launch()?;
                self.notice = format!("Opened {}", app.name);
            }
            Approval::Website(url, browser) => {
                self.grid = None;
                browser::open(&url, &browser)?;
                self.notice = if url == "about:blank" {
                    format!("New tab in {browser}")
                } else {
                    format!("Opened {url}")
                };
            }
            Approval::Search(url) => {
                open::that_detached(url)?;
                self.notice = "Search opened".into();
            }
            Approval::Direct(step, position) => {
                self.approved_pointer = position;
                self.enqueue(step, 360)?;
            }
            Approval::Model {
                visual,
                goal,
                api,
                article,
            } => {
                self.article = article;
                self.approved_api = api;
                self.goal = goal;
                self.history.clear();
                self.visual = visual;
                self.request_model()?;
            }
            Approval::Proposal(step, pos) => {
                self.approved_pointer = Some(pos);
                self.history.push(step.clone());
                self.after_visual = self.article != Some(article::Task::Open);
                if self.article == Some(article::Task::Read) {
                    self.article = Some(article::Task::Body);
                } else if !self.after_visual {
                    self.notice.clear();
                    self.visual = false;
                    self.article = None;
                }
                self.enqueue(step, 450)?;
            }
        }
        Ok(())
    }
    fn hear(&mut self, event: audio::Event) -> Result<()> {
        if self.page == Page::Welcome {
            self.lesson_event(event);
            return Ok(());
        }
        match event {
            audio::Event::Control(word) => {
                use audio::VoiceControl::*;
                let reviewing = self.controls && self.pending.is_some();
                self.cancel_controls();
                match word {
                    Some(Stop) => self.stop(),
                    Some(Quiet) => {
                        self.speaking = false;
                        self.listen_at = later(300);
                        self.notice = "Speech stopped".into();
                    }
                    Some(Approve)
                        if reviewing && matches!(self.pending, Some(Approval::Launch(_))) =>
                    {
                        self.listen_for_controls(true);
                    }
                    Some(Approve) if reviewing => self.approve()?,
                    Some(Skip) if reviewing => self.dismiss(),
                    _ => (),
                }
            }
            audio::Event::Started => {
                if self.mic == Mic::Opening {
                    self.mic = Mic::Hearing;
                }
            }
            audio::Event::Preview(text) => {
                if self.mic == Mic::Hearing {
                    self.preview = text;
                }
            }
            audio::Event::Spoke => {
                self.speaking = false;
                self.listen_at = later(if self.pending.is_some() { 320 } else { 180 });
            }
            audio::Event::Error(e) => {
                self.controls = false;
                self.preview.clear();
                if !self.speaking {
                    self.continuous = false;
                    self.review_listen = false;
                } else {
                    self.listen_at = later(320);
                }
                self.mic = Mic::Off;
                self.speaking = false;
                self.notice = e;
            }
            audio::Event::Heard(text, uncertain, original) => {
                self.preview.clear();
                self.mic = Mic::Off;
                self.listen_at = later(45);
                if text.is_empty() {
                    return Ok(());
                }
                self.submit(&text, uncertain, original.as_deref())?;
            }
        }
        Ok(())
    }
    fn send_entry(&mut self) {
        if self.entry.trim().is_empty()
            || self.busy
            || self.pending.is_some()
            || self.transparent
            || self.glide.is_some()
            || self.impact.is_some()
            || !self.queue.is_empty()
            || self.visual
        {
            return;
        }
        // Switching input sources must not reset a partially zoomed grid.
        self.end_voice();
        self.response.clear();
        let Some(step) = self.entry_mode.parse(&self.entry) else {
            if self.entry_mode == EntryMode::Command
                && self.try_guess(self.entry.clone(), GuessSource::Typed)
            {
                return;
            }
            self.notice = match self.entry_mode {
                EntryMode::Command => {
                    "Try “open Notes” or “show grid”. For other directions, choose Screen task."
                }
                _ => "Use one line of up to 2,000 characters.",
            }
            .into();
            return;
        };
        let text = std::mem::take(&mut self.entry);
        if let Err(error) = self.dispatch(text.trim(), step, false, false) {
            self.notice = error.to_string();
            self.entry = text;
        } else if self.page == Page::Settings {
            // Keep the request while the user sets up a model.
            self.entry = text;
        }
    }
    fn try_guess(&mut self, text: String, source: GuessSource) -> bool {
        let spoken = !matches!(source, GuessSource::Typed);
        if self.smoke
            || self.busy
            || !self.ready
            || self.prefs["suggest"] == false
            || (spoken && self.prefs["pointer"] == true)
            || text.len() > 256
            || !text.chars().any(char::is_alphabetic)
            || matches!(
                text.trim(),
                "[unk]"
                    | "um"
                    | "uh"
                    | "the"
                    | "a"
                    | "approve"
                    | "reject"
                    | "disapprove"
                    | "no"
                    | "skip"
                    | "not approved"
                    | "not approve"
            )
            || text.chars().any(char::is_control)
        {
            return false;
        }
        let engine = self.engine.clone();
        let stop = self.stop.clone();
        let grid = self.grid.is_some();
        self.guessing = true;
        self.notice = "Checking for a matching command on this device…".into();
        if self.continuous {
            self.listen_for_controls(false);
        }
        self.job(move || {
            let alternative = match &source {
                GuessSource::Retry { candidate, .. } if candidate.len() <= 256 => {
                    Some(candidate.as_str())
                }
                _ => None,
            };
            let api = engine.lock().unwrap().start(&stop);
            ensure!(!stop.load(Relaxed), "Stopped");
            let guess = api.and_then(|api| model::suggest(&api, &text, alternative, grid));
            Ok(Update::Suggested(text, guess, source))
        });
        true
    }
    fn submit(&mut self, text: &str, uncertain: bool, original: Option<&str>) -> Result<()> {
        let Some(step) = commands::route(text) else {
            self.correction = (!text.is_empty() && self.prefs["pointer"] != true)
                .then(|| (EntryMode::Command, text.into()));
            if !self.try_guess(text.into(), GuessSource::Spoken) {
                self.notice = if !self.ready
                    && self.prefs["suggest"] != false
                    && self.prefs["pointer"] != true
                {
                    "Please try again. Install Qwen in Settings for command suggestions.".into()
                } else {
                    format!("Unrecognized · {text}")
                };
                if !self.continuous && text.split_whitespace().count() > 1 {
                    self.cue(guide::RETRY);
                }
            }
            return Ok(());
        };
        if commands::needs_guess(&step, text, uncertain)
            && self.try_guess(
                original.unwrap_or(text).into(),
                GuessSource::Retry {
                    candidate: text.into(),
                    uncertain,
                },
            )
        {
            return Ok(());
        }
        self.dispatch(text, step, uncertain, true)
    }
    fn dispatch(&mut self, text: &str, step: Value, uncertain: bool, spoken: bool) -> Result<()> {
        self.correction = None;
        let action = step["action"].as_str().unwrap_or("");
        if matches!(action, "stop" | "cancel") {
            self.stop();
            return Ok(());
        }
        if action == "stop talking" {
            if self.speaking {
                self.audio.cancel();
                self.speaking = false;
            }
            self.notice = "Speech stopped".into();
            return Ok(());
        }
        self.response.clear();
        if spoken
            && self.prefs["pointer"] == true
            && !matches!(
                action,
                "zoom"
                    | "move"
                    | "path"
                    | "click"
                    | "right click"
                    | "double click"
                    | "mark"
                    | "return"
                    | "clear marks"
                    | "show grid"
                    | "hide grid"
                    | "scroll up"
                    | "scroll down"
                    | "stop"
                    | "cancel"
            )
        {
            self.notice = "Pointer focus is on".into();
            return Ok(());
        }
        let tentative = uncertain
            && (matches!(action, "website" | "launch" | "move" | "path")
                || (matches!(action, "click" | "right click" | "double click")
                    && step["cell"].is_number())
                || (action == "key"
                    && matches!(step["value"].as_str(), Some("new tab" | "new window"))));
        let closing =
            action == "key" && matches!(step["value"].as_str(), Some("close app" | "close tab"));
        let review = tentative
            || closing
            || (uncertain && action == "article")
            || approvals(
                &self.prefs,
                matches!(action, "assist" | "article") || (action == "ask" && self.mode != 0),
            );
        if uncertain && !review && !matches!(action, "show grid" | "hide grid" | "zoom" | "local") {
            self.notice = "Please say that again".into();
            if spoken {
                self.cue(guide::RETRY);
            }
            if self.prefs["pointer"] != true {
                self.correction = Some((EntryMode::Command, text.into()));
            }
            return Ok(());
        }
        let value = step["value"].as_str().unwrap_or("");
        self.notice = text.to_owned();
        match action {
            "launch" => {
                self.correction = Some((EntryMode::Command, text.into()));
                let choices = apps::matches(&self.catalog, value);
                if choices.is_empty() {
                    self.refresh_apps(Some(value.into()));
                } else {
                    self.offer_apps(value, choices)?;
                }
            }
            "local" => {
                let now = chrono::Local::now();
                self.reply(match value {
                    "hello" => guide::LINES[4].into(),
                    "thanks" => guide::LINES[5].into(),
                    "grid" => guide::LINES[6].into(),
                    "clock" => now.format("It’s %I:%M %p").to_string(),
                    "date" => now.format("%A, %B %d, %Y").to_string(),
                    _ => guide::LINES[7].into(),
                });
            }
            "website" => {
                let browser = step["browser"].as_str().unwrap_or_default();
                let request = Approval::Website(value.into(), browser.into());
                if review {
                    let destination = if browser.is_empty() {
                        "your browser"
                    } else {
                        browser
                    };
                    self.correction = Some((EntryMode::Command, text.into()));
                    let prompt = if value == "about:blank" {
                        format!("Open a new tab in {destination}?")
                    } else {
                        format!("Open {value} in {destination}?")
                    };
                    self.ask(request, prompt);
                } else {
                    self.perform(request)?;
                }
            }
            "search" => {
                self.correction = Some((EntryMode::Command, text.into()));
                let (url, site, key) = match step["site"].as_str() {
                    Some("maps") => (
                        "https://www.google.com/maps/search/?api=1",
                        "Google Maps",
                        "query",
                    ),
                    Some("google") => ("https://www.google.com/search", "Google", "q"),
                    Some("wikipedia") => (
                        "https://en.wikipedia.org/w/index.php",
                        "Wikipedia",
                        "search",
                    ),
                    Some("youtube") => {
                        ("https://www.youtube.com/results", "YouTube", "search_query")
                    }
                    _ => ("https://www.amazon.com/s", "Amazon", "k"),
                };
                let mut url = url::Url::parse(url)?;
                url.query_pairs_mut().append_pair(key, value);
                if review {
                    self.ask(
                        Approval::Search(url.into()),
                        format!("Search {site} in your browser?\n\n{value}"),
                    );
                } else {
                    open::that_detached(url.as_str())?;
                    self.correction = None;
                    self.notice = format!("Opened {site}");
                }
            }
            "article" => {
                self.grid = None;
                if !self.ready {
                    self.notice =
                        "Install Qwen in Settings to read or open visible articles.".into();
                    return Ok(());
                }
                let read = step["read"] == true;
                let task = article::Task::for_request(read, value);
                let request = Approval::Model {
                    visual: true,
                    goal: value.into(),
                    api: None,
                    article: Some(task),
                };
                if !review {
                    return self.perform(request);
                }
                self.correction = Some((EntryMode::Command, text.into()));
                let scope = if task == article::Task::Body {
                    "Canopy will read the visible text."
                } else if read {
                    "Canopy can open one matching headline and read the visible page."
                } else {
                    "Canopy will look for a matching headline or link."
                };
                self.ask(
                    request,
                    format!("Let local Qwen see your screen?\n\n{text}\n\n{scope}"),
                );
            }
            "ask" | "assist" => {
                ensure!(
                    self.mode == 0 || self.prefs["local_only"] == false,
                    "Local-only AI is enabled"
                );
                self.grid = None;
                self.impact = None;
                let visual = action == "assist";
                if self.mode == 0 && !self.ready {
                    if !self.continuous {
                        self.settings_tab = 2;
                        self.page = Page::Settings;
                    }
                    self.notice = "Questions need Qwen. Download it in Settings.".into();
                    return Ok(());
                }
                if self.mode > 0 {
                    self.custom.check(self.mode == 1)?;
                }
                let request = Approval::Model {
                    article: None,
                    visual,
                    goal: value.into(),
                    api: (self.mode != 0).then(|| self.custom.clone()),
                };
                if !review {
                    return self.perform(request);
                }
                self.correction = Some((
                    if visual {
                        EntryMode::Screen
                    } else {
                        EntryMode::Ask
                    },
                    value.into(),
                ));
                let target = if self.mode == 0 {
                    "on-device Qwen"
                } else {
                    &self.custom.url
                };
                let question = if visual {
                    let review = if approvals(&self.prefs, false) {
                        "Review each step."
                    } else {
                        "Moves and scrolling run automatically. Review clicks, typing and keystrokes."
                    };
                    format!("Share your screen, task and action history with {target} for up to 12 steps? {review}")
                } else {
                    format!("Send this question to {target}?")
                };
                self.ask(request, format!("{question}\n\n{value}"));
            }
            _ if review => {
                if self.prefs["pointer"] != true || !spoken {
                    self.correction = Some((EntryMode::Command, text.into()));
                }
                let pos = if matches!(
                    action,
                    "click"
                        | "right click"
                        | "double click"
                        | "scroll up"
                        | "scroll down"
                        | "mark"
                        | "sequence"
                ) && step.get("cell").is_none()
                {
                    Some(self.input.location()?)
                } else {
                    None
                };
                let mut detail = if closing {
                    if value == "close app" {
                        "Close the focused app? Switch to the window you want to close before approving.".to_string()
                    } else {
                        "Close the current tab in the focused app?".to_string()
                    }
                } else if action == "sequence" {
                    format!("Run these steps in the focused app?\n{text}")
                } else if uncertain {
                    format!("Did you mean this command?\n{text}")
                } else {
                    format!("Run this command?\n{text}")
                };
                if let Some((x, y)) = pos {
                    detail.push_str(&format!("\nPointer at {x}, {y}"));
                }
                self.ask(Approval::Direct(step, pos), detail);
            }
            _ => {
                let switch_app = !spoken
                    && step.get("cell").is_none()
                    && matches!(
                        action,
                        "key"
                            | "sequence"
                            | "type"
                            | "click"
                            | "double click"
                            | "right click"
                            | "scroll up"
                            | "scroll down"
                            | "mark"
                    );
                self.enqueue(step, if switch_app { 1800 } else { 0 })?;
            }
        }
        Ok(())
    }
    fn refresh_apps(&mut self, query: Option<String>) {
        self.notice = "Checking installed apps…".into();
        self.job(move || Ok(Update::Refreshed(apps::discover(), query)));
    }
    fn offer_apps(&mut self, query: &str, choices: Vec<apps::App>) -> Result<()> {
        if choices.is_empty()
            && self.ready
            && query.split_whitespace().count() >= 2
            && self
                .correction
                .as_ref()
                .is_some_and(|(_, s)| s.to_lowercase().starts_with("open "))
        {
            // An unquoted title may look like a program name. Confirm a
            // switch to screen access before looking outside the app catalog.
            self.ask(Approval::Model{visual:true,goal:format!("open {query}"),api:None,article:Some(article::Task::Open)},
                format!("No app matched “{query}”. Look for that headline on this screen with local Qwen?"));
        } else if choices.is_empty() {
            self.notice = format!("App not found · {query}");
        } else if choices.len() == 1 {
            self.grid = None;
            choices[0].launch()?;
            self.correction = None;
            self.notice = format!("Opened {}", choices[0].name);
        } else {
            self.ask(
                Approval::Launch(choices),
                format!("Choose an app matching “{query}”."),
            );
        }
        Ok(())
    }
    fn enqueue(&mut self, step: Value, delay: u64) -> Result<()> {
        if delay == 1800 {
            self.notice = "Switch to your target app".into();
        }
        if let Some(steps) = step["steps"].as_array() {
            self.queue.extend(steps.iter().cloned());
        } else if step["action"] == "type" {
            let text = step["value"]
                .as_str()
                .unwrap_or("")
                .chars()
                .collect::<Vec<_>>();
            for block in text.chunks(12) {
                self.queue
                    .push_back(json!({"action":"type","value":block.iter().collect::<String>()}));
            }
        } else {
            self.queue.push_back(step);
        }
        if self.continuous
            && !self.controls
            && (self.queue.len() > 1
                || self.queue.front().is_some_and(|s| {
                    matches!(
                        s["action"].as_str(),
                        Some("move" | "click" | "right click" | "double click" | "path" | "return")
                    )
                }))
        {
            self.listen_for_controls(false);
        }
        self.next = later(delay);
        Ok(())
    }
    fn glide(&mut self, to: (i32, i32), click: Option<String>) -> Result<()> {
        ensure!(
            self.screen.contains(to),
            "The target is outside the main display"
        );
        self.grid = None;
        self.impact = None;
        self.wave = None;
        let home = match self.mascot_tip.filter(|&p| self.screen.contains(p)) {
            Some(tip) => tip,
            None => self.input.location()?,
        };
        self.glide = Some(Glide::new(home, to, click, self.motion()));
        Ok(())
    }
    fn execute(&mut self, ctx: &egui::Context, step: &Value) -> Result<()> {
        let a = step["action"].as_str().unwrap_or("");
        if let Some(n) = step["cell"].as_u64() {
            let rect = self
                .grid
                .ok_or_else(|| anyhow!("Say “show grid” first"))?
                .cell(n);
            if a == "zoom" {
                ensure!(rect.2.min(rect.3) >= 36, "Already zoomed in");
                self.grid = Some(rect);
            } else {
                self.glide(
                    rect.center(),
                    matches!(a, "click" | "double click" | "right click").then(|| a.to_owned()),
                )?;
            }
            return Ok(());
        }
        if let Some(pos) = target_point(step, self.screen) {
            return self.glide(pos, (a != "move").then(|| a.to_owned()));
        }
        if matches!(a, "click" | "double click" | "right click") {
            let target = match self.approved_pointer {
                Some(pos) => pos,
                None => self.input.location()?,
            };
            return self.glide(target, Some(a.into()));
        }
        if matches!(a, "type" | "key") {
            ensure!(
                !ctx.input(|i| i.focused),
                "Focus the target app first, then try again"
            );
        }
        if matches!(a, "scroll up" | "scroll down" | "mark") {
            if let Some(pos) = self.approved_pointer {
                input::move_to(&mut self.input, pos)?;
            }
        }
        match a {
            "show grid" => self.grid = Some(self.screen),
            "hide grid" => self.grid = None,
            "path" => {
                let mut r = self.screen;
                for n in step["cells"].as_array().unwrap() {
                    r = r.cell(n.as_u64().unwrap());
                }
                self.glide(r.center(), None)?;
            }
            "mark" | "return" => {
                let index = step["slot"].as_u64().unwrap() as usize - 1;
                if a == "mark" {
                    self.marks[index] = Some(self.input.location()?);
                } else {
                    self.glide(
                        self.marks[index].ok_or_else(|| anyhow!("Mark that spot first"))?,
                        None,
                    )?;
                }
            }
            "clear marks" => self.marks.fill(None),
            _ => {
                self.grid = None;
                input::execute(&mut self.input, step)?;
            }
        }
        Ok(())
    }
    fn tick(&mut self, ctx: &egui::Context) -> Result<()> {
        if self.instance.requested() {
            ctx.send_viewport_cmd(View::Minimized(false));
            ctx.send_viewport_cmd(View::Visible(true));
            self.previous = None;
            if self.page == Page::Bubble && (self.available() || self.mic == Mic::Hearing) {
                self.page = Page::Desk;
            }
        }
        while let Ok(keys) = self.shortcuts.try_recv() {
            self.keys(keys)?;
        }
        while let Ok((id, event)) = self.audio.rx.try_recv() {
            if id == self.audio.id {
                self.hear(event)?;
            }
        }
        while let Ok(JobResult(id, update)) = self.rx.try_recv() {
            if id != self.serial && id != 0 {
                continue;
            }
            self.update_job(update)?;
        }
        #[cfg(target_os = "linux")]
        if self
            .overlay
            .approval_key(self.pending.is_some(), self.prefs["function_keys"] == true)?
        {
            self.approve()?;
        }
        if self.page == Page::Welcome {
            self.lesson_tick();
            self.wave = None;
            self.overlay.show(ctx, None, None, None, None, None)?;
            return Ok(());
        }
        if self.impact.as_ref().is_some_and(|wave| wave.finished()) {
            self.impact = None;
        }
        let mut traveling = None;
        if self.wave.as_ref().is_some_and(ripple::Wave::finished) {
            self.wave = None;
        }
        let bounce = self.impact.as_ref().map(ripple::Ripple::bounce);
        if let Some(point) = bounce {
            traveling = Some(point);
        } else if let Some(glide) = &mut self.glide {
            // Sample before the sprite arrives so it cannot appear in the ripple.
            if glide.animate && glide.click.is_some() && glide.background.is_none() && !self.smoke {
                glide.background = Some(self.overlay.sample(glide.to, self.screen));
            }
            let (point, done) = glide.point();
            // After the click only the overlay returns. The user remains
            // free to move the real pointer, including during the bounce.
            if glide.moves_mouse() {
                input::move_to(&mut self.input, point)?;
            }
            if done {
                let flight = self.glide.take().unwrap();
                if let Some(a) = &flight.click {
                    input::click(&mut self.input, a)?;
                    if flight.animate {
                        self.glide = Some(flight.return_sprite());
                        self.impact = flight.background.map(ripple::Ripple::land);
                        self.wave = Some(ripple::Wave::new(flight.to, self.screen));
                        traveling = Some(point);
                    }
                }
            } else {
                traveling = Some(point);
            }
        }
        if self.glide.is_none() && self.impact.is_none() && Instant::now() >= self.next {
            if let Some(step) = self.queue.pop_front() {
                self.execute(ctx, &step)?;
                if self.queue.is_empty() {
                    self.approved_pointer = None;
                }
                self.next = later(if step["action"] == "type" { 12 } else { 235 });
            } else if self.after_visual {
                self.after_visual = false;
                if self.history.len() >= 12 {
                    bail!("Reached the 12-step limit");
                }
                self.request_model()?;
            }
        }
        if self.controls
            && self.pending.is_none()
            && !self.busy
            && !self.visual
            && self.queue.is_empty()
            && self.glide.is_none()
        {
            self.cancel_controls();
        }
        if self.review_listen
            && !self.speaking
            && self.pending.is_some()
            && Instant::now() >= self.listen_at
        {
            self.review_listen = false;
            self.listen_for_controls(true);
        }
        if self.continuous && self.available() && Instant::now() >= self.listen_at {
            self.start(false);
        }
        let visible_grid = if self.pending.is_none() {
            self.grid
        } else {
            None
        };
        let target = self.review_target();
        self.overlay.show(
            ctx,
            visible_grid,
            target,
            traveling.map(|tip| {
                (
                    tip,
                    overlay::CursorStyle::new(self.impact.as_ref().map(ripple::Ripple::phase)),
                )
            }),
            self.impact.as_ref(),
            self.wave.as_ref(),
        )?;
        Ok(())
    }
    fn review_target(&self) -> Option<(i32, i32)> {
        // Show the proposed target without moving the pointer before approval.
        match &self.pending {
            Some(Approval::Proposal(step, _)) => target_point(step, self.screen),
            Some(Approval::Direct(step, position))
                if matches!(
                    step["action"].as_str(),
                    Some("click" | "double click" | "right click" | "move")
                ) =>
            {
                step["cell"]
                    .as_u64()
                    .and_then(|cell| self.grid.map(|grid| grid.cell(cell).center()))
                    .or(*position)
            }
            Some(_) => None,
            None => None,
        }
    }
    fn job(&mut self, run: impl FnOnce() -> Result<Update> + Send + 'static) {
        self.busy = true;
        let tx = self.tx.clone();
        let serial = self.serial;
        thread::spawn(move || {
            let _ = tx.send(JobResult(
                serial,
                run().unwrap_or_else(|e| Update::Error(format!("{e:#}"))),
            ));
        });
    }
    fn request_model(&mut self) -> Result<()> {
        let engine = self.engine.clone();
        let approved = self.approved_api.clone();
        let on_device = approved.is_none();
        ensure!(
            on_device || self.prefs["local_only"] == false,
            "Local-only AI is enabled"
        );
        let stop = self.stop.clone();
        let goal = self.goal.clone();
        let history = self.history.clone();
        let visual = self.visual;
        let article = self.article;
        let display = self.screen;
        ensure!(
            article.is_none() || (on_device && visual),
            "Article tasks require local vision"
        );
        self.notice = if visual {
            "Reading screen…"
        } else {
            "Waiting for reply…"
        }
        .into();
        if visual {
            self.wave = None;
        }
        self.capturing = visual;
        if self.continuous && !self.controls {
            self.listen_for_controls(false);
        }
        let tx = self.tx.clone();
        let serial = self.serial;
        self.job(move || {
            let mut links = None;
            let screen = if visual {
                thread::sleep(Duration::from_millis(700));
                ensure!(!stop.load(Relaxed), "Stopped");
                let page = article
                    .and_then(|task| article::visible_page(display).filter(|p| p.supports(task)));
                let raw = if page.is_none() {
                    Some(model::capture()?)
                } else {
                    None
                };
                let _ = tx.send(JobResult(serial, Update::Captured));
                ensure!(!stop.load(Relaxed), "Stopped");
                if let Some(task) = article {
                    if let Some(page) = page.or_else(|| article::ocr_page(raw.as_ref()?)) {
                        if let Some(answer) = page.direct(task, &goal) {
                            return Ok(Update::DirectPage(answer));
                        }
                        if page.supports(task) {
                            links = Some(page);
                        }
                    }
                }
                if links.is_some() {
                    None
                } else {
                    Some(model::screenshot(
                        raw.ok_or_else(|| anyhow!("Missing screen"))?,
                        on_device,
                        article.is_some(),
                    )?)
                }
            } else {
                None
            };
            ensure!(!stop.load(Relaxed), "Stopped");
            let api = match approved {
                None => engine.lock().unwrap().start(&stop)?,
                Some(api) => api,
            };
            ensure!(!stop.load(Relaxed), "Stopped");
            if let Some(page) = links {
                return Ok(Update::Reply(page.locate(&api, &goal)?));
            }
            if let Some(task) = article {
                return Ok(Update::Reply(task.request(
                    &api,
                    &goal,
                    screen.ok_or_else(|| anyhow!("Missing screen"))?,
                )?));
            }
            Ok(Update::Reply(model::request(
                &api, &goal, screen, &history, &stop,
            )?))
        });
        Ok(())
    }
    fn update_job(&mut self, event: Update) -> Result<()> {
        if matches!(event, Update::Reply(_)) && self.approved_api.is_none() {
            self.warm = true;
        }
        match event {
            Update::Apps(list) => {
                if self.catalog.is_empty() {
                    self.catalog = list.into();
                }
                return Ok(());
            }
            Update::Refreshed(list, query) => {
                self.catalog = list.into();
                if let Some(value) = query {
                    self.offer_apps(&value, apps::matches(&self.catalog, &value))?;
                } else {
                    self.notice = format!("Found {} apps", self.catalog.len());
                }
            }
            Update::Captured => {
                self.capturing = false;
                self.notice = match self.article {
                    Some(article::Task::Open | article::Task::Read) => "Looking for the headline…",
                    Some(article::Task::Body) => "Reading the article…",
                    None => "Waiting for reply…",
                }
                .into();
                return Ok(());
            }
            Update::Progress(msg) => {
                self.notice = msg;
                return Ok(());
            }
            Update::Error(e) => {
                self.guessing = false;
                self.cancel_controls();
                self.busy = false;
                self.visual = false;
                bail!("{e}");
            }
            Update::Suggested(text, guess, source) => {
                self.guessing = false;
                self.cancel_controls();
                self.busy = false;
                self.warm |= guess.is_ok();
                if !matches!(source, GuessSource::Typed)
                    || (self.entry_mode == EntryMode::Command && self.entry == text)
                {
                    if let Some((name, step)) = guess
                        .as_ref()
                        .ok()
                        .and_then(|item| item.as_ref())
                        .and_then(|name| commands::route(name).map(|step| (name, step)))
                    {
                        self.correction = Some((EntryMode::Command, text.clone()));
                        let pos =
                            if matches!(step["action"].as_str(), Some("scroll up" | "scroll down"))
                            {
                                Some(self.input.location()?)
                            } else {
                                None
                            };
                        self.ask(
                            Approval::Direct(step, pos),
                            format!("Did you mean “{name}”?\n\nYour request · {text}"),
                        );
                    } else if let GuessSource::Retry {
                        candidate,
                        uncertain,
                    } = source
                    {
                        if let Some(step) = commands::route(&candidate) {
                            return self.dispatch(&candidate, step, uncertain, true);
                        }
                    } else {
                        guess?;
                        if matches!(source, GuessSource::Spoken) && !self.continuous {
                            self.cue(guide::RETRY);
                        }
                        self.notice =
                            format!("No matching command for “{text}”. Try Ask for questions.");
                    }
                } else {
                    self.notice.clear();
                }
            }
            Update::Warmed => {
                self.warm = true;
                self.notice = "Qwen is ready".into();
            }
            Update::Installed => {
                self.ready = true;
                self.notice = "Local model installed".into();
            }
            Update::Reply(step) | Update::DirectPage(step) => {
                if step["action"] == "done" {
                    self.visual = false;
                    self.article = None;
                    self.reply(step["value"].as_str().unwrap_or("").to_owned());
                } else if step["estimated"] != true
                    && !approvals(
                        &self.prefs,
                        !matches!(
                            step["action"].as_str(),
                            Some("move" | "scroll up" | "scroll down" | "wait")
                        ),
                    )
                {
                    self.perform(Approval::Proposal(step, self.input.location()?))?;
                } else {
                    self.correction = Some((EntryMode::Screen, self.goal.clone()));
                    let detail = format!(
                        "Step {} of 12  ·  {}\n\nGoal · {}",
                        self.history.len() + 1,
                        describe_step(&step, self.screen),
                        self.goal
                    );
                    let detail = if let Some(title) = step["title"].as_str() {
                        self.correction = Some((EntryMode::Command, self.goal.clone()));
                        format!("Open “{title}”?\n\nCheck the highlighted spot before approving.")
                    } else {
                        detail
                    };
                    self.ask(Approval::Proposal(step, self.input.location()?), detail);
                }
            }
        }
        self.busy = false;
        Ok(())
    }
    fn reply(&mut self, text: String) {
        self.cancel_controls();
        if self.prefs["read_aloud"] != false && !self.smoke {
            self.speaking = true;
            self.audio.submit(audio::Job::Say(
                text.clone(),
                self.continuous,
                self.prefs["natural_voice"] != false,
            ));
        }
        if text.chars().count() > 23 && text != guide::LINES[4] {
            self.page = Page::Desk;
        }
        self.notice = text.clone();
        self.response = text;
    }
}
impl Drop for Desk {
    fn drop(&mut self) {
        self.overlay.restore_cursor();
        self.stop.store(true, Relaxed);
        self.audio.cancel();
        self.engine.lock().unwrap().close();
    }
}

fn main() -> Result<()> {
    let result = run();
    #[cfg(windows)]
    if let Err(ref error) = result {
        // The Windows GUI subsystem has no console for build diagnostics.
        if std::env::args().any(|s| s == "--ci") {
            let _ = std::fs::write("verification-error.txt", format!("{error:#}"));
        }
    }
    result
}

fn run() -> Result<()> {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "--prepare-lesson" {
        return audio::prepare_lesson();
    }
    if arg == "--verify-voice" {
        return audio::verify_voice();
    }
    if arg == "--verify" {
        let _backend = audio::Backend::load(&audio::resources())?;
        #[cfg(any(windows, target_os = "linux"))]
        ensure!(
            !audio::synthesize("Canopy is ready.")?.1.is_empty(),
            "Speech check failed"
        );
        return Ok(());
    }
    if arg == "--check-app" {
        for app in apps::matches(
            &apps::discover(),
            &std::env::args().nth(2).unwrap_or_default(),
        ) {
            println!("{} · {}", app.name, app.path.display());
        }
        return Ok(());
    }
    if matches!(arg.as_str(), "--test-model" | "--test-suggestion") {
        let mut engine = model::Engine::default();
        let api = engine.start(&AtomicBool::new(false))?;
        if arg == "--test-suggestion" {
            for (text, alt, grid, expected) in [
                (
                    "bring back the browser tab I just closed",
                    None,
                    false,
                    Some("reopen tab"),
                ),
                (
                    "go won word to the left",
                    Some("previous word"),
                    false,
                    Some("previous word"),
                ),
                (
                    "double klick on square five",
                    None,
                    true,
                    Some("double click 5"),
                ),
                ("what is the weather tomorrow", None, false, None),
            ] {
                let start = Instant::now();
                let result = model::suggest(&api, text, alt, grid)?;
                println!("{text} -> {result:?} ({:?})", start.elapsed());
                ensure!(result.as_deref() == expected, "Unexpected suggestion");
            }
            return Ok(());
        }
        println!(
            "{}",
            model::request(
                &api,
                "What is the capital of France? One word.",
                None,
                &[],
                &AtomicBool::new(false)
            )?
        );
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    if std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland") {
        bail!("Canopy requires an X11 desktop session.");
    }
    let Some(instance) = instance::Instance::acquire()? else {
        return Ok(());
    };
    let smoke = arg == "--smoke";
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Canopy Desk")
            .with_app_id("Canopy")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!(
                "../assets/canopy.png"
            ))?)
            .with_inner_size(ui::COMPACT)
            .with_decorations(false)
            .with_resizable(cfg!(target_os = "linux"))
            .with_always_on_top()
            .with_active(false)
            .with_transparent(true),
        ..Default::default()
    };
    eframe::run_native(
        "Canopy",
        options,
        Box::new(move |cc| Ok(Box::new(Desk::new(&cc.egui_ctx, smoke, instance)?))),
    )
    .map_err(|e| anyhow!(e.to_string()))
}

impl Desk {
    fn smoke_test(&mut self, ctx: &egui::Context) {
        if self.previous.is_none() {
            self.started = Instant::now();
        }
        let elapsed = self.started.elapsed().as_millis();
        if self.smoke_stage == 0 && elapsed > 550 {
            self.continuous = true;
            self.mic = Mic::Hearing;
            self.hear(audio::Event::Preview("click".into())).unwrap();
            assert!(self.queue.is_empty() && self.pending.is_none());
            for words in ["unrecognized utterance", "", "show grid"] {
                self.hear(audio::Event::Heard(words.into(), false, None))
                    .unwrap();
                assert!(self.continuous);
            }
            assert_eq!(self.queue.len(), 1);
            assert!(self.preview.is_empty());
            self.continuous = false;
            self.visual = true;
            assert!(!self.available());
            self.visual = false;
            self.smoke_stage = 1;
        }
        if self.smoke_stage == 1 && elapsed > 1650 {
            assert!(self.grid.is_some());
            self.entry = "zoom 5".into();
            self.send_entry();
            assert!(self.grid.is_some() && self.entry.is_empty());
            self.smoke_stage = 2;
        }
        if self.smoke_stage == 2 && elapsed > 1750 {
            assert_eq!(self.grid.unwrap().center(), self.screen.cell(5).center());
            assert_eq!(self.grid.unwrap().2, self.screen.cell(5).2);
            self.entry = "unrecognized draft".into();
            self.send_entry();
            assert!(!self.entry.is_empty());
            self.entry.clear();
            self.prefs["review_voice"] = json!(true);
            self.submit("find a blue umbrella on amazon", false, None)
                .unwrap();
            assert!(matches!(self.pending, Some(Approval::Search(_))));
            self.edit_request();
            assert_eq!(self.entry, "find a blue umbrella on amazon");
            assert!(self.pending.is_none() && self.queue.is_empty());
            self.entry.clear();
            self.prefs["review_voice"] = json!(true);
            self.submit("click", false, None).unwrap();
            assert!(matches!(self.pending, Some(Approval::Direct(..))));
            self.dismiss();
            self.submit("open Zzzzzzzzz9999999", false, None).unwrap();
            assert!(self.busy);
            self.stop();
            self.grid = None;
            self.glide(self.screen.cell(5).cell(2).center(), None)
                .unwrap();
            self.smoke_stage = 3;
        }
        if self.smoke_stage == 3 && elapsed > 2600 {
            self.page = Page::Desk;
            self.smoke_stage = 4;
        }
        if self.smoke_stage == 4 && elapsed > 3350 {
            self.page = Page::Settings;
            self.smoke_stage = 5;
        }
        if self.smoke_stage == 5 && elapsed > 4150 {
            self.prefs["review_voice"] = json!(false);
            self.prefs["review_sensitive"] = json!(false);
            self.submit("close this app", false, None).unwrap();
            assert!(self.pending.is_some() && self.queue.is_empty());
            self.controls = true;
            self.hear(audio::Event::Control(Some(audio::VoiceControl::Skip)))
                .unwrap();
            assert!(self.pending.is_none() && self.queue.is_empty());
            self.prefs["review_sensitive"] = json!(true);
            self.update_job(Update::Suggested(
                "go won word left".into(),
                Ok(Some("previous word".into())),
                GuessSource::Spoken,
            ))
            .unwrap();
            assert!(self.pending.is_some() && self.queue.is_empty());
            self.dismiss();
            self.update_job(Update::Suggested(
                "old draft".into(),
                Ok(Some("previous word".into())),
                GuessSource::Typed,
            ))
            .unwrap();
            assert!(self.pending.is_none() && self.queue.is_empty());
            self.update_job(Update::Suggested(
                "unclear".into(),
                Ok(None),
                GuessSource::Retry {
                    candidate: "copy".into(),
                    uncertain: true,
                },
            ))
            .unwrap();
            assert!(self.pending.is_none() && self.queue.is_empty());
            self.submit("select all then copy", false, None).unwrap();
            assert!(self.pending.is_none() && self.queue.len() == 2);
            self.stop();
            self.submit("select all then copy", true, None).unwrap();
            assert!(self.pending.is_none() && self.queue.is_empty());
            self.submit("select all then paste", false, None).unwrap();
            assert!(self.pending.is_none() && self.queue.len() == 2);
            self.stop();
            self.prefs["review_voice"] = json!(true);
            self.submit("copy", false, None).unwrap();
            self.controls = true;
            self.hear(audio::Event::Preview("approve".into())).unwrap();
            assert!(self.pending.is_some() && self.queue.is_empty());
            self.hear(audio::Event::Control(Some(audio::VoiceControl::Approve)))
                .unwrap();
            assert!(self.pending.is_none() && self.queue.len() == 1);
            self.stop();
            self.prefs["review_voice"] = json!(false);
            self.visual = true;
            self.update_job(Update::Reply(json!({"action":"wait"})))
                .unwrap();
            assert!(self.pending.is_none() && self.queue.len() == 1 && self.after_visual);
            self.stop();
            self.prefs["review_voice"] = json!(true);
            self.prefs["review_sensitive"] = json!(false);
            self.submit("assist find a box", true, None).unwrap();
            assert!(!self.busy && self.pending.is_none() && self.correction.is_some());
            self.stop();
            self.prefs["review_voice"] = json!(false);
            self.prefs["review_sensitive"] = json!(true);
            self.goal = "Select the search field".into();
            self.visual = true;
            self.update_job(Update::Reply(json!({"action":"click","x":350,"y":450})))
                .unwrap();
            assert!(self.pending.is_some() && self.queue.is_empty());
            self.smoke_stage = 6;
        }
        if self.smoke_stage == 6 && elapsed > 5400 {
            self.edit_request();
            assert_eq!(self.entry_mode, EntryMode::Screen);
            assert_eq!(self.entry, "Select the search field");
            assert!(!self.visual && self.pending.is_none() && self.queue.is_empty());
            self.smoke_stage = 7;
        }
        if elapsed > 5650 {
            ctx.send_viewport_cmd(View::Close);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_and_routine_actions() {
        assert_eq!(initial_page(&json!({}), false), Page::Welcome);
        assert!(!listen_at_launch(&json!({}), false));
        let prefs = json!({"guided_setup":true});
        assert_eq!(initial_page(&prefs, false), Page::Bubble);
        assert!(listen_at_launch(&prefs, false));
        assert!(!listen_at_launch(
            &json!({"guided_setup":true,"listen_on_start":false}),
            false
        ));
        assert!(!listen_at_launch(&prefs, true));
    }
    #[test]
    fn review_preferences() {
        assert!(!approvals(&json!({}), false));
        assert!(approvals(&json!({}), true));
        assert!(!approvals(&json!({"review_sensitive":false}), true));
        let split = json!({"review_voice":true,"review_sensitive":false});
        assert!(approvals(&split, false));
        assert!(!approvals(&split, true));
        for sensitive in [false, true] {
            assert!(approvals(&json!({"review_voice":true}), sensitive));
        }
    }

    #[test]
    fn approval_shows_exact_target_and_text() {
        let screen = Area(0, 0, 1920, 1080);
        let step = json!({"action":"right click","x":1000,"y":500});
        assert_eq!(target_point(&step, screen), Some((1919, 540)));
        assert_eq!(describe_step(&step, screen), "right click at (1919, 540)");
        let typing = json!({"action":"type","value":"Hello, 世界"});
        assert_eq!(target_point(&typing, screen), None);
        assert_eq!(describe_step(&typing, screen), "Type “Hello, 世界”");
    }
}
