use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSnapshot {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub source: Option<String>,
    pub status: Option<String>,
    pub track_id: Option<String>,
    pub can_toggle: bool,
    pub can_next: bool,
    pub can_previous: bool,
}

#[tauri::command]
pub async fn get_media_snapshot() -> Result<MediaSnapshot, String> {
    tauri::async_runtime::spawn_blocking(read_media_snapshot)
        .await
        .map_err(|error| format!("Media worker failed: {error}"))?
}

#[tauri::command]
pub async fn get_media_artwork(track_id: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || read_media_artwork(&track_id))
        .await
        .map_err(|error| format!("Media artwork worker failed: {error}"))?
}

#[tauri::command]
pub async fn control_media(action: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || send_media_command(&action))
        .await
        .map_err(|error| format!("Media command worker failed: {error}"))?
}

#[cfg(windows)]
struct ComApartment;

#[cfg(windows)]
impl ComApartment {
    fn initialize() -> Result<Self, String> {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .map_err(|error| format!("COM MTA initialization failed: {error}"))?;
        Ok(Self)
    }
}

#[cfg(windows)]
impl Drop for ComApartment {
    fn drop(&mut self) {
        unsafe { windows::Win32::System::Com::CoUninitialize() };
    }
}

#[cfg(windows)]
fn read_media_snapshot() -> Result<MediaSnapshot, String> {
    use windows::{
        Media::Control::GlobalSystemMediaTransportControlsSessionManager,
    };

    let _apartment = ComApartment::initialize()?;
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|error| error.to_string())?
        .join()
        .map_err(|error| error.to_string())?;

    let session = match manager.GetCurrentSession() {
        Ok(session) => session,
        Err(_) => return Ok(MediaSnapshot::default()),
    };

    let properties = session
        .TryGetMediaPropertiesAsync()
        .map_err(|error| error.to_string())?
        .join()
        .map_err(|error| error.to_string())?;
    let playback = session
        .GetPlaybackInfo()
        .map_err(|error| error.to_string())?;
    let controls = playback.Controls().map_err(|error| error.to_string())?;
    let status = playback.PlaybackStatus().map_err(|error| error.to_string())?;

    let title = non_empty(properties.Title().map_err(|error| error.to_string())?.to_string());
    let artist = non_empty(properties.Artist().map_err(|error| error.to_string())?.to_string());
    let album = non_empty(properties.AlbumTitle().map_err(|error| error.to_string())?.to_string());
    let source = non_empty(session.SourceAppUserModelId().map_err(|error| error.to_string())?.to_string());

    let cache_key = media_cache_key(
        source.as_deref().unwrap_or_default(),
        title.as_deref().unwrap_or_default(),
        artist.as_deref().unwrap_or_default(),
        album.as_deref().unwrap_or_default(),
    );

    let status = if status == windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing {
        "playing"
    } else if status == windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused {
        "paused"
    } else if status == windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus::Stopped {
        "stopped"
    } else if status == windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed {
        "closed"
    } else {
        "changing"
    };

    Ok(MediaSnapshot {
        title,
        artist,
        album,
        source,
        status: Some(status.to_string()),
        track_id: Some(cache_key),
        can_toggle: controls.IsPlayPauseToggleEnabled().unwrap_or(false)
            || controls.IsPlayEnabled().unwrap_or(false)
            || controls.IsPauseEnabled().unwrap_or(false),
        can_next: controls.IsNextEnabled().unwrap_or(false),
        can_previous: controls.IsPreviousEnabled().unwrap_or(false),
    })
}

#[cfg(windows)]
fn read_media_artwork(expected_track_id: &str) -> Result<Option<String>, String> {
    use windows::{
        Media::Control::GlobalSystemMediaTransportControlsSessionManager,
    };

    let _apartment = ComApartment::initialize()?;
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|error| error.to_string())?
        .join()
        .map_err(|error| error.to_string())?;
    let session = manager
        .GetCurrentSession()
        .map_err(|_| "There is no active media session.".to_string())?;
    let properties = session
        .TryGetMediaPropertiesAsync()
        .map_err(|error| error.to_string())?
        .join()
        .map_err(|error| error.to_string())?;

    let source = session.SourceAppUserModelId().map_err(|error| error.to_string())?.to_string();
    let title = properties.Title().map_err(|error| error.to_string())?.to_string();
    let artist = properties.Artist().map_err(|error| error.to_string())?.to_string();
    let album = properties.AlbumTitle().map_err(|error| error.to_string())?.to_string();
    let current_track_id = media_cache_key(&source, &title, &artist, &album);

    if current_track_id != expected_track_id {
        return Ok(None);
    }

    Ok(cached_artwork(&current_track_id, || read_artwork(&properties)))
}

