//! The two audio paths the core asks for, through cpal (CoreAudio, WASAPI, ALSA):
//!
//! - the speaker: an output stream on the default device whose callback fills each buffer
//!   from `Runtime::audio_out` (mono, the same sample in every channel);
//! - the microphone: an input stream on the default device, mixed to mono and handed to
//!   `Runtime::audio_in`.
//!
//! A stream lives as long as its value: dropping a [`Speaker`] or a [`Mic`] stops it.
//! For development, `--mute` replaces the speaker by a thread that pulls the same samples at
//! the same pace and throws them away (the send screen's bars still move), and `--no-mic`
//! opens no microphone at all.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use sono_app::app::MicError;
use sono_app::runtime::Runtime;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub enum Speaker {
    Device(#[allow(dead_code)] Stream),
    /// `--mute`: pulls in real time and plays nothing.
    Silent(Arc<AtomicBool>),
}

impl Drop for Speaker {
    fn drop(&mut self) {
        if let Speaker::Silent(stop) = self {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

impl Speaker {
    pub fn start(rt: Runtime, mute: bool) -> Result<Speaker, String> {
        if mute {
            let stop = Arc::new(AtomicBool::new(false));
            let flag = stop.clone();
            std::thread::Builder::new()
                .name("sono-silent-speaker".into())
                .spawn(move || {
                    let start = std::time::Instant::now();
                    let mut pulled = 0u64;
                    while !flag.load(Ordering::Relaxed) {
                        // 10 ms blocks at 48 kHz, paced by the clock
                        let _ = rt.audio_out(480, 48_000);
                        pulled += 480;
                        let due = Duration::from_secs_f64(pulled as f64 / 48_000.0);
                        if let Some(wait) = due.checked_sub(start.elapsed()) {
                            std::thread::sleep(wait);
                        }
                    }
                })
                .map_err(|e| e.to_string())?;
            return Ok(Speaker::Silent(stop));
        }
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or("no output device")?;
        let default = device.default_output_config().map_err(|e| e.to_string())?;
        // f32 when the device takes it at its default rate; else its own format, converted
        let rate = default.sample_rate();
        let format = if default.sample_format() == SampleFormat::F32 {
            SampleFormat::F32
        } else if device
            .supported_output_configs()
            .map(|mut all| all.any(|c| c.sample_format() == SampleFormat::F32 && c.min_sample_rate() <= rate && rate <= c.max_sample_rate()))
            .unwrap_or(false)
        {
            SampleFormat::F32
        } else {
            default.sample_format()
        };
        let config: StreamConfig = default.config();
        let stream = match format {
            SampleFormat::F32 => output::<f32>(&device, config, rt),
            SampleFormat::I16 => output::<i16>(&device, config, rt),
            SampleFormat::U16 => output::<u16>(&device, config, rt),
            SampleFormat::I32 => output::<i32>(&device, config, rt),
            SampleFormat::U8 => output::<u8>(&device, config, rt),
            SampleFormat::F64 => output::<f64>(&device, config, rt),
            other => return Err(format!("unsupported output format {other}")),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Speaker::Device(stream))
    }
}

fn output<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: StreamConfig, rt: Runtime) -> Result<Stream, cpal::Error> {
    let channels = config.channels.max(1) as usize;
    let rate = config.sample_rate;
    // development: SONO_TEE=<file> writes what the speaker plays (mono f32, the device's rate)
    let tee = std::env::var_os("SONO_TEE").and_then(|path| {
        eprintln!("[sonocode] speaker: {} Hz, {channels} channels, copying to {}", rate, path.to_string_lossy());
        let (tx, rx) = std::sync::mpsc::channel::<Vec<f32>>();
        let mut file = std::fs::File::create(path).ok()?;
        std::thread::spawn(move || {
            use std::io::Write;
            for block in rx {
                for v in block {
                    let _ = file.write_all(&v.to_le_bytes());
                }
            }
        });
        Some(tx)
    });
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            let frames = data.len() / channels;
            let mono = rt.audio_out(frames, rate);
            if let Some(tx) = &tee {
                let _ = tx.send(mono.clone());
            }
            for (frame, &v) in data.chunks_mut(channels).zip(mono.iter().chain(std::iter::repeat(&0.0))) {
                let s = T::from_sample(v);
                for out in frame {
                    *out = s;
                }
            }
        },
        |e| eprintln!("[sonocode] speaker: {e}"),
        None,
    )
}

pub enum Mic {
    Device(#[allow(dead_code)] Stream),
    /// `--no-mic`: nothing is opened (a test script may feed samples itself).
    Silent,
}

/// What opening the microphone gave.
pub enum MicOpen {
    Ready(Mic),
    /// macOS has not asked the person yet: the stream runs (opening it asks), and the answer
    /// waits for their choice ([`permission`]).
    Asking(Mic),
    Failed(MicError, String),
}

impl Mic {
    pub fn start(rt: Runtime, disabled: bool) -> MicOpen {
        if disabled {
            return MicOpen::Ready(Mic::Silent);
        }
        let before = permission();
        if before == Permission::Denied {
            return MicOpen::Failed(MicError::Denied, String::new());
        }
        let host = cpal::default_host();
        let Some(device) = host.default_input_device() else { return MicOpen::Failed(MicError::Unavailable, String::new()) };
        let config = match device.default_input_config() {
            Ok(c) => c,
            Err(e) => return MicOpen::Failed(classify(&e), e.to_string()),
        };
        let format = config.sample_format();
        let config: StreamConfig = config.config();
        let stream = match format {
            SampleFormat::F32 => input::<f32>(&device, config, rt),
            SampleFormat::I16 => input::<i16>(&device, config, rt),
            SampleFormat::U16 => input::<u16>(&device, config, rt),
            SampleFormat::I32 => input::<i32>(&device, config, rt),
            SampleFormat::U8 => input::<u8>(&device, config, rt),
            SampleFormat::F64 => input::<f64>(&device, config, rt),
            other => return MicOpen::Failed(MicError::Failed, format!("unsupported input format {other}")),
        };
        let stream = match stream {
            Ok(s) => s,
            Err(e) => return MicOpen::Failed(classify(&e), e.to_string()),
        };
        if let Err(e) = stream.play() {
            return MicOpen::Failed(classify(&e), e.to_string());
        }
        match permission() {
            Permission::Denied => MicOpen::Failed(MicError::Denied, String::new()),
            Permission::Undetermined => MicOpen::Asking(Mic::Device(stream)),
            Permission::Granted => MicOpen::Ready(Mic::Device(stream)),
        }
    }
}

fn classify(e: &cpal::Error) -> MicError {
    match e.kind() {
        cpal::ErrorKind::PermissionDenied => MicError::Denied,
        cpal::ErrorKind::DeviceNotAvailable => MicError::Unavailable,
        _ => MicError::Failed,
    }
}

fn input<T: SizedSample>(device: &cpal::Device, config: StreamConfig, rt: Runtime) -> Result<Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let channels = config.channels.max(1) as usize;
    let rate = config.sample_rate;
    let k = 1.0 / channels as f32;
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            let mono: Vec<f32> = data.chunks(channels).map(|frame| frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() * k).collect();
            rt.audio_in(mono, rate);
        },
        |e| eprintln!("[sonocode] microphone: {e}"),
        None,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // only macOS can say "denied" or "not asked yet"
pub enum Permission {
    Granted,
    Denied,
    /// macOS has not asked yet.
    Undetermined,
}

/// The microphone permission. macOS asks the person once, when an app first opens an input;
/// Windows and Linux have no per-app question that an app can read (a refusal in Windows'
/// privacy settings shows up as an input that fails to open, or as silence).
pub fn permission() -> Permission {
    #[cfg(target_os = "macos")]
    return mac::permission();
    #[cfg(not(target_os = "macos"))]
    Permission::Granted
}

#[cfg(target_os = "macos")]
mod mac {
    //! `[AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio]` through the
    //! Objective-C runtime: one call, not worth a bindings crate.
    use super::Permission;
    use std::ffi::{c_char, c_void};

    #[link(name = "AVFoundation", kind = "framework")]
    extern "C" {
        static AVMediaTypeAudio: *const c_void;
    }
    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> *const c_void;
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn objc_msgSend();
    }

    pub fn permission() -> Permission {
        // SAFETY: a class method taking one object and returning an NSInteger, called with
        // objc_msgSend cast to exactly that signature; the class exists in AVFoundation,
        // which is linked above.
        let status = unsafe {
            let class = objc_getClass(c"AVCaptureDevice".as_ptr());
            if class.is_null() {
                return Permission::Granted;
            }
            let sel = sel_registerName(c"authorizationStatusForMediaType:".as_ptr());
            let send: unsafe extern "C" fn(*const c_void, *const c_void, *const c_void) -> isize =
                std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
            send(class, sel, AVMediaTypeAudio)
        };
        // AVAuthorizationStatus: 0 not determined, 1 restricted, 2 denied, 3 authorized
        match status {
            0 => Permission::Undetermined,
            1 | 2 => Permission::Denied,
            _ => Permission::Granted,
        }
    }
}
