//! The audio worker owns all native resources. The UI sends only control
//! messages and reads atomic levels. Never keep transcripts or PCM on disk.
mod neural;
use crate::commands;
use anyhow::{anyhow, bail, ensure, Context, Result};
use libloading::Library;
use serde_json::Value;
use std::{
    ffi::{c_char, c_int, c_ulong, c_void, CStr, CString},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU8, Ordering::Relaxed},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
};

type Handle = *mut c_void;
type Read = unsafe extern "C" fn(Handle, *mut i16, c_ulong) -> c_int;
type Write = unsafe extern "C" fn(Handle, *const i16, c_ulong) -> c_int;
type Accept = unsafe extern "C" fn(Handle, *const i16, c_int) -> c_int;
type ResultFn = unsafe extern "C" fn(Handle) -> *const c_char;
type Release = unsafe extern "C" fn(Handle);
struct Owned(Handle, Release);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { (self.1)(self.0) }
    }
}

pub fn resources() -> PathBuf {
    let dir = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    #[cfg(target_os = "macos")]
    if dir.ends_with("MacOS") {
        return dir.parent().unwrap().join("Resources");
    }
    dir
}
const POINTER: &[&str] = &[
    "show grid",
    "hide grid",
    "move",
    "zoom",
    "mark",
    "return",
    "clear marks",
    "one two three four five six seven eight nine",
    "click",
    "double click",
    "right click",
    "scroll up",
    "scroll down",
    "stop",
    "stop talking",
    "cancel",
    "[unk]",
];
// The restricted recognizer can force unrelated sounds into command words.
// Never let its guesses end a hands-free session.
fn can_recover(candidate: &str) -> bool {
    !candidate.contains("[unk]")
        && commands::route(candidate).is_some_and(|s| {
            !matches!(
                s["action"].as_str(),
                Some("stop" | "stop talking" | "cancel")
            )
        })
}

fn speech_name(name: &str) -> String {
    let mut words = String::new();
    let mut lower = false;
    for ch in name.chars() {
        if ch.is_uppercase() && lower {
            words.push(' ');
        }
        lower = ch.is_lowercase();
        if ch.is_alphanumeric() {
            words.extend(ch.to_lowercase());
        } else {
            words.push(' ');
        }
    }
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn level(block: &[i16]) -> u8 {
    (block.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0) / 110).min(100) as u8
}

