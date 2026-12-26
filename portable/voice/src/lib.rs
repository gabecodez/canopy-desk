//! PortAudio to Vosk, without a Python callback per audio frame.
//! The caller owns both handles and keeps them open until capture returns.
use std::ffi::{c_int, c_ulong, c_void};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

pub struct Session {
    stopped: AtomicU8,
    level: AtomicU8,
}

#[no_mangle]
pub extern "C" fn voice_new() -> *mut Session {
    Box::into_raw(Box::new(Session {
        stopped: AtomicU8::new(0),
        level: AtomicU8::new(0),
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
        for block in rx {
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
            return status;
        }
        reader.join().unwrap_or(-2)
    })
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
