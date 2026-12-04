// Now playing, from Windows' own media session API (Spotify, browsers,
// Media Player... anything that shows in the volume flyout).
use base64::Engine;
use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;

fn session() -> windows::core::Result<Option<Session>> {
    static MGR: OnceLock<Mutex<Option<Manager>>> = OnceLock::new();
    let m = MGR.get_or_init(|| Mutex::new(None));
    let mut g = m.lock().unwrap();
    if g.is_none() {
        *g = Some(Manager::RequestAsync()?.join()?);
    }
    Ok(g.as_ref().unwrap().GetCurrentSession().ok())
}

fn thumb(s: &Session) -> Option<String> {
    let props = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let r = props.Thumbnail().ok()?;
    let stream = r.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 8_000_000 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    reader.LoadAsync(size).ok()?.join().ok()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf).ok()?;
    let ct = stream.ContentType().map(|h| h.to_string()).unwrap_or_default();
    let ct = if ct.is_empty() { "image/png".to_string() } else { ct };
    Some(format!("data:{ct};base64,{}", base64::engine::general_purpose::STANDARD.encode(buf)))
}

/// `with_thumb` is set by the island only when the track changed.
#[tauri::command]
pub async fn media_state(with_thumb: Option<bool>) -> Value {
    let run = move || -> windows::core::Result<Value> {
        let Some(s) = session()? else { return Ok(Value::Null) };
        let p = s.TryGetMediaPropertiesAsync()?.join()?;
        let info = s.GetPlaybackInfo()?;
        let playing = info.PlaybackStatus()? == Status::Playing;
        let tl = s.GetTimelineProperties().ok();
        let (pos, end) = tl
            .map(|t| {
                let pos = t.Position().map(|d| d.Duration).unwrap_or(0) as f64 / 1e7;
                let end = t.EndTime().map(|d| d.Duration).unwrap_or(0) as f64 / 1e7;
                (pos, end)
            })
            .unwrap_or((0.0, 0.0));
        let app = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
        Ok(json!({
            "title": p.Title()?.to_string(),
            "artist": p.Artist()?.to_string(),
            "album": p.AlbumTitle().map(|h| h.to_string()).unwrap_or_default(),
            "playing": playing,
            "app": app,
            "position": pos,
            "duration": end,
            "thumb": if with_thumb.unwrap_or(false) { thumb(&s) } else { None },
        }))
    };
    std::thread::spawn(move || run().unwrap_or(Value::Null)).join().unwrap_or(Value::Null)
}

#[tauri::command]
pub async fn media_control(action: String) -> Result<(), String> {
    std::thread::spawn(move || -> windows::core::Result<()> {
        let Some(s) = session()? else { return Ok(()) };
        match action.as_str() {
            "next" => {
                s.TrySkipNextAsync()?.join()?;
            }
            "prev" => {
                s.TrySkipPreviousAsync()?.join()?;
            }
            _ => {
                s.TryTogglePlayPauseAsync()?.join()?;
            }
        }
        Ok(())
    })
    .join()
    .map_err(|_| "media thread failed".to_string())?
    .map_err(|e| e.to_string())
}
