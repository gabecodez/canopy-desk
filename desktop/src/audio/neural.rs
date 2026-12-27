//! Each model lives on its own worker. Cache it there and free native
//! objects before unloading either shared library. Never pass text via argv.
mod config;
use super::{Handle, Owned};
use anyhow::{ensure, Result};
use config::{OfflineRecognizerConfig, OfflineTtsConfig};
use libloading::Library;
use std::{
    cell::OnceCell,
    ffi::{c_char, CStr, CString},
    path::{Path, PathBuf},
};

#[repr(C)]
struct Audio {
    samples: *const f32,
    n: i32,
    rate: i32,
}

pub(super) struct Neural {
    tts: OnceCell<Owned>,
    asr: OnceCell<Owned>,
    api: Library,
    _runtime: Library,
    root: PathBuf,
}

impl Neural {
    pub(super) fn load(root: &Path) -> Result<Self> {
        let root = root.join("voice");
        let lib = |name: &str| {
            root.join(std::env::consts::DLL_PREFIX.to_owned() + name + std::env::consts::DLL_SUFFIX)
        };
        // Only load the pinned libraries from the packaged application.
        unsafe {
            let runtime = Library::new(lib("onnxruntime"))?;
            let api = Library::new(lib("sherpa-onnx-c-api"))?;
            let version =
                api.get::<unsafe extern "C" fn() -> *const c_char>(b"SherpaOnnxGetVersionStr")?();
            ensure!(
                !version.is_null() && CStr::from_ptr(version).to_bytes() == b"1.12.23",
                "Incompatible speech runtime"
            );
            Ok(Self {
                tts: OnceCell::new(),
                asr: OnceCell::new(),
                api,
                _runtime: runtime,
                root,
            })
        }
    }
    fn file(&self, name: &str) -> Result<CString> {
        let path = self.root.join(name);
        ensure!(path.exists(), "Missing local speech file {name}");
        Ok(CString::new(path.to_string_lossy().as_bytes())?)
    }
    pub(super) fn voice(&self) -> Result<Handle> {
        if let Some(v) = self.tts.get() {
            return Ok(v.0);
        }
        let model = self.file("en_GB-jenny_dioco-medium.onnx")?;
        let tokens = self.file("tokens.txt")?;
        let data = self.file("espeak-ng-data")?;
        let mut cfg = OfflineTtsConfig::default();
        cfg.model.num_threads = 1;
        cfg.model.provider = c"cpu".as_ptr();
        cfg.model.vits.model = model.as_ptr();
        cfg.model.vits.tokens = tokens.as_ptr();
        cfg.model.vits.data_dir = data.as_ptr();
        cfg.model.vits.length_scale = 1.;
        cfg.model.vits.noise_scale = 0.55;
        cfg.model.vits.noise_scale_w = 0.45;
        cfg.max_num_sentences = 1;
        cfg.silence_scale = 0.85;
        unsafe {
            let free = *self.api.get(b"SherpaOnnxDestroyOfflineTts")?;
            let ptr = self
                .api
                .get::<unsafe extern "C" fn(*const OfflineTtsConfig) -> Handle>(
                    b"SherpaOnnxCreateOfflineTts",
                )?(&cfg);
            ensure!(!ptr.is_null(), "Could not load Piper");
            Ok(self.tts.get_or_init(|| Owned(ptr, free)).0)
        }
    }
    pub(super) fn say(&self, text: &str) -> Result<(u32, Vec<i16>)> {
        let voice = self.voice()?;
        let text = CString::new(text)?;
        unsafe {
            let free = *self.api.get(b"SherpaOnnxDestroyOfflineTtsGeneratedAudio")?;
            let raw = self
                .api
                .get::<unsafe extern "C" fn(Handle, *const c_char, i32, f32) -> Handle>(
                    b"SherpaOnnxOfflineTtsGenerate",
                )?(voice, text.as_ptr(), 0, 1.02);
            ensure!(!raw.is_null(), "Could not render voice");
            let owner = Owned(raw, free);
            let audio = &*owner.0.cast::<Audio>();
            ensure!(
                !audio.samples.is_null() && audio.n > 0 && audio.rate > 0,
                "Empty audio"
            );
            let samples = std::slice::from_raw_parts(audio.samples, audio.n as usize);
            Ok((
                audio.rate as u32,
                samples.iter().map(|v| (v * 32767.) as i16).collect(),
            ))
        }
    }
    fn decoder(&self) -> Result<Handle> {
        if let Some(v) = self.asr.get() {
            return Ok(v.0);
        }
        let model = self.file("parakeet.int8.onnx")?;
        let tokens = self.file("parakeet-tokens.txt")?;
        let mut cfg = OfflineRecognizerConfig::default();
        cfg.feat_config.sample_rate = 16000;
        cfg.feat_config.feature_dim = 80;
        cfg.model_config.num_threads = 1;
        cfg.model_config.provider = c"cpu".as_ptr();
        cfg.model_config.nemo_ctc.model = model.as_ptr();
        cfg.model_config.tokens = tokens.as_ptr();
        cfg.decoding_method = c"greedy_search".as_ptr();
        unsafe {
            let free = *self.api.get(b"SherpaOnnxDestroyOfflineRecognizer")?;
            let ptr = self
                .api
                .get::<unsafe extern "C" fn(*const OfflineRecognizerConfig) -> Handle>(
                    b"SherpaOnnxCreateOfflineRecognizer",
                )?(&cfg);
            ensure!(!ptr.is_null(), "Could not start Parakeet");
            Ok(self.asr.get_or_init(|| Owned(ptr, free)).0)
        }
    }
    pub(super) fn transcribe(&self, rate: u32, samples: &[i16]) -> Result<String> {
        let rec = self.decoder()?;
        let data = samples
            .iter()
            .map(|v| *v as f32 / 32768.)
            .collect::<Vec<_>>();
        unsafe {
            let free = *self.api.get(b"SherpaOnnxDestroyOfflineStream")?;
            let stream =
                self.api.get::<unsafe extern "C" fn(Handle) -> Handle>(
                    b"SherpaOnnxCreateOfflineStream",
                )?(rec);
            ensure!(!stream.is_null(), "Parakeet stream unavailable");
            let stream = Owned(stream, free);
            self.api
                .get::<unsafe extern "C" fn(Handle, i32, *const f32, i32)>(
                    b"SherpaOnnxAcceptWaveformOffline",
                )?(stream.0, rate as i32, data.as_ptr(), data.len() as i32);
            self.api
                .get::<unsafe extern "C" fn(Handle, Handle)>(b"SherpaOnnxDecodeOfflineStream")?(
                rec, stream.0,
            );
            let free = *self.api.get(b"SherpaOnnxDestroyOfflineRecognizerResult")?;
            let result = self.api.get::<unsafe extern "C" fn(Handle) -> Handle>(
                b"SherpaOnnxGetOfflineStreamResult",
            )?(stream.0);
            ensure!(!result.is_null(), "Missing transcript");
            let owner = Owned(result, free);
            // text is the first member of the native result and lives until destroy.
            let text = *owner.0.cast::<*const c_char>();
            ensure!(!text.is_null(), "No words");
            Ok(CStr::from_ptr(text).to_str()?.trim().to_owned())
        }
    }
}

