// Master volume of the default output device, for the island's volume bar.
use serde_json::{json, Value};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};

fn endpoint() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eConsole)?;
        dev.Activate(CLSCTX_ALL, None)
    }
}

#[tauri::command]
pub async fn volume_get() -> Value {
    std::thread::spawn(|| -> windows::core::Result<Value> {
        let ep = endpoint()?;
        unsafe { Ok(json!({ "level": ep.GetMasterVolumeLevelScalar()?, "muted": ep.GetMute()?.as_bool() })) }
    })
    .join()
    .ok()
    .and_then(|r| r.ok())
    .unwrap_or(Value::Null)
}

#[tauri::command]
pub async fn volume_set(level: Option<f32>, muted: Option<bool>) -> Result<(), String> {
    std::thread::spawn(move || -> windows::core::Result<()> {
        let ep = endpoint()?;
        unsafe {
            if let Some(l) = level {
                ep.SetMasterVolumeLevelScalar(l.clamp(0.0, 1.0), std::ptr::null())?;
            }
            if let Some(m) = muted {
                ep.SetMute(m, std::ptr::null())?;
            }
        }
        Ok(())
    })
    .join()
    .map_err(|_| "audio thread failed".to_string())?
    .map_err(|e| e.to_string())
}