#[cfg(windows)]
fn media_cache_key(source: &str, title: &str, artist: &str, album: &str) -> String {
    format!("{source}\u{1f}{title}\u{1f}{artist}\u{1f}{album}")
}

#[cfg(windows)]
fn send_media_command(action: &str) -> Result<bool, String> {
    use windows::{
        Media::Control::GlobalSystemMediaTransportControlsSessionManager,
    };

    let _apartment = ComApartment::initialize()?;
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|error| error.to_string())?
        .join()
        .map_err(|error| error.to_string())?;
    let session = manager
        .GetCurrentSession()
        .map_err(|_| "There is no active media session.".to_string())?;

    let playback = session.GetPlaybackInfo().map_err(|error| error.to_string())?;
    let controls = playback.Controls().map_err(|error| error.to_string())?;
    let operation = match action {
        "toggle" => {
            if controls.IsPlayPauseToggleEnabled().unwrap_or(false) {
                session.TryTogglePlayPauseAsync()
            } else {
                let status = playback.PlaybackStatus().map_err(|error| error.to_string())?;
                if status == windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing {
                    if !controls.IsPauseEnabled().unwrap_or(false) {
                        return Ok(false);
                    }
                    session.TryPauseAsync()
                } else {
                    if !controls.IsPlayEnabled().unwrap_or(false) {
                        return Ok(false);
                    }
                    session.TryPlayAsync()
                }
            }
        }
        "next" => {
            if !controls.IsNextEnabled().unwrap_or(false) {
                return Ok(false);
            }
            session.TrySkipNextAsync()
        }
        "previous" => {
            if !controls.IsPreviousEnabled().unwrap_or(false) {
                return Ok(false);
            }
            session.TrySkipPreviousAsync()
        }
        _ => return Err("Unsupported media command.".to_string()),
    }
    .map_err(|error| error.to_string())?;

    operation.join().map_err(|error| error.to_string())
}

#[cfg(windows)]
fn read_artwork(
    properties: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<String> {
    use windows::Storage::Streams::DataReader;

    let thumbnail = properties.Thumbnail().ok()?;
    let stream = thumbnail.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }

    let input = stream.GetInputStreamAt(0).ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    reader.LoadAsync(size as u32).ok()?.join().ok()?;

    let mut bytes = vec![0_u8; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    let content_type = stream.ContentType().ok()?.to_string();
    if !content_type.starts_with("image/") {
        return None;
    }

    Some(format!("data:{content_type};base64,{}", STANDARD.encode(bytes)))
}

#[cfg(windows)]
fn cached_artwork(
    key: &str,
    load: impl FnOnce() -> Option<String>,
) -> Option<String> {
    static CACHE: OnceLock<Mutex<(String, Option<String>)>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new((String::new(), None)));
    let mut cached = cache.lock().ok()?;
    if cached.0 == key {
        return cached.1.clone();
    }

    let artwork = load();
    *cached = (key.to_string(), artwork.clone());
    artwork
}

fn non_empty(value: String) -> Option<String> {
    let value = value.trim().to_string();
    (!value.is_empty()).then_some(value)
}

#[cfg(not(windows))]
fn read_media_snapshot() -> Result<MediaSnapshot, String> {
    Ok(MediaSnapshot::default())
}

#[cfg(not(windows))]
fn read_media_artwork(_track_id: &str) -> Result<Option<String>, String> {
    Ok(None)
}

#[cfg(not(windows))]
fn send_media_command(_action: &str) -> Result<bool, String> {
    Err("Media controls are only available on Windows.".to_string())
}