// Load the second decoder during listening. Its native handles never cross
// threads. A disconnected worker leaves the streaming recognizer usable.
struct Utterance {
    rate: u32,
    pcm: Vec<i16>,
    result: std::sync::mpsc::Sender<String>,
}

pub(super) struct SecondPass {
    root: PathBuf,
    tx: OnceCell<std::sync::mpsc::SyncSender<Utterance>>,
}

impl SecondPass {
    pub(super) fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            tx: OnceCell::new(),
        }
    }
    pub(super) fn warm(&self) {
        self.tx.get_or_init(|| {
            let (tx, rx) = std::sync::mpsc::sync_channel::<Utterance>(1);
            let root = self.root.clone();
            std::thread::spawn(move || {
                let Ok(engine) = Neural::load(&root) else {
                    return;
                };
                if engine.decoder().is_err() {
                    return;
                }
                for utterance in rx {
                    if let Ok(words) = engine.transcribe(utterance.rate, &utterance.pcm) {
                        let _ = utterance.result.send(words);
                    }
                }
            });
            tx
        });
    }
    pub(super) fn transcribe(&self, rate: u32, samples: &[i16]) -> Option<String> {
        let (result, rx) = std::sync::mpsc::channel();
        self.tx
            .get()?
            .try_send(Utterance {
                rate,
                pcm: samples.to_vec(),
                result,
            })
            .ok()?;
        rx.recv_timeout(std::time::Duration::from_millis(
            700 + samples.len() as u64 * 200 / rate as u64,
        ))
        .ok()
    }
}
