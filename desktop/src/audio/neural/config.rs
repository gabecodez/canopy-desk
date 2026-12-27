//! C ABI layouts for sherpa-onnx v1.12.23. Generated from sherpa-onnx/c-api/c-api.h.
//! Keep the library version check in neural.rs in sync with these layouts.
#[repr(C)]
#[derive(Default)]
pub(super) struct FeatureConfig {
    pub(super) sample_rate: i32,
    pub(super) feature_dim: i32,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineTransducerModelConfig {
    pub(super) encoder: *const std::ffi::c_char,
    pub(super) decoder: *const std::ffi::c_char,
    pub(super) joiner: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineParaformerModelConfig {
    pub(super) model: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineNemoEncDecCtcModelConfig {
    pub(super) model: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineWhisperModelConfig {
    pub(super) encoder: *const std::ffi::c_char,
    pub(super) decoder: *const std::ffi::c_char,
    pub(super) language: *const std::ffi::c_char,
    pub(super) task: *const std::ffi::c_char,
    pub(super) tail_paddings: i32,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineTdnnModelConfig {
    pub(super) model: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineSenseVoiceModelConfig {
    pub(super) model: *const std::ffi::c_char,
    pub(super) language: *const std::ffi::c_char,
    pub(super) use_itn: i32,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineMoonshineModelConfig {
    pub(super) preprocessor: *const std::ffi::c_char,
    pub(super) encoder: *const std::ffi::c_char,
    pub(super) uncached_decoder: *const std::ffi::c_char,
    pub(super) cached_decoder: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineFireRedAsrModelConfig {
    pub(super) encoder: *const std::ffi::c_char,
    pub(super) decoder: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineDolphinModelConfig {
    pub(super) model: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineZipformerCtcModelConfig {
    pub(super) model: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineCanaryModelConfig {
    pub(super) encoder: *const std::ffi::c_char,
    pub(super) decoder: *const std::ffi::c_char,
    pub(super) src_lang: *const std::ffi::c_char,
    pub(super) tgt_lang: *const std::ffi::c_char,
    pub(super) use_pnc: i32,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineWenetCtcModelConfig {
    pub(super) model: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineOmnilingualAsrCtcModelConfig {
    pub(super) model: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineMedAsrCtcModelConfig {
    pub(super) model: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineFunASRNanoModelConfig {
    pub(super) encoder_adaptor: *const std::ffi::c_char,
    pub(super) llm: *const std::ffi::c_char,
    pub(super) embedding: *const std::ffi::c_char,
    pub(super) tokenizer: *const std::ffi::c_char,
    pub(super) system_prompt: *const std::ffi::c_char,
    pub(super) user_prompt: *const std::ffi::c_char,
    pub(super) max_new_tokens: i32,
    pub(super) temperature: f32,
    pub(super) top_p: f32,
    pub(super) seed: i32,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineModelConfig {
    pub(super) transducer: OfflineTransducerModelConfig,
    pub(super) paraformer: OfflineParaformerModelConfig,
    pub(super) nemo_ctc: OfflineNemoEncDecCtcModelConfig,
    pub(super) whisper: OfflineWhisperModelConfig,
    pub(super) tdnn: OfflineTdnnModelConfig,
    pub(super) tokens: *const std::ffi::c_char,
    pub(super) num_threads: i32,
    pub(super) debug: i32,
    pub(super) provider: *const std::ffi::c_char,
    pub(super) model_type: *const std::ffi::c_char,
    pub(super) modeling_unit: *const std::ffi::c_char,
    pub(super) bpe_vocab: *const std::ffi::c_char,
    pub(super) telespeech_ctc: *const std::ffi::c_char,
    pub(super) sense_voice: OfflineSenseVoiceModelConfig,
    pub(super) moonshine: OfflineMoonshineModelConfig,
    pub(super) fire_red_asr: OfflineFireRedAsrModelConfig,
    pub(super) dolphin: OfflineDolphinModelConfig,
    pub(super) zipformer_ctc: OfflineZipformerCtcModelConfig,
    pub(super) canary: OfflineCanaryModelConfig,
    pub(super) wenet_ctc: OfflineWenetCtcModelConfig,
    pub(super) omnilingual: OfflineOmnilingualAsrCtcModelConfig,
    pub(super) medasr: OfflineMedAsrCtcModelConfig,
    pub(super) funasr_nano: OfflineFunASRNanoModelConfig,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineLMConfig {
    pub(super) model: *const std::ffi::c_char,
    pub(super) scale: f32,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct HomophoneReplacerConfig {
    pub(super) dict_dir: *const std::ffi::c_char,
    pub(super) lexicon: *const std::ffi::c_char,
    pub(super) rule_fsts: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineRecognizerConfig {
    pub(super) feat_config: FeatureConfig,
    pub(super) model_config: OfflineModelConfig,
    pub(super) lm_config: OfflineLMConfig,
    pub(super) decoding_method: *const std::ffi::c_char,
    pub(super) max_active_paths: i32,
    pub(super) hotwords_file: *const std::ffi::c_char,
    pub(super) hotwords_score: f32,
    pub(super) rule_fsts: *const std::ffi::c_char,
    pub(super) rule_fars: *const std::ffi::c_char,
    pub(super) blank_penalty: f32,
    pub(super) hr: HomophoneReplacerConfig,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineTtsVitsModelConfig {
    pub(super) model: *const std::ffi::c_char,
    pub(super) lexicon: *const std::ffi::c_char,
    pub(super) tokens: *const std::ffi::c_char,
    pub(super) data_dir: *const std::ffi::c_char,
    pub(super) noise_scale: f32,
    pub(super) noise_scale_w: f32,
    pub(super) length_scale: f32,
    pub(super) dict_dir: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineTtsMatchaModelConfig {
    pub(super) acoustic_model: *const std::ffi::c_char,
    pub(super) vocoder: *const std::ffi::c_char,
    pub(super) lexicon: *const std::ffi::c_char,
    pub(super) tokens: *const std::ffi::c_char,
    pub(super) data_dir: *const std::ffi::c_char,
    pub(super) noise_scale: f32,
    pub(super) length_scale: f32,
    pub(super) dict_dir: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineTtsKokoroModelConfig {
    pub(super) model: *const std::ffi::c_char,
    pub(super) voices: *const std::ffi::c_char,
    pub(super) tokens: *const std::ffi::c_char,
    pub(super) data_dir: *const std::ffi::c_char,
    pub(super) length_scale: f32,
    pub(super) dict_dir: *const std::ffi::c_char,
    pub(super) lexicon: *const std::ffi::c_char,
    pub(super) lang: *const std::ffi::c_char,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineTtsKittenModelConfig {
    pub(super) model: *const std::ffi::c_char,
    pub(super) voices: *const std::ffi::c_char,
    pub(super) tokens: *const std::ffi::c_char,
    pub(super) data_dir: *const std::ffi::c_char,
    pub(super) length_scale: f32,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineTtsZipvoiceModelConfig {
    pub(super) tokens: *const std::ffi::c_char,
    pub(super) encoder: *const std::ffi::c_char,
    pub(super) decoder: *const std::ffi::c_char,
    pub(super) vocoder: *const std::ffi::c_char,
    pub(super) data_dir: *const std::ffi::c_char,
    pub(super) lexicon: *const std::ffi::c_char,
    pub(super) feat_scale: f32,
    pub(super) t_shift: f32,
    pub(super) target_rms: f32,
    pub(super) guidance_scale: f32,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineTtsModelConfig {
    pub(super) vits: OfflineTtsVitsModelConfig,
    pub(super) num_threads: i32,
    pub(super) debug: i32,
    pub(super) provider: *const std::ffi::c_char,
    pub(super) matcha: OfflineTtsMatchaModelConfig,
    pub(super) kokoro: OfflineTtsKokoroModelConfig,
    pub(super) kitten: OfflineTtsKittenModelConfig,
    pub(super) zipvoice: OfflineTtsZipvoiceModelConfig,
}
#[repr(C)]
#[derive(Default)]
pub(super) struct OfflineTtsConfig {
    pub(super) model: OfflineTtsModelConfig,
    pub(super) rule_fsts: *const std::ffi::c_char,
    pub(super) max_num_sentences: i32,
    pub(super) rule_fars: *const std::ffi::c_char,
    pub(super) silence_scale: f32,
}