#[derive(Default)]
pub struct Control {
    pub stop: AtomicBool,
    pub level: AtomicU8,
}
impl Control {
    pub fn cancel(&self) {
        self.stop.store(true, Relaxed);
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceControl {
    Approve,
    Skip,
    Stop,
    Quiet,
}

// Never derive approval from a partial transcript or command recovery.
// A second decoder also checks the same audio for negations and extra words.
fn standalone_approve(data: &Value, minimum: f64) -> bool {
    data["text"] == "approve"
        && matches!(data["result"].as_array().map(Vec::as_slice),Some([word]) if word["word"]=="approve" && word["conf"].as_f64().is_some_and(|c| c>=minimum))
}
fn voice_control(data: &Value, reviewing: bool) -> Option<VoiceControl> {
    match data["text"].as_str()?.trim() {
        "skip" | "no" | "no thanks" | "no thank you" | "not approved" | "not approve"
        | "do not approve" | "don't approve" | "disapprove" | "reject" | "cancel"
            if reviewing =>
        {
            Some(VoiceControl::Skip)
        }
        "stop" | "stop listening" | "cancel" => Some(VoiceControl::Stop),
        "stop talking" | "stop speaking" => Some(VoiceControl::Quiet),
        "approve" if reviewing => {
            let [word] = data["result"].as_array()?.as_slice() else {
                return None;
            };
            (word["word"] == "approve" && word["conf"].as_f64()? >= 0.85)
                .then_some(VoiceControl::Approve)
        }
        _ => None,
    }
}

// A constrained decoder may rescue a misheard refusal. It never has
// independent authority to approve or to start an ordinary command.
fn review_check(first: &Value, second: &Value) -> Option<VoiceControl> {
    match voice_control(second, true)? {
        VoiceControl::Approve if standalone_approve(first, 0.55) => Some(VoiceControl::Approve),
        VoiceControl::Skip
            if second["result"].as_array().is_some_and(|words| {
                !words.is_empty()
                    && words
                        .iter()
                        .all(|word| word["conf"].as_f64().is_some_and(|c| c >= 0.80))
            }) =>
        {
            Some(VoiceControl::Skip)
        }
        _ => None,
    }
}

pub enum Job {
    Listen {
        hold: bool,
        pointer: bool,
        apps: Arc<[crate::apps::App]>,
    },
    Controls {
        reviewing: bool,
    },
    Say(String, bool, bool),
}
pub enum Event {
    Started,
    Preview(String),
    Heard(String, bool, Option<String>),
    Spoke,
    Control(Option<VoiceControl>),
    Error(String),
}
pub struct Audio {
    tx: Sender<(u64, Arc<Control>, Job)>,
    pub rx: Receiver<(u64, Event)>,
    pub control: Arc<Control>,
    pub id: u64,
}
impl Audio {
    pub fn new(warm_voice: bool, wake: eframe::egui::Context) -> Self {
        let (tx, requests) = mpsc::channel::<(u64, Arc<Control>, Job)>();
        let (events, rx) = mpsc::channel();
        thread::spawn(move || {
            let backend = Backend::load(&resources());
            if warm_voice {
                if let Ok(b) = &backend {
                    let _ = b.renderer.send(None);
                }
            }
            for (id, control, job) in requests {
                if control.stop.load(Relaxed) {
                    if matches!(job, Job::Listen { .. }) {
                        let _ = events.send((id, Event::Heard(String::new(), false, None)));
                        wake.request_repaint();
                    }
                    continue;
                }
                let result = match &backend {
                    Err(e) => Err(anyhow!("{e:#}")),
                    Ok(b) => match job {
                        Job::Listen {
                            hold,
                            pointer,
                            apps,
                        } => b.listen(&control, hold, pointer, &apps, |event| {
                            let _ = events.send((id, event));
                        }),
                        Job::Controls { reviewing } => b
                            .controls(&control, reviewing, None, || {
                                let _ = events.send((id, Event::Started));
                            })
                            .map(Event::Control),
                        Job::Say(text, monitor, natural) => {
                            b.speak(&control, &text, monitor, natural)
                        }
                    },
                };
                let _ = events.send((
                    id,
                    result.unwrap_or_else(|e| Event::Error(format!("{e:#}"))),
                ));
                wake.request_repaint();
            }
        });
        Self {
            tx,
            rx,
            control: Arc::default(),
            id: 0,
        }
    }
    pub fn cancel(&mut self) {
        self.id += 1;
        self.control.cancel();
    }
    pub fn submit(&mut self, job: Job) {
        self.cancel();
        self.control = Arc::default();
        let _ = self.tx.send((self.id, self.control.clone(), job));
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        self.cancel();
    }
}

// PortAudio's default input/output device information, from portaudio.h.
#[repr(C)]
struct DeviceInfo {
    version: i32,
    name: *const c_char,
    api: i32,
    inputs: i32,
    outputs: i32,
    latencies: [f64; 4],
    rate: f64,
}
struct Stream {
    handle: Handle,
    close: unsafe extern "C" fn(Handle) -> i32,
    rate: u32,
}
impl Drop for Stream {
    fn drop(&mut self) {
        unsafe {
            (self.close)(self.handle);
        }
    }
}
// Render the next phrase while the previous one plays. Keep the voice on one
// worker so that a slow inference never delays the microphone's stop control.
struct Speech {
    text: String,
    natural: bool,
    control: Arc<Control>,
    audio: mpsc::SyncSender<Result<(u32, Vec<i16>)>>,
}

fn speech_worker(root: PathBuf) -> Sender<Option<Speech>> {
    let (tx, rx) = mpsc::channel::<Option<Speech>>();
    thread::spawn(move || {
        let mut engine = None;
        for request in rx {
            let Some(job) = request else {
                engine = neural::Neural::load(&root).ok();
                if let Some(voice) = &engine {
                    let _ = voice.voice();
                }
                continue;
            };
            if job.control.stop.load(Relaxed) {
                continue;
            }
            if job.natural && engine.is_none() {
                engine = neural::Neural::load(&root).ok();
            }
            for phrase in phrases(&job.text) {
                if job.control.stop.load(Relaxed) {
                    break;
                }
                let samples = engine
                    .as_ref()
                    .filter(|_| job.natural)
                    .and_then(|voice| voice.say(phrase).ok())
                    .map(Ok)
                    .unwrap_or_else(|| synthesize(phrase));
                if job.audio.send(samples).is_err() {
                    break;
                }
            }
        }
    });
    tx
}

fn phrases(mut text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    text = text.trim();
    while !text.is_empty() {
        let limit = text.char_indices().nth(96).map_or(text.len(), |(i, _)| i);
        let head = &text[..limit];
        let end = head
            .char_indices()
            .find(|(i, c)| c.is_whitespace() && head[..*i].ends_with(['.', '!', '?']))
            .map(|(i, _)| i)
            .or_else(|| {
                (limit < text.len())
                    .then(|| head.rfind(char::is_whitespace))
                    .flatten()
            })
            .unwrap_or(limit);
        parts.push(&text[..end]);
        text = text[end..].trim_start();
    }
    parts
}

#[test]
fn speech_chunks_respect_utf8_and_sentence_breaks() {
    let text = format!("Hi there. Here's the time. {}", "é".repeat(110));
    let chunks = phrases(&text);
    assert_eq!(chunks[0], "Hi there.");
    assert_eq!(chunks[1], "Here's the time.");
    assert_eq!(chunks[2].chars().count(), 96);
    assert_eq!(chunks[3].chars().count(), 14);
}

pub struct Backend {
    // Drop the cached recognizer before the model and its shared library.
    streaming: std::cell::RefCell<Option<(u32, Owned)>>,
    renderer: Sender<Option<Speech>>,
    neural: neural::SecondPass,
    model: Owned,
    vosk: Library,
    pa: Library,
    terminate: unsafe extern "C" fn() -> i32,
}
impl Drop for Backend {
    fn drop(&mut self) {
        unsafe {
            (self.terminate)();
        }
    }
}
impl Backend {
    pub fn load(root: &Path) -> Result<Self> {
        let (v, p) = if cfg!(windows) {
            ("libvosk.dll", "libportaudio64bit.dll")
        } else if cfg!(target_os = "macos") {
            ("libvosk.dyld", "libportaudio.dylib")
        } else {
            ("libvosk.so", "libportaudio.so.2")
        };
        unsafe {
            let vosk = Library::new(root.join(v)).context("Missing speech library")?;
            vosk.get::<unsafe extern "C" fn(c_int)>(b"vosk_set_log_level")?(-1);
            let path = CString::new(root.join("speech").to_string_lossy().as_bytes())?;
            let free = *vosk.get(b"vosk_model_free")?;
            let model = vosk
                .get::<unsafe extern "C" fn(*const c_char) -> Handle>(b"vosk_model_new")?(
                path.as_ptr(),
            );
            ensure!(!model.is_null(), "Unable to load the speech model");
            let model = Owned(model, free);
            let pa = Library::new(root.join(p)).context("Missing PortAudio")?;
            let terminate = *pa.get(b"Pa_Terminate")?;
            ensure!(
                pa.get::<unsafe extern "C" fn() -> i32>(b"Pa_Initialize")?() == 0,
                "No audio service"
            );
            Ok(Self {
                renderer: speech_worker(root.to_owned()),
                streaming: Default::default(),
                neural: neural::SecondPass::new(root),
                model,
                vosk,
                pa,
                terminate,
            })
        }
    }
    fn stream(&self, input: bool) -> Result<Stream> {
        unsafe {
            let device = if input {
                "Pa_GetDefaultInputDevice"
            } else {
                "Pa_GetDefaultOutputDevice"
            };
            let index = self
                .pa
                .get::<unsafe extern "C" fn() -> i32>(device.as_bytes())?();
            let direction = if input { "microphone" } else { "speaker" };
            ensure!(
                index >= 0,
                "Check your default {direction} and permissions."
            );
            let info = self
                .pa
                .get::<unsafe extern "C" fn(i32) -> *const DeviceInfo>(b"Pa_GetDeviceInfo")?(
                index
            );
            ensure!(!info.is_null(), "Audio device unavailable");
            let rate = (*info).rate as u32;
            ensure!((8000..=384000).contains(&rate), "Unsupported sample rate");
            let mut ptr = std::ptr::null_mut();
            let close = *self.pa.get(b"Pa_CloseStream")?;
            let open = self.pa.get::<unsafe extern "C" fn(
                *mut Handle,
                i32,
                i32,
                c_ulong,
                f64,
                c_ulong,
                Handle,
                Handle,
            ) -> i32>(b"Pa_OpenDefaultStream")?;
            ensure!(
                open(
                    &mut ptr,
                    input as i32,
                    (!input) as i32,
                    8,
                    rate as f64,
                    (rate / 50) as _,
                    std::ptr::null_mut(),
                    std::ptr::null_mut()
                ) == 0,
                "Can't open {direction}"
            );
            let stream = Stream {
                handle: ptr,
                close,
                rate,
            };
            ensure!(
                self.pa
                    .get::<unsafe extern "C" fn(Handle) -> i32>(b"Pa_StartStream")?(
                    ptr
                ) == 0,
                "Can't start {direction}"
            );
            Ok(stream)
        }
    }
    fn recognizer(&self, rate: u32, grammar: Option<&[String]>) -> Result<Owned> {
        unsafe {
            let free = *self.vosk.get(b"vosk_recognizer_free")?;
            let ptr = if let Some(words) = grammar {
                let g = CString::new(serde_json::to_string(words)?)?;
                self.vosk
                    .get::<unsafe extern "C" fn(Handle, f32, *const c_char) -> Handle>(
                        b"vosk_recognizer_new_grm",
                    )?(self.model.0, rate as f32, g.as_ptr())
            } else {
                self.vosk
                    .get::<unsafe extern "C" fn(Handle, f32) -> Handle>(b"vosk_recognizer_new")?(
                    self.model.0,
                    rate as f32,
                )
            };
            ensure!(!ptr.is_null(), "Couldn't start speech recognition");
            let r = Owned(ptr, free);
            self.vosk
                .get::<unsafe extern "C" fn(Handle, i32)>(b"vosk_recognizer_set_words")?(
                ptr, 1
            );
            Ok(r)
        }
    }
    fn listen(
        &self,
        control: &Control,
        hold: bool,
        pointer: bool,
        apps: &[crate::apps::App],
        notify: impl Fn(Event),
    ) -> Result<Event> {
        let stream = self.stream(true)?;
        let rate = stream.rate;
        let vocabulary = || POINTER.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let words = pointer.then(vocabulary);
        // Vosk can reset utterance state while retaining its decoder graph
        // and acoustic adaptation. Grammar and approval streams stay isolated.
        let rec = if pointer {
            self.recognizer(rate, words.as_deref())?
        } else {
            self.neural.warm();
            match self.streaming.take() {
                Some((previous, rec)) if previous == rate => {
                    unsafe {
                        self.vosk
                            .get::<unsafe extern "C" fn(Handle)>(b"vosk_recognizer_reset")?(
                            rec.0
                        );
                    }
                    rec
                }
                _ => self.recognizer(rate, None)?,
            }
        };
        // Preview support is optional. It must never affect the final command.
        let partial = unsafe {
            self.vosk
                .get::<ResultFn>(b"vosk_recognizer_partial_result")
                .ok()
        };
        let (read, accept, result, finish): (Read, Accept, ResultFn, ResultFn) = unsafe {
            (
                *self.pa.get(b"Pa_ReadStream")?,
                *self.vosk.get(b"vosk_recognizer_accept_waveform_s")?,
                *self.vosk.get(b"vosk_recognizer_result")?,
                *self.vosk.get(b"vosk_recognizer_final_result")?,
            )
        };
        let frames = (rate / 50) as usize;
        let stream_ptr = stream.handle as usize;
        let (tx, rx) = mpsc::sync_channel(100);
        let mut parts = vec![];
        let mut uncertain = false;
        let (recycle, spare) = mpsc::sync_channel::<Vec<i16>>(8);
        let mut history = (!pointer).then(Vec::new);
        let mut last_preview = String::new();
        let limit = rate as usize * 30;
        notify(Event::Started);
        // Never wait for the decoder in the microphone thread. If the queue
        // overflows discard the incomplete command rather than guessing.
        thread::scope(|scope| -> Result<()> {
            let reader = scope.spawn(move || -> Result<()> {
                for _ in 0..(if hold { 1500 } else { 600 }) {
                    if control.stop.load(Relaxed) {
                        return Ok(());
                    }
                    let mut block = spare.try_recv().unwrap_or_else(|_| vec![0i16; frames]);
                    ensure!(
                        unsafe { read(stream_ptr as Handle, block.as_mut_ptr(), frames as _) } == 0,
                        "Microphone dropped audio"
                    );
                    control.level.store(level(&block), Relaxed);
                    match tx.try_send(block) {
                        Ok(()) => (),
                        Err(mpsc::TrySendError::Disconnected(_)) => return Ok(()),
                        Err(_) => bail!("Audio queue full, try again"),
                    }
                }
                ensure!(!hold, "Hold limit reached. Try a shorter command.");
                Ok(())
            });
            for (index, block) in rx.into_iter().enumerate() {
                if let Some(samples) = &mut history {
                    if samples.len() + block.len() <= limit {
                        samples.extend_from_slice(&block);
                    } else {
                        history = None;
                    }
                }
                let status = unsafe { accept(rec.0, block.as_ptr(), frames as i32) };
                let _ = recycle.try_send(block);
                if status < 0 {
                    control.cancel();
                    bail!("Speech decoding failed");
                }
                // Sample the recognizer at most five times per second.
                if status == 0 && index % 10 == 9 {
                    if let Some(get) = &partial {
                        let ptr = unsafe { get(rec.0) };
                        if !ptr.is_null() {
                            if let Some(preview) =
                                preview_text(unsafe { CStr::from_ptr(ptr) }.to_bytes(), &parts)
                            {
                                if preview != last_preview {
                                    last_preview.clone_from(&preview);
                                    notify(Event::Preview(preview));
                                }
                            }
                        }
                    }
                }
                if status == 1 {
                    let (text, low) = transcript(result, &rec)?;
                    if !text.is_empty() {
                        parts.push(text);
                        uncertain |= low;
                        if !hold {
                            control.cancel();
                            break;
                        }
                    }
                }
            }
            reader
                .join()
                .map_err(|_| anyhow!("Microphone disconnected"))??;
            Ok(())
        })?;
        drop(stream);
        if hold || parts.is_empty() {
            let (text, low) = transcript(finish, &rec)?;
            if !text.is_empty() {
                parts.push(text);
                uncertain |= low;
            }
        }
        if !pointer {
            self.streaming.replace(Some((rate, rec)));
        }
        let text = parts.join(" ");
        // Preserve the fast path for clear shortcuts and all stop/approval
        // controls. Parakeet can recover a missed phrase or restore dictation.
        if !text.is_empty() {
            if let Some(samples) = &history {
                let first = commands::route(&text);
                let action = first.as_ref().and_then(|step| step["action"].as_str());
                // A narrow vocabulary avoids "two" competing with "new"
                // and hundreds of app names. Recovered actions stay tentative.
                let unmatched_app = action == Some("launch")
                    && first.as_ref().is_some_and(|step| {
                        let name = step["value"].as_str().unwrap_or("");
                        !apps.iter().any(|app| app.name.eq_ignore_ascii_case(name))
                    });
                if action.is_none() || unmatched_app {
                    if let Some(words) = target_vocabulary(&text) {
                        let grammar = words.iter().map(|s| s.to_string()).collect::<Vec<_>>();
                        let retry = self.recognizer(rate, Some(&grammar))?;
                        if unsafe { accept(retry.0, samples.as_ptr(), samples.len() as i32) } >= 0 {
                            let (candidate, _) = transcript(finish, &retry)?;
                            if valid_retry(&text, &candidate) {
                                return Ok(Event::Heard(candidate, true, Some(text)));
                            }
                        }
                    }
                }
                if !matches!(action, Some("stop" | "cancel" | "stop talking"))
                    && (uncertain
                        || matches!(action, None | Some("type" | "ask" | "assist" | "search")))
                {
                    if let Some(second) = self.neural.transcribe(rate, samples) {
                        if let Some((candidate, low)) = reconcile(&text, uncertain, &second) {
                            return Ok(Event::Heard(candidate, low, low.then_some(text)));
                        }
                    }
                }
            }
        }
        if let Some(history) =
            history.filter(|_| !text.is_empty() && commands::route(&text).is_none())
        {
            let mut grammar = vocabulary();
            grammar.extend(
                [
                    "select all",
                    "copy",
                    "cut",
                    "paste",
                    "undo",
                    "save",
                    "open a new tab",
                    "new window",
                    "address bar",
                    "refresh",
                    "bold",
                    "italic",
                    "underline",
                    "please",
                    "then",
                    "and then",
                    "press enter",
                    "tab",
                    "escape",
                    "previous tab",
                    "next tab",
                    "reopen closed tab",
                    "go back",
                    "go forward",
                    "new york times dot com",
                    "open a new tab in firefox",
                    "open a new tab in chrome",
                    "firefox",
                    "chrome",
                    "show the grid",
                    "zoom five",
                    "click two",
                    "hello canopy",
                    "what time is it",
                    "what can you do",
                    "what day is it",
                    "open",
                    "launch",
                    "start",
                ]
                .map(String::from),
            );
            grammar.extend(commands::DIRECT_KEYS.iter().map(|s| s.to_string()));
            // Avoid logging unknown installed names or proposing partial names.
            if let Ok(find) = unsafe {
                self.vosk
                    .get::<unsafe extern "C" fn(Handle, *const c_char) -> c_int>(
                        b"vosk_model_find_word",
                    )
            } {
                for app in apps.iter().take(300) {
                    let name = speech_name(&app.name);
                    if !name.is_empty()
                        && name.split_whitespace().all(|word| {
                            CString::new(word)
                                .is_ok_and(|w| unsafe { find(self.model.0, w.as_ptr()) >= 0 })
                        })
                    {
                        grammar.push(format!("open {name}"));
                        grammar.push(format!("launch {name}"));
                    }
                }
            }
            let retry = self.recognizer(rate, Some(&grammar))?;
            if unsafe { accept(retry.0, history.as_ptr(), history.len() as i32) } >= 0 {
                let (candidate, _) = transcript(finish, &retry)?;
                if can_recover(&candidate) {
                    return Ok(Event::Heard(candidate, true, Some(text)));
                }
            }
        }
        Ok(Event::Heard(text, uncertain, None))
    }
    // Control listening never sends transcripts to the command router.
    // During speech it runs beside playback and accepts interruptions only.
    fn controls(
        &self,
        control: &Control,
        reviewing: bool,
        finished: Option<&AtomicBool>,
        started: impl FnOnce(),
    ) -> Result<Option<VoiceControl>> {
        let stream = self.stream(true)?;
        let rec = self.recognizer(stream.rate, None)?;
        let (read, accept, result, partial): (Read, Accept, ResultFn, ResultFn) = unsafe {
            (
                *self.pa.get(b"Pa_ReadStream")?,
                *self.vosk.get(b"vosk_recognizer_accept_waveform_s")?,
                *self.vosk.get(b"vosk_recognizer_result")?,
                *self.vosk.get(b"vosk_recognizer_partial_result")?,
            )
        };
        let mut block = vec![0i16; (stream.rate / 50) as usize];
        started();
        let mut index = 0;
        let mut samples = Vec::new();
        while !control.stop.load(Relaxed) && !finished.is_some_and(|done| done.load(Relaxed)) {
            ensure!(
                unsafe { read(stream.handle, block.as_mut_ptr(), block.len() as _) } == 0,
                "Microphone dropped audio"
            );
            if finished.is_none() {
                control.level.store(level(&block), Relaxed);
            }
            let status = unsafe { accept(rec.0, block.as_ptr(), block.len() as i32) };
            ensure!(status >= 0, "Speech decoding failed");
            if reviewing {
                samples.extend_from_slice(&block);
            }
            if status == 1 {
                let data = recognition(result, &rec)?;
                let first = voice_control(&data, reviewing);
                let short = data["text"]
                    .as_str()
                    .is_some_and(|s| (1..=3).contains(&s.split_whitespace().count()));
                if reviewing && (standalone_approve(&data, 0.55) || (short && first.is_none())) {
                    let phrases = [
                        "approve",
                        "disapprove",
                        "not approved",
                        "not approve",
                        "no",
                        "cancel",
                        "skip",
                        "stop",
                        "do not approve",
                        "don't approve",
                        "never approve",
                        "i approve",
                        "approve this",
                        "a proof",
                        "[unk]",
                    ]
                    .map(str::to_owned);
                    let check = self.recognizer(stream.rate, Some(&phrases))?;
                    let finish: ResultFn =
                        unsafe { *self.vosk.get(b"vosk_recognizer_final_result")? };
                    if unsafe { accept(check.0, samples.as_ptr(), samples.len() as i32) } >= 0 {
                        if let Some(word) = review_check(&data, &recognition(finish, &check)?) {
                            return Ok(Some(word));
                        }
                    }
                }
                samples.clear();
                if let Some(command) = first {
                    match command {
                        VoiceControl::Approve => (),
                        VoiceControl::Quiet if finished.is_none() => (),
                        _ => return Ok(Some(command)),
                    }
                }
            } else if finished.is_some() && index % 8 == 7 {
                let data = recognition(partial, &rec)?;
                if matches!(
                    data["partial"].as_str(),
                    Some("stop talking" | "stop speaking")
                ) {
                    return Ok(Some(VoiceControl::Quiet));
                }
            }
            index += 1;
            if reviewing && index >= 750 {
                return Ok(None);
            }
        }
        Ok(None)
    }

    fn speak(
        &self,
        control: &Arc<Control>,
        text: &str,
        monitor: bool,
        natural: bool,
    ) -> Result<Event> {
        let (audio, chunks) = mpsc::sync_channel(1);
        let cached = crate::guide::LINES
            .iter()
            .position(|line| *line == text)
            .filter(|_| natural)
            .and_then(|i| read_wave(lesson_path(i)).ok());
        if let Some(data) = cached {
            let _ = audio.send(Ok(data));
            drop(audio);
        } else {
            self.renderer
                .send(Some(Speech {
                    text: text.chars().take(700).collect(),
                    natural,
                    control: control.clone(),
                    audio,
                }))
                .map_err(|_| anyhow!("Voice worker stopped"))?;
        }
        let stream = self.stream(false)?;
        let write: Write = unsafe { *self.pa.get(b"Pa_WriteStream")? };
        let handle = stream.handle as usize;
        let rate = stream.rate;
        let play = move || -> Result<()> {
            loop {
                if control.stop.load(Relaxed) {
                    return Ok(());
                }
                let (source, samples) =
                    match chunks.recv_timeout(std::time::Duration::from_millis(40)) {
                        Ok(result) => result?,
                        Err(mpsc::RecvTimeoutError::Timeout) => continue,
                        Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
                    };
                let ratio = source as f64 / rate as f64;
                let count = (samples.len() as f64 / ratio) as usize;
                let mut block = vec![0i16; (rate / 50) as usize];
                for start in (0..count).step_by(block.len()) {
                    if control.stop.load(Relaxed) {
                        return Ok(());
                    }
                    let size = block.len().min(count - start);
                    for (i, value) in block[..size].iter_mut().enumerate() {
                        let p = (start + i) as f64 * ratio;
                        let j = p as usize;
                        let a = samples[j] as f64;
                        let b = samples[(j + 1).min(samples.len() - 1)] as f64;
                        *value = (a + (b - a) * p.fract()) as i16;
                    }
                    control.level.store(level(&block[..size]), Relaxed);
                    ensure!(
                        matches!(
                            unsafe { write(handle as Handle, block.as_ptr(), size as _) },
                            0 | -9980
                        ),
                        "Speaker playback failed"
                    );
                }
                control.level.store(0, Relaxed);
            }
        };
        if monitor {
            let done = AtomicBool::new(false);
            let interrupt = thread::scope(|scope| -> Result<_> {
                let done = &done;
                let player = scope.spawn(move || {
                    let result = play();
                    done.store(true, Relaxed);
                    result
                });
                // Output-only devices can still play and be stopped with Esc.
                let heard = self
                    .controls(control, false, Some(done), || {})
                    .unwrap_or(None);
                if heard.is_some() {
                    control.cancel();
                }
                player
                    .join()
                    .map_err(|_| anyhow!("Playback interrupted"))??;
                Ok(heard)
            })?;
            if let Some(word) = interrupt {
                return Ok(Event::Control(Some(word)));
            }
        } else {
            play()?;
        }
        if control.stop.load(Relaxed) {
            return Ok(Event::Spoke);
        }
        unsafe {
            self.pa
                .get::<unsafe extern "C" fn(Handle) -> i32>(b"Pa_StopStream")?(
                stream.handle
            );
        }
        Ok(Event::Spoke)
    }
}

fn preview_text(bytes: &[u8], completed: &[String]) -> Option<String> {
    let data: Value = serde_json::from_slice(bytes).ok()?;
    let part = data["partial"].as_str()?.trim();
    let mut text = completed.join(" ");
    if !part.is_empty() {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(part);
    }
    Some(text)
}

fn recognition(get: ResultFn, r: &Owned) -> Result<Value> {
    let ptr = unsafe { get(r.0) };
    ensure!(!ptr.is_null(), "No speech result");
    Ok(serde_json::from_slice(
        unsafe { CStr::from_ptr(ptr) }.to_bytes(),
    )?)
}

fn transcript(get: ResultFn, r: &Owned) -> Result<(String, bool)> {
    let data = recognition(get, r)?;
    let low = data["result"].as_array().is_some_and(|words| {
        words
            .iter()
            .any(|w| w["conf"].as_f64().unwrap_or(1.) < 0.62)
    });
    Ok((
        data["text"].as_str().unwrap_or_default().trim().to_owned(),
        low,
    ))
}

const GRID_RETRY: &[&str] = &[
    "right click",
    "double click",
    "click",
    "move",
    "zoom",
    "one two three four five six seven eight nine",
    "[unk]",
];
const BROWSER_RETRY: &[&str] = &[
    "open a new tab",
    "open a new window",
    "open a new tab in firefox",
    "open a new tab in google chrome",
    "open a new tab in chrome",
    "open firefox",
    "open chrome",
    "[unk]",
];
const LOCAL_RETRY: &[&str] = &[
    "what time is it",
    "what day is it",
    "what can you do",
    "hello canopy",
    "hi canopy",
    "thank you",
    "[unk]",
];

fn target_vocabulary(text: &str) -> Option<&'static [&'static str]> {
    let mut words = text.split_whitespace();
    let first = words.next()?;
    let tail = words.collect::<Vec<_>>();
    if tail.is_empty() || tail.len() > 7 {
        return None;
    }
    match first {
        "click" | "double" | "right" | "move" | "zoom" => Some(GRID_RETRY),
        "open" | "new" => Some(BROWSER_RETRY),
        "hello" | "hi" | "hey" | "the" | "thank" => Some(LOCAL_RETRY),
        _ if tail.len() <= 4
            && tail.iter().any(|word| {
                matches!(
                    *word,
                    "one" | "two" | "three" | "four" | "five" | "six" | "seven" | "eight" | "nine"
                )
            }) =>
        {
            Some(GRID_RETRY)
        }
        _ => None,
    }
}

fn valid_retry(first: &str, candidate: &str) -> bool {
    if !can_recover(candidate) {
        return false;
    }
    let Some(step) = commands::route(candidate) else {
        return false;
    };
    let first_word = first.split_whitespace().next().unwrap_or("");
    match step["action"].as_str() {
        Some("click" | "right click" | "double click" | "zoom" | "move" | "path") => {
            let verb = candidate.split_whitespace().next().unwrap_or("");
            (first_word == verb || (verb == "move" && step["action"] == "path"))
                && candidate.split_whitespace().count() == first.split_whitespace().count()
        }
        Some("website") => {
            step["value"] == "about:blank"
                && step["browser"]
                    .as_str()
                    .is_some_and(|name| first.ends_with(&name.to_lowercase()))
        }
        Some("key") => {
            matches!(step["value"].as_str(), Some("new tab" | "new window"))
                && first.contains("new ")
                && !first.contains(" in ")
        }
        Some("launch") => {
            first.starts_with("open ")
                && first.split_whitespace().count() == 2
                && matches!(candidate, "open firefox" | "open chrome")
        }
        Some("local") => true,
        _ => false,
    }
}

#[test]
fn constrained_candidates_match_the_original_intent() {
    assert!(valid_retry(
        "open a new have in firefox",
        "open a new tab in firefox"
    ));
    assert!(valid_retry("move five to", "move five two"));
    assert!(!valid_retry("click two", "move two"));
    assert!(!valid_retry("move five two", "move five"));
    for wrong in [
        "open a new tab in chrome",
        "example.com in firefox",
        "open firefox",
        "new tab",
        "approve",
        "stop",
        "click",
    ] {
        assert!(!valid_retry("open a new have in firefox", wrong));
    }
    assert!(target_vocabulary("please send").is_none());
}

// Only allow a second decoder to restore wording inside the original
// request, or corroborate the same action. A guess never authorizes input.
fn reconcile(first: &str, low: bool, second: &str) -> Option<(String, bool)> {
    let second = second.trim();
    let b = commands::route(second)?;
    let a = commands::route(first);
    let safe_grid = matches!(
        b["action"].as_str(),
        Some("show grid" | "hide grid" | "zoom")
    );
    if first.starts_with("stop ") && b["action"] == "stop talking" {
        return Some(("stop talking".into(), false));
    }
    if let Some(a) = a {
        // A mistaken "what ..." transcription should not start the LLM
        // when the other decoder recognized a built-in clock/help question.
        if a["action"] == "ask"
            && first.starts_with("what ")
            && b["action"] == "local"
            && second.to_ascii_lowercase().starts_with("what ")
        {
            return Some((second.into(), true));
        }
        if a == b {
            return Some((first.into(), false));
        }
        if a["action"] == b["action"]
            && matches!(
                a["action"].as_str(),
                Some("type" | "ask" | "assist" | "search")
            )
            && a["site"] == b["site"]
        {
            // Only restore capitalization and spacing automatically. A second
            // decoder must never silently change dictated words or the task.
            let clean = second.trim_end_matches(['.', '!']);
            let equivalent = |s: &str| {
                s.split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase()
            };
            if equivalent(first) == equivalent(clean) {
                return Some((clean.into(), low));
            }
            return None;
        }
        // Never replace a plausible app name with a different app name.
        if !low || (a["action"] == "launch" && b["action"] == "launch") {
            return None;
        }
    }
    if matches!(
        b["action"].as_str(),
        Some("stop" | "stop talking" | "cancel")
    ) {
        return None;
    }
    Some((second.into(), !safe_grid))
}

pub fn verify_voice() -> Result<()> {
    let now = std::time::Instant::now();
    let voice = neural::Neural::load(&resources())?;
    let (rate, samples) =
        voice.say("Let's try the grid together. Say show grid when you're ready.")?;
    ensure!(samples.len() > rate as usize / 2, "Voice sample too short");
    println!("Synthesis in {:?}", now.elapsed());
    let warm = std::time::Instant::now();
    let _ = voice.say("Let's try the grid together. Say show grid when you're ready.")?;
    println!("Warm synthesis in {:?}", warm.elapsed());
    let next = std::time::Instant::now();
    let transcript = voice.transcribe(rate, &samples)?;
    println!("Transcription in {:?}", next.elapsed());
    let warm = std::time::Instant::now();
    let _ = voice.transcribe(rate, &samples)?;
    println!("Warm transcription in {:?}", warm.elapsed());
    println!("Local speech check: {transcript}");
    ensure!(!transcript.is_empty(), "No speech recognized");
    Ok(())
}

pub fn synthesize(text: &str) -> Result<(u32, Vec<i16>)> {
    let text: String = text
        .replace("[[", "")
        .replace("]]", "")
        .chars()
        .take(700)
        .collect();
    #[cfg(unix)]
    let temp = {
        use std::os::unix::fs::PermissionsExt;
        tempfile::Builder::new()
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir()?
    };
    #[cfg(not(unix))]
    let temp = tempfile::tempdir()?;
    let file = temp.path().join("reply.wav");
    #[cfg(target_os = "linux")]
    unsafe {
        let _core = Library::new(resources().join("libflite.so.1"))?;
        let _lex = Library::new(resources().join("libflite_cmulex.so.1"))?;
        let _en = Library::new(resources().join("libflite_usenglish.so.1"))?;
        let lib = Library::new(resources().join("libflite_cmu_us_slt.so.1"))?;
        lib.get::<unsafe extern "C" fn() -> c_int>(b"flite_init")?();
        let voice = lib
            .get::<unsafe extern "C" fn(*const c_char) -> Handle>(b"register_cmu_us_slt")?(
            std::ptr::null(),
        );
        ensure!(!voice.is_null(), "Couldn't load the bundled voice");
        let free = *lib.get(b"delete_wave")?;
        let text = CString::new(text)?;
        let data =
            lib.get::<unsafe extern "C" fn(*const c_char, Handle) -> Handle>(
                b"flite_text_to_wave",
            )?(text.as_ptr(), voice);
        ensure!(!data.is_null(), "Could not synthesize reply");
        let wave = Owned(data, free);
        let path = CString::new(file.as_os_str().as_encoded_bytes())?;
        lib.get::<unsafe extern "C" fn(Handle, *const c_char) -> i32>(b"cst_wave_save_riff")?(
            wave.0,
            path.as_ptr(),
        );
    }
    #[cfg(target_os = "macos")]
    {
        let source = temp.path().join("reply.txt");
        std::fs::write(&source, text)?;
        ensure!(
            std::process::Command::new("/usr/bin/say")
                .args(["--file-format=WAVE", "--data-format=LEI16@22050", "-o"])
                .arg(&file)
                .arg("-f")
                .arg(source)
                .status()?
                .success(),
            "Local voice unavailable"
        );
    }
    #[cfg(windows)]
    {
        // SAPI can render directly to a file on machines with no sound card.
        // Use a fresh COM apartment, independent of PortAudio's initialization.
        let output = file.clone();
        thread::spawn(move || -> Result<()> {
            use windows::{
                core::BSTR,
                Win32::{
                    Foundation::VARIANT_FALSE,
                    Media::Speech::{
                        ISpeechFileStream, ISpeechVoice, SAFT22kHz16BitMono, SSFMCreateForWrite,
                        SVSFIsNotXML, SpFileStream, SpVoice,
                    },
                    System::Com::{
                        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
                        COINIT_MULTITHREADED,
                    },
                },
            };
            struct Apartment;
            impl Drop for Apartment {
                fn drop(&mut self) {
                    unsafe {
                        CoUninitialize();
                    }
                }
            }
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
                let _apartment = Apartment;
                let stream: ISpeechFileStream =
                    CoCreateInstance(&SpFileStream, None, CLSCTX_INPROC_SERVER)?;
                stream.Format()?.SetType(SAFT22kHz16BitMono)?;
                stream.Open(
                    &BSTR::from(output.to_string_lossy().as_ref()),
                    SSFMCreateForWrite,
                    VARIANT_FALSE,
                )?;
                let voice: ISpeechVoice = CoCreateInstance(&SpVoice, None, CLSCTX_INPROC_SERVER)?;
                voice.SetAllowAudioOutputFormatChangesOnNextSet(VARIANT_FALSE)?;
                voice.putref_AudioOutputStream(&stream)?;
                voice.Speak(&BSTR::from(text.as_str()), SVSFIsNotXML)?;
                drop(voice);
                stream.Close()?;
            }
            Ok(())
        })
        .join()
        .map_err(|_| anyhow!("Speech worker stopped"))??;
    }
    read_wave(file)
}
fn lesson_path(i: usize) -> PathBuf {
    resources().join("voice").join(format!("guide-{i}.wav"))
}
pub fn prepare_lesson() -> Result<()> {
    let engine = neural::Neural::load(&resources())?;
    for (i, line) in crate::guide::LINES.iter().enumerate() {
        let (rate, samples) = engine.say(line)?;
        let mut wav = hound::WavWriter::create(
            lesson_path(i),
            hound::WavSpec {
                channels: 1,
                sample_rate: rate,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        for sample in samples {
            wav.write_sample(sample)?;
        }
        wav.finalize()?;
    }
    Ok(())
}
fn read_wave(file: PathBuf) -> Result<(u32, Vec<i16>)> {
    let mut wav = hound::WavReader::open(file)?;
    ensure!(
        wav.spec().channels == 1 && wav.spec().bits_per_sample == 16,
        "Voice must produce 16-bit mono audio"
    );
    Ok((
        wav.spec().sample_rate,
        wav.samples::<i16>().collect::<Result<_, _>>()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::{preview_text, voice_control, VoiceControl};
    use serde_json::json;
    #[test]
    fn only_a_clear_standalone_final_approval_can_confirm() {
        let mut data = json!({"text":"approve","result":[{"word":"approve","conf":0.97}]});
        assert_eq!(voice_control(&data, true), Some(VoiceControl::Approve));
        assert_eq!(voice_control(&data, false), None);
        for text in [
            "no",
            "not approved",
            "not approve",
            "do not approve",
            "disapprove",
            "cancel",
            "skip",
        ] {
            data["text"] = json!(text);
            assert_eq!(voice_control(&data, true), Some(VoiceControl::Skip));
            assert!(!super::standalone_approve(&data, 0.55));
        }
        assert_eq!(
            voice_control(&json!({"text":"cancel"}), false),
            Some(VoiceControl::Stop)
        );
        for text in ["approve this", "I approve", "approved", ""] {
            data["text"] = json!(text);
            assert_eq!(voice_control(&data, true), None);
            assert!(!super::standalone_approve(&data, 0.55));
        }
        data["text"] = json!("approve");
        data["result"][0]["conf"] = json!(0.7);
        assert_eq!(voice_control(&data, true), None);
        assert_eq!(voice_control(&json!({"partial":"approve"}), true), None);
        assert_eq!(voice_control(&json!({"text":"approve"}), true), None);
    }

    #[test]
    fn retry_only_recovers_refusals() {
        let wrong = json!({"text":"can sell"});
        let cancel = json!({"text":"cancel","result":[{"word":"cancel","conf":1.0}]});
        let yes = json!({"text":"approve","result":[{"word":"approve","conf":1.0}]});
        assert_eq!(
            super::review_check(&wrong, &cancel),
            Some(VoiceControl::Skip)
        );
        assert_eq!(super::review_check(&wrong, &yes), None);
        assert_eq!(super::review_check(&cancel, &yes), None);
        assert_eq!(super::review_check(&yes, &yes), Some(VoiceControl::Approve));
    }
    #[test]
    fn interruptions_are_distinct() {
        for reviewing in [false, true] {
            assert_eq!(
                voice_control(&json!({"text":"stop"}), reviewing),
                Some(VoiceControl::Stop)
            );
            assert_eq!(
                voice_control(&json!({"text":"stop talking"}), reviewing),
                Some(VoiceControl::Quiet)
            );
            assert_eq!(
                voice_control(&json!({"text":"stop talking now"}), reviewing),
                None
            );
        }
    }
    #[test]
    fn retry_cannot_disarm_listening() {
        for phrase in [
            "stop",
            "stop listening",
            "cancel",
            "[unk] click",
            "never mind",
        ] {
            assert!(!super::can_recover(phrase));
        }
        assert!(super::can_recover("show grid"));
        assert!(super::can_recover("open ink and paper"));
    }

    #[test]
    fn installed_name_vocabulary() {
        assert_eq!(
            super::speech_name("LibreOffice Writer"),
            "libre office writer"
        );
        assert_eq!(super::speech_name("PaperPlane-3D"), "paper plane 3d");
    }

    #[test]
    fn previews_are_display_only() {
        let prior = ["type".to_owned()];
        assert_eq!(
            preview_text(br#"{"partial":" hello world "}"#, &prior).unwrap(),
            "type hello world"
        );
        assert_eq!(preview_text(br#"{"partial":""}"#, &prior).unwrap(), "type");
        assert_eq!(preview_text(br#"{"text":"click"}"#, &[]), None);
        assert_eq!(preview_text(b"bad", &[]), None);
    }

    #[test]
    fn second_pass_does_not_enable_unconfirmed_input() {
        assert_eq!(
            super::reconcile("show great", true, "Show grid."),
            Some(("Show grid.".into(), false))
        );
        assert!(super::reconcile("unclear", true, "Click two.").unwrap().1);
        assert!(super::reconcile("stop", false, "Click two.").is_none());
        assert!(super::reconcile("type hello", false, "Click two.").is_none());
        for (a, b) in [
            ("type hello", "Type goodbye."),
            ("assist open notes", "Assist delete notes."),
            ("ask how", "Ask who."),
        ] {
            assert!(super::reconcile(a, false, b).is_none());
        }
    }
    #[test]
    fn prefer_local_questions_and_respect_negation() {
        assert_eq!(
            super::reconcile("what time was that", false, "What time is it?")
                .unwrap()
                .0,
            "What time is it?"
        );
        assert_eq!(
            super::reconcile("stop speaking now", true, "Stop talking.")
                .unwrap()
                .0,
            "stop talking"
        );
        assert!(super::reconcile("don't stop", true, "Stop talking.").is_none());
        assert!(super::reconcile("type what is it", false, "What time is it?").is_none());
    }

    #[test]
    fn metering() {
        assert_eq!(super::level(&[i16::MIN]), 100);
        assert_eq!(super::level(&[0, -1100]), 10);
    }
}
