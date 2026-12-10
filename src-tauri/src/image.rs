//! Pictures pasted into the talk bar. Claude Code takes a picture by its path, so each
//! one goes into a file in the cache folder. A day later the file is removed.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager};

const FOLDER: &str = "images";
const KEEP: Duration = Duration::from_secs(24 * 60 * 60);
const MOST_BYTES: usize = 30 * 1024 * 1024;

static COUNT: AtomicU32 = AtomicU32::new(0);

/// Saves the picture in the body of the call. Gives the path of its file.
#[tauri::command]
pub async fn image_save(app: AppHandle, request: Request<'_>) -> Result<String, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("Odyn got no picture.".into());
    };
    let kind = kind(bytes).ok_or("Odyn can paste PNG, JPEG, GIF and WebP pictures only.")?;
    if bytes.len() > MOST_BYTES {
        return Err("The picture is larger than 30 MB.".into());
    }
    let cache = app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string())?;
    let folder = cache.join(FOLDER);
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    remove_old(&folder);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let file = folder.join(format!("{}-{count}.{kind}", now.as_millis()));
    fs::write(&file, bytes).map_err(|error| format!("The picture could not be saved: {error}"))?;
    Ok(file.to_string_lossy().into_owned())
}

/// The file extension for the picture's format, read from its first bytes.
fn kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("jpg")
    } else if bytes.starts_with(b"GIF8") {
        Some("gif")
    } else if bytes.len() > 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

fn remove_old(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let changed = entry.metadata().and_then(|meta| meta.modified());
        let age = changed.ok().and_then(|changed| changed.elapsed().ok());
        if age.is_some_and(|age| age > KEEP) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_formats_by_their_first_bytes() {
        assert_eq!(kind(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
        assert_eq!(kind(&[0xff, 0xd8, 0xff, 0xe0]), Some("jpg"));
        assert_eq!(kind(b"GIF89a"), Some("gif"));
        assert_eq!(kind(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(kind(b"RIFF\0\0\0\0WAVEfmt "), None);
        assert_eq!(kind(b"%PDF-1.7"), None);
        assert_eq!(kind(b""), None);
    }
}
