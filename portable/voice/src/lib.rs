//! PortAudio to Vosk, without a Python callback per audio frame.
//! The caller owns both handles and keeps them open until capture returns.
mod commands;
use std::ffi::{c_int, c_ulong, c_void};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;

pub struct Session {
    stopped: AtomicU8,
    level: AtomicU8,
    replay: Mutex<Vec<i16>>,
}

#[no_mangle]
pub extern "C" fn voice_new() -> *mut Session {
    Box::into_raw(Box::new(Session {
        stopped: AtomicU8::new(0),
        level: AtomicU8::new(0),
        replay: Mutex::new(Vec::new()),
    }))
}

/// # Safety
/// Pass the result of voice_new exactly once, after all calls have returned.
#[no_mangle]
pub unsafe extern "C" fn voice_free(session: *mut Session) {
    drop(Box::from_raw(session))
}

#[no_mangle]
pub extern "C" fn voice_stop(session: &Session) {
    session.stopped.store(1, Relaxed);
}

#[no_mangle]
pub extern "C" fn voice_level(session: &Session) -> u8 {
    session.level.load(Relaxed)
}

type Read = unsafe extern "C" fn(*mut c_void, *mut i16, c_ulong) -> c_int;
type Accept = unsafe extern "C" fn(*mut c_void, *const i16, c_int) -> c_int;
type Endpoint = extern "C" fn() -> c_int;

fn meter(samples: &[i16]) -> u8 {
    let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
    (peak / 110).min(100) as u8
}

/// # Safety
/// Session must be live. Pass a running mono int16 PortAudio input stream,
/// a Vosk recognizer at the same rate, Pa_ReadStream, vosk_recognizer_accept_waveform_s
/// and a synchronous endpoint callback. No other thread may use these handles.
#[no_mangle]
pub unsafe extern "C" fn voice_capture(
    session: &Session,
    stream: *mut c_void,
    recognizer: *mut c_void,
    rate: u32,
    hold: c_int,
    read: Read,
    accept: Accept,
    endpoint: Endpoint,
) -> c_int {
    if !(8000..=384000).contains(&rate) || stream.is_null() || recognizer.is_null() {
        return -1;
    }
    let frames = rate / 50;
    let seconds = if hold != 0 { 30 } else { 12 };
    // Vosk sometimes spends several hundred ms inside one decoder call.
    // Keep reading on a dedicated thread, with two seconds of bounded slack.
    let (tx, rx) = std::sync::mpsc::sync_channel(100);
    let stream_address = stream as usize;
    std::thread::scope(|scope| {
        let reader = scope.spawn(move || {
            for _ in 0..seconds * 50 {
                if session.stopped.load(Relaxed) != 0 {
                    return 0;
                }
                let mut block = vec![0i16; frames as usize];
                if read(
                    stream_address as *mut c_void,
                    block.as_mut_ptr(),
                    frames as c_ulong,
                ) != 0
                {
                    return -2;
                }
                session.level.store(meter(&block), Relaxed);
                if tx.try_send(block).is_err() {
                    return -2;
                }
            }
            if hold != 0 {
                -4
            } else {
                0
            }
        });
        // Release stops the producer. Decode every block up to the release.
        let mut history = Vec::with_capacity(rate as usize);
        let max_samples = rate as usize * 6;
        for block in rx {
            // Only short commands can be retried. Never decode a truncated phrase.
            if history.len() <= max_samples {
                history.extend_from_slice(&block);
            }
            let status = match accept(recognizer, block.as_ptr(), frames as c_int) {
                0 => continue,
                1 => match endpoint() {
                    0 => continue,
                    1 if hold == 0 => 1,
                    1 => continue,
                    _ => -3,
                },
                _ => -3,
            };
            voice_stop(session);
            if status == 1 && history.len() <= max_samples {
                *session.replay.lock().unwrap() = history;
            }
            return status;
        }
        let result = reader.join().unwrap_or(-2);
        if result == 0 && history.len() <= max_samples {
            *session.replay.lock().unwrap() = history;
        }
        result
    })
}

/// # Safety
/// Call after capture with a fresh Vosk recognizer at the original rate and
/// a matching accept_waveform_s function. Audio is consumed exactly once.
#[no_mangle]
pub unsafe extern "C" fn voice_retry(
    session: &Session,
    recognizer: *mut c_void,
    accept: Accept,
) -> c_int {
    let samples = std::mem::take(&mut *session.replay.lock().unwrap());
    if samples.is_empty() || recognizer.is_null() {
        return 0;
    }
    if accept(recognizer, samples.as_ptr(), samples.len() as c_int) < 0 {
        -1
    } else {
        1
    }
}

type Write = unsafe extern "C" fn(*mut c_void, *const i16, c_ulong) -> c_int;

/// # Safety
/// Provide a live mono int16 PortAudio output stream, its Pa_WriteStream,
/// and a readable buffer of len little-endian mono samples. The caller owns
/// the stream until playback returns. Stop can be signaled from the UI.
#[no_mangle]
pub unsafe extern "C" fn voice_play(
    session: &Session,
    stream: *mut c_void,
    write: Write,
    pcm: *const u8,
    len: usize,
    source: u32,
    rate: u32,
) -> c_int {
    if stream.is_null()
        || pcm.is_null()
        || len == 0
        || len > 32_000_000
        || !(8000..=192000).contains(&source)
        || !(8000..=384000).contains(&rate)
    {
        return -1;
    }
    let samples = std::slice::from_raw_parts(pcm, len * 2);
    let get = |i: usize| i16::from_le_bytes([samples[2 * i], samples[2 * i + 1]]) as f64;
    let mut block = vec![0i16; rate as usize / 50];
    let ratio = source as f64 / rate as f64;
    let count = (len as f64 / ratio) as usize;
    for start in (0..count).step_by(block.len()) {
        if session.stopped.load(Relaxed) != 0 {
            break;
        }
        let size = block.len().min(count - start);
        for (offset, sample) in block[..size].iter_mut().enumerate() {
            let position = (start + offset) as f64 * ratio;
            let i = (position as usize).min(len - 1);
            let a = get(i);
            *sample = (a + (get((i + 1).min(len - 1)) - a) * position.fract()) as i16;
        }
        session.level.store(meter(&block[..size]), Relaxed);
        match write(stream, block.as_ptr(), size as c_ulong) {
            0 | -9980 => (), // paOutputUnderflowed, the following block is still valid
            _ => return -2,
        }
    }
    session.level.store(0, Relaxed);
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    extern "C" fn read(_: *mut c_void, _: *mut i16, _: c_ulong) -> i32 {
        std::thread::sleep(std::time::Duration::from_micros(200));
        0
    }
    extern "C" fn accept(_: *mut c_void, _: *const i16, _: i32) -> i32 {
        1
    }
    extern "C" fn speech() -> i32 {
        1
    }
    #[test]
    fn peak_saturates() {
        assert_eq!(meter(&[0, -220, 10]), 2);
        assert_eq!(meter(&[i16::MIN]), 100);
    }
    #[test]
    fn only_tap_finishes_on_endpoint() {
        unsafe {
            let ptr = voice_new();
            let capture = |hold| {
                voice_capture(
                    &*ptr,
                    ptr.cast(),
                    ptr.cast(),
                    16000,
                    hold,
                    read,
                    accept,
                    speech,
                )
            };
            assert_eq!(capture(0), 1);
            assert_eq!(capture(0), 0);
            (*ptr).stopped.store(0, Relaxed);
            assert_eq!(capture(1), -4);
            voice_stop(&*ptr);
            assert_eq!(capture(1), 0);
            voice_free(ptr);
        }
    }
}
