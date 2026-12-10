//! The microphone. It is open only while the talk key is held. The sound stays in memory,
//! becomes text at the release, and is then dropped. No file is written unless asked for.

use crate::speech;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};
use odyn_core::audio::{self, SPEECH_RATE, Take, wav};
use odyn_core::config::Config;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;
use tauri::{AppHandle, Manager, State};

/// The last recording, in the app's cache folder: only with `keep_recording` in the
/// configuration file, to make test recordings. It is sent nowhere.
const FILE: &str = "recordings/last.wav";

#[cfg(target_os = "macos")]
const WHERE: &str = "Allow it in System Settings, Privacy & Security, Microphone, for Odyn \
    or for the terminal that started Odyn. Then start Odyn again.";
#[cfg(target_os = "windows")]
const WHERE: &str = "Allow it in Settings, Privacy & security, Microphone: turn on \
    \"Let desktop apps access your microphone\".";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const WHERE: &str = "Check that your user may use the sound devices.";

struct Recording {
    /// The open microphone. It closes when this is dropped.
    _stream: Stream,
    take: Arc<Mutex<Take>>,
    since: Instant,
}

/// The recording that runs now, if one does.
#[derive(Default)]
pub struct Mic(Mutex<Option<Recording>>);

impl Mic {
    /// True while the talk key is held and the microphone records.
    pub fn is_open(&self) -> bool {
        locked(&self.0).is_some()
    }
}

/// What a hold of the talk key gave.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Heard {
    /// The key was only tapped. Nothing was heard.
    Tap,
    /// The words of the recording. The owner sees them before anything is sent.
    Text { text: String },
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens the microphone and records until `mic_stop`.
#[tauri::command(async)]
pub fn mic_start(app: AppHandle, mic: State<Mic>) -> Result<(), String> {
    let since = Instant::now();
    let mut current = locked(&mic.0);
    if current.is_some() {
        return Ok(());
    }
    if refused() {
        return Err(format!("Odyn may not use the microphone. {WHERE}"));
    }
    let (stream, take) = open().map_err(sentence)?;
    let _stream = stream;
    *current = Some(Recording {
        _stream,
        take,
        since,
    });
    speech::warm(&app);
    Ok(())
}

/// Closes the microphone, and gives what it heard as text unless the key was only tapped.
#[tauri::command(async)]
pub fn mic_stop(app: AppHandle, mic: State<Mic>) -> Result<Heard, String> {
    let Some(recording) = locked(&mic.0).take() else {
        return Ok(Heard::Tap);
    };
    let held = recording.since.elapsed();
    drop(recording._stream);
    let take = locked(&recording.take);
    // A microphone that is slow to open can give nothing in a short hold.
    if audio::is_tap(held) || take.seconds() == 0.0 {
        return Ok(Heard::Tap);
    }
    if take.is_silent() {
        return Err(format!(
            "The microphone gave only silence. If the system asked you just now whether Odyn \
             may use the microphone, allow it and record again. If not: {WHERE}"
        ));
    }
    let config = Config::read(&speech::data(&app)?);
    let file = file(&app)?;
    if config.as_ref().is_ok_and(|config| config.keep_recording) {
        let saved = wav::write(&file, &take.speech(), SPEECH_RATE);
        saved.map_err(|error| format!("The recording could not be saved: {error}"))?;
    } else {
        // Also removes a recording that an older Odyn left there.
        let _ = std::fs::remove_file(&file);
    }
    let text = speech::hear(&app, &config?, &take.samples())?;
    Ok(Heard::Text { text })
}

/// Closes the microphone and drops the recording unheard: the hold became a shortcut.
#[tauri::command(async)]
pub fn mic_drop(mic: State<Mic>) {
    locked(&mic.0).take();
}

fn file(app: &AppHandle) -> Result<PathBuf, String> {
    let cache = app.path().app_cache_dir();
    let cache =
        cache.map_err(|error| format!("Odyn found no folder for the recording: {error}"))?;
    Ok(cache.join(FILE))
}

fn sentence(error: cpal::Error) -> String {
    match error.kind() {
        ErrorKind::PermissionDenied => format!("Odyn may not use the microphone. {WHERE}"),
        ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable => {
            "Odyn found no microphone. Connect one, or choose an input device in the sound \
             settings of the system."
                .into()
        }
        _ => format!("The microphone could not be opened: {error}"),
    }
}

/// Opens the default microphone as the system has it set, and starts to take its sound.
fn open() -> Result<(Stream, Arc<Mutex<Take>>), cpal::Error> {
    let device = cpal::default_host().default_input_device();
    let device = device.ok_or(ErrorKind::DeviceNotAvailable)?;
    let config = device.default_input_config()?;
    let take = Take::new(config.sample_rate(), config.channels());
    let take = Arc::new(Mutex::new(take));
    let heard = take.clone();
    let format = config.sample_format();
    let config = StreamConfig::from(config);
    let stream = match format {
        SampleFormat::F32 => listen::<f32>(&device, config, heard),
        SampleFormat::I16 => listen::<i16>(&device, config, heard),
        SampleFormat::U16 => listen::<u16>(&device, config, heard),
        SampleFormat::I32 => listen::<i32>(&device, config, heard),
        SampleFormat::U8 => listen::<u8>(&device, config, heard),
        _ => Err(ErrorKind::UnsupportedConfig.into()),
    }?;
    stream.play()?;
    Ok((stream, take))
}

fn listen<T>(
    device: &cpal::Device,
    config: StreamConfig,
    take: Arc<Mutex<Take>>,
) -> Result<Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let hear = move |sound: &[T], _: &cpal::InputCallbackInfo| {
        locked(&take).push(sound.iter().map(|sample| f32::from_sample(*sample)));
    };
    let warn = |error| eprintln!("Odyn's recording had a problem: {error}");
    device.build_input_stream(config, hear, warn, None)
}

/// True when macOS already refuses the microphone. It then gives silence, and no error.
#[cfg(target_os = "macos")]
fn refused() -> bool {
    use objc2::{class, msg_send};
    #[link(name = "AVFoundation", kind = "framework")]
    unsafe extern "C" {}
    let audio = objc2_foundation::ns_string!("soun");
    // 1 is "restricted" and 2 is "denied". With 0, macOS asks when the microphone opens.
    let status: isize =
        unsafe { msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: audio] };
    matches!(status, 1 | 2)
}

#[cfg(not(target_os = "macos"))]
fn refused() -> bool {
    false
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    // This asks macOS for the setting only. It opens no microphone and shows no prompt.
    #[test]
    fn the_permission_is_read_without_a_crash() {
        let _ = super::refused();
    }
}
