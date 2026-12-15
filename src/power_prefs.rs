//! Native storage and validation for the YouTube power controls.
use super::*;
use objc2_foundation::NSUserDefaults;
use serde_json::{Value, json};
use std::{collections::HashSet, ffi::c_void, ptr};

const DATA: &str = "PowerPreferences";
const SERVICE: &[u8] = b"DooTube Power Controls";

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    fn SecKeychainFindGenericPassword(
        keychain: *const c_void,
        service_len: u32,
        service: *const u8,
        account_len: u32,
        account: *const u8,
        length: *mut u32,
        data: *mut *mut c_void,
        item: *mut *mut c_void,
    ) -> i32;
    fn SecKeychainAddGenericPassword(
        keychain: *const c_void,
        service_len: u32,
        service: *const u8,
        account_len: u32,
        account: *const u8,
        length: u32,
        data: *const u8,
        item: *mut *mut c_void,
    ) -> i32;
    fn SecKeychainItemModifyAttributesAndData(
        item: *mut c_void,
        attrs: *const c_void,
        length: u32,
        data: *const u8,
    ) -> i32;
    fn SecKeychainItemFreeContent(attrs: *mut c_void, data: *mut c_void) -> i32;
    fn SecKeychainItemDelete(item: *mut c_void) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: *const c_void);
}

fn has_secret_item(account: &str) -> bool {
    let mut item = ptr::null_mut();
    let status = unsafe {
        SecKeychainFindGenericPassword(
            ptr::null(),
            SERVICE.len() as u32,
            SERVICE.as_ptr(),
            account.len() as u32,
            account.as_ptr(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut item,
        )
    };
    if status == 0 && !item.is_null() {
        unsafe { CFRelease(item) };
        true
    } else {
        false
    }
}
pub(crate) fn has_secret(field: &str) -> bool {
    match field {
        "key" => has_secret_item("api-key"),
        "clientSecret" => has_secret_item("oauth-client-secret"),
        _ => false,
    }
}
fn secret(account: &str) -> String {
    let mut data = ptr::null_mut();
    let mut len = 0;
    let status = unsafe {
        SecKeychainFindGenericPassword(
            ptr::null(),
            SERVICE.len() as u32,
            SERVICE.as_ptr(),
            account.len() as u32,
            account.as_ptr(),
            &mut len,
            &mut data,
            ptr::null_mut(),
        )
    };
    if status != 0 {
        return String::new();
    }
    let result = if len == 0 {
        String::new()
    } else {
        String::from_utf8_lossy(unsafe {
            std::slice::from_raw_parts(data.cast::<u8>(), len as usize)
        })
        .into_owned()
    };
    unsafe {
        SecKeychainItemFreeContent(ptr::null_mut(), data);
    }
    result
}
fn set_secret(account: &str, value: &str) -> Result<(), String> {
    let mut item = ptr::null_mut();
    let found = unsafe {
        SecKeychainFindGenericPassword(
            ptr::null(),
            SERVICE.len() as u32,
            SERVICE.as_ptr(),
            account.len() as u32,
            account.as_ptr(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut item,
        )
    };
    let status = if found == 0 {
        let status = unsafe {
            if value.is_empty() {
                SecKeychainItemDelete(item)
            } else {
                SecKeychainItemModifyAttributesAndData(
                    item,
                    ptr::null(),
                    value.len() as u32,
                    value.as_ptr(),
                )
            }
        };
        unsafe {
            CFRelease(item);
        }
        status
    } else if found == -25300 {
        if value.is_empty() {
            0
        } else {
            unsafe {
                SecKeychainAddGenericPassword(
                    ptr::null(),
                    SERVICE.len() as u32,
                    SERVICE.as_ptr(),
                    account.len() as u32,
                    account.as_ptr(),
                    value.len() as u32,
                    value.as_ptr(),
                    ptr::null_mut(),
                )
            }
        }
    } else {
        found
    };
    if status == 0 {
        Ok(())
    } else {
        Err(format!("Keychain error {status}"))
    }
}

pub(crate) fn speed_enabled() -> bool {
    settings::flag("PowerSpeed")
}
pub(crate) struct Connection {
    pub endpoint: String,
    pub model: String,
    pub prompt: String,
    pub key: String,
    pub client_id: String,
    pub client_secret: String,
}
pub(crate) fn connection(kind: &str) -> Connection {
    let data = stored();
    Connection {
        endpoint: text(&data, "endpoint"),
        model: text(&data, "model"),
        prompt: if kind == "summary" {
            text(&data, "summaryPrompt")
        } else {
            String::new()
        },
        key: if kind == "summary" {
            secret("api-key")
        } else {
            String::new()
        },
        client_id: if kind.starts_with("playlist:") {
            text(&data, "clientId")
        } else {
            String::new()
        },
        client_secret: if kind == "playlist:connect" {
            secret("oauth-client-secret")
        } else {
            String::new()
        },
    }
}
fn text(data: &Value, key: &str) -> String {
    data.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}
fn stored() -> Value {
    NSUserDefaults::standardUserDefaults()
        .stringForKey(&ns(DATA))
        .and_then(|s| serde_json::from_str(&s.to_string()).ok())
        .unwrap_or_else(|| json!({}))
}
fn store(data: &Value) {
    unsafe {
        NSUserDefaults::standardUserDefaults()
            .setObject_forKey(Some(&*ns(&data.to_string())), &ns(DATA));
    }
}

const BOOLS: &[(&str, &str)] = &[
    ("hideWatched", "PowerHideWatched"),
    ("focusHome", "PowerFocusHome"),
    ("focusRecs", "PowerFocusRecs"),
    ("focusComments", "PowerFocusComments"),
    ("focusEnd", "PowerFocusEnd"),
    ("cleanSearch", "PowerCleanSearch"),
    ("transcriptEnabled", "PowerTranscript"),
    ("summaryEnabled", "PowerSummary"),
    ("foldersEnabled", "PowerFolders"),
    ("playlistTools", "PowerPlaylistTools"),
    ("speedEnabled", "PowerSpeed"),
    ("scrollVolume", "PowerScrollVolume"),
    ("dislikes", "PowerDislikes"),
    ("dearrow", "PowerDeArrow"),
];
pub(crate) fn public() -> Value {
    let data = stored();
    let mut result = json!({"hideShorts": settings::flag(settings::HIDE_SHORTS), "watchedThreshold": data.get("watchedThreshold").cloned().unwrap_or(json!(90)), "endpoint": text(&data,"endpoint"), "model": text(&data,"model"), "summaryPrompt": text(&data,"summaryPrompt"), "folders": data.get("folders").cloned().unwrap_or(json!([])), "activeFolder": text(&data,"activeFolder"), "speed": data.get("speed").cloned().unwrap_or(json!(1)) });
    for (name, key) in BOOLS {
        result[*name] = json!(settings::flag(key));
    }
    result
}
fn allowed_prompt_char(c: char) -> bool {
    !c.is_control() || matches!(c, '\n' | '\r' | '\t')
}
fn validate(value: &Value) -> Result<(), String> {
    let obj = value.as_object().ok_or("Expected a settings object")?;
    for (key, v) in obj {
        let valid = match key.as_str() {
            "hideShorts" => v.is_boolean(),
            k if BOOLS.iter().any(|(name, _)| *name == k) => v.is_boolean(),
            "watchedThreshold" => v.as_u64().is_some_and(|n| (1..=100).contains(&n)),
            "speed" => v.as_f64().is_some_and(|n| {
                (0.25..=4.0).contains(&n) && (n * 20.0 - (n * 20.0).round()).abs() < 1e-8
            }),
            "endpoint" => v
                .as_str()
                .is_some_and(|s| s.is_empty() || valid_endpoint(s)),
            "model" | "activeFolder" => v
                .as_str()
                .is_some_and(|s| s.len() <= 256 && !s.chars().any(char::is_control)),
            "summaryPrompt" => v
                .as_str()
                .is_some_and(|s| s.len() <= 4000 && s.chars().all(allowed_prompt_char)),
            "folders" => valid_folders(v),
            _ => false,
        };
        if !valid {
            return Err(format!("Invalid setting: {key}"));
        }
    }
    if let (Some(folders), Some(active)) = (
        obj.get("folders").and_then(Value::as_array),
        obj.get("activeFolder").and_then(Value::as_str),
    ) {
        if !active.is_empty()
            && !folders
                .iter()
                .any(|f| f.get("name").and_then(Value::as_str) == Some(active))
        {
            return Err("Selected folder does not exist".into());
        }
    }
    Ok(())
}
fn valid_endpoint(s: &str) -> bool {
    if s != s.trim() || s.len() > 2048 || s.chars().any(char::is_control) {
        return false;
    }
    let authority = s
        .split_once("://")
        .map(|(_, rest)| rest.split('/').next().unwrap_or(""))
        .unwrap_or("");
    if authority.contains('@') {
        return false;
    }
    Url::parse(s).ok().is_some_and(|u| {
        u.username().is_empty()
            && u.password().is_none()
            && u.query().is_none()
            && u.fragment().is_none()
            && (u.scheme() == "https"
                || (u.scheme() == "http"
                    && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))))
    })
}
fn valid_folders(value: &Value) -> bool {
    let Some(folders) = value.as_array() else {
        return false;
    };
    if folders.len() > 256 {
        return false;
    }
    let mut names = HashSet::new();
    folders.iter().all(|f| {
        let Some(obj) = f.as_object() else { return false; };
        if obj.len() != 2 { return false; }
        let Some(name) = f.get("name").and_then(Value::as_str) else { return false; };
        if name.trim().is_empty()
            || name.trim().chars().count() > 128
            || name.len() > 512
            || name.chars().any(char::is_control)
            || !names.insert(name.trim().to_lowercase())
        {
            return false;
        }
        f.get("channels").and_then(Value::as_array).is_some_and(|channels| channels.len() <= 5000 && channels.iter().all(|c| c.as_str().is_some_and(|s| {
            if s.len() > 512 || s.chars().any(|c| c.is_whitespace() || c.is_control()) || s.contains(['?', '#']) { return false; }
            let parts: Vec<_> = s.strip_prefix('/').unwrap_or("").split('/').collect();
            matches!(parts.as_slice(), [handle] if handle.starts_with('@') && handle.len() > 1) || matches!(parts.as_slice(), ["channel" | "c" | "user", id] if !id.is_empty())
        })))
    })
}
fn apply_patch(patch: &Value) -> Result<(), String> {
    let mut merged = public();
    let obj = patch.as_object().ok_or("Expected settings object")?;
    for (k, v) in obj {
        merged[k] = v.clone();
    }
    validate(&merged)?;
    let old = stored();
    if obj.contains_key("endpoint") && text(&old, "endpoint") != text(&merged, "endpoint") {
        set_secret("api-key", "")?;
    }
    let mut data = old;
    for k in [
        "watchedThreshold",
        "endpoint",
        "model",
        "summaryPrompt",
        "folders",
        "activeFolder",
        "speed",
    ] {
        if let Some(v) = obj.get(k) {
            data[k] = v.clone();
        }
    }
    store(&data);
    if let Some(v) = obj.get("hideShorts").and_then(Value::as_bool) {
        settings::set_flag(settings::HIDE_SHORTS, v);
    }
    for (name, key) in BOOLS {
        if let Some(v) = obj.get(*name).and_then(Value::as_bool) {
            settings::set_flag(key, v);
        }
    }
    Ok(())
}
pub(crate) fn save_page_patch(patch: &Value) -> Result<(), String> {
    let obj = patch.as_object().ok_or("Expected a settings object")?;
    if obj
        .keys()
        .any(|k| !matches!(k.as_str(), "folders" | "activeFolder" | "speed"))
    {
        return Err("Setting cannot be changed by the page".into());
    }
    apply_patch(patch)
}
pub(crate) fn prompt_for_preset(preset: &str) -> Option<&'static str> {
    match preset {
        "default" => Some(""),
        "bullets" => Some(
            "Summarize the transcript into concise bullet takeaways with timestamps for key moments.",
        ),
        "actions" => Some(
            "Extract concrete action items, decisions, and next steps from the transcript as a checklist.",
        ),
        "code" => Some(
            "Summarize the technical concepts, architectures, and any code snippets or commands mentioned in the transcript.",
        ),
        _ => None,
    }
}
pub(crate) fn apply_ollama_preset() -> Result<(), String> {
    let current_model = text(&stored(), "model");
    let patch = if current_model.trim().is_empty() {
        json!({"endpoint": "http://localhost:11434/v1/chat/completions", "model": "llama3.2"})
    } else {
        json!({"endpoint": "http://localhost:11434/v1/chat/completions"})
    };
    apply_patch(&patch)?;
    set_secret("api-key", "")
}
pub(crate) fn set_connection_field(field: &str, value: &str) -> Result<(), String> {
    let max_len = if field == "summaryPrompt" { 4000 } else { 2048 };
    let bad_chars = if field == "summaryPrompt" {
        value.chars().any(|c| !allowed_prompt_char(c))
    } else {
        value.chars().any(char::is_control)
    };
    if value.len() > max_len || bad_chars {
        return Err("Invalid connection value".into());
    }
    match field {
        "key" => set_secret("api-key", value),
        "clientSecret" => set_secret("oauth-client-secret", value),
        "endpoint" | "model" | "summaryPrompt" => apply_patch(&json!({(field): value.trim()})),
        "clientId" => {
            let mut data = stored();
            data[field] = json!(value.trim());
            store(&data);
            Ok(())
        }
        _ => Err("Unknown connection field".into()),
    }
}
pub(crate) fn set_number(name: &str, value: Value) -> Result<(), String> {
    apply_patch(&json!({(name): value}))
}
pub(crate) fn field_value(name: &str) -> String {
    match name {
        "endpoint" | "model" | "summaryPrompt" | "clientId" => text(&stored(), name),
        "key" | "clientSecret" => String::new(),
        "watchedThreshold" | "speed" => public()[name].to_string(),
        _ => String::new(),
    }
}

impl AppDelegate {
    pub(crate) fn export_power_settings(&self) {
        use objc2_app_kit::{NSModalResponseOK, NSSavePanel};
        let backup = json!({"format":"dootube.power-settings", "version":1, "settings":public(), "native":settings::backup_native()});
        let panel = NSSavePanel::savePanel(self.mtm());
        panel.setNameFieldStringValue(ns_string!("DooTube Settings.json"));
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        if let Some(path) = panel.URL().and_then(|u| u.path()) {
            match std::fs::write(
                path.to_string(),
                serde_json::to_vec_pretty(&backup).unwrap(),
            ) {
                Ok(()) => self.show_notice("Exported your settings."),
                Err(e) => self.show_notice(&format!("Couldn't export settings: {e}")),
            }
        }
    }
    pub(crate) fn import_power_settings(&self) {
        use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
        let panel = NSOpenPanel::openPanel(self.mtm());
        panel.setCanChooseDirectories(false);
        panel.setAllowsMultipleSelection(false);
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        let Some(path) = panel.URL().and_then(|u| u.path()) else {
            return;
        };
        let result = std::fs::read(path.to_string())
            .map_err(|e| e.to_string())
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).map_err(|e| e.to_string()))
            .and_then(|backup| {
                if backup.get("format").and_then(Value::as_str) != Some("dootube.power-settings")
                    || backup.get("version").and_then(Value::as_u64) != Some(1)
                    || backup.as_object().is_none_or(|o| o.len() != 4)
                {
                    return Err("Not a DooTube settings backup".into());
                }
                let data = backup.get("settings").ok_or("Missing settings")?;
                let native = backup.get("native").ok_or("Missing native settings")?;
                validate(data)?;
                settings::validate_native(native)?;
                if data
                    .as_object()
                    .is_none_or(|o| o.len() != public().as_object().unwrap().len())
                {
                    return Err("Incomplete settings backup".into());
                }
                if data.get("hideShorts") != native.get(settings::HIDE_SHORTS) {
                    return Err("Inconsistent Shorts setting".into());
                }
                apply_patch(data)?;
                self.restore_native_settings(native);
                Ok(())
            });
        match result {
            Ok(()) => {
                self.apply_page_prefs();
                self.refresh_settings();
                self.show_notice("Imported your settings.");
            }
            Err(e) => self.show_notice(&format!("Couldn't import settings: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_or_secret_fields() {
        assert!(validate(&json!({"key":"secret"})).is_err());
        assert!(validate(&json!({"speed":4.1})).is_err());
        assert!(validate(&json!({"speed":1.25})).is_ok());
        assert!(validate(&json!({"endpoint":"http://example.com"})).is_err());
        assert!(validate(&json!({"endpoint":"https://user:pass@example.com"})).is_err());
        assert!(validate(&json!({"endpoint":"https://@example.com"})).is_err());
        assert!(validate(&json!({"endpoint":" https://example.com/v1 "})).is_err());
        assert!(validate(&json!({"endpoint":"http://localhost:8080/v1"})).is_ok());
    }
    #[test]
    fn rejects_bad_folders_and_selection() {
        assert!(validate(&json!({"folders":[{"name":"News","channels":["/channel/abc"]}],"activeFolder":"News"})).is_ok());
        let thai_name = "ข่าวสารเทคโนโลยีและรายการโปรดประจำวันของฉันที่ติดตามอยู่เป็นประจำทุกสัปดาห์";
        assert!(thai_name.len() > 128 && thai_name.chars().count() < 128);
        assert!(
            validate(
                &json!({"folders":[{"name":thai_name,"channels":[]}],"activeFolder":thai_name})
            )
            .is_ok()
        );
        assert!(validate(&json!({"folders":[{"name":"News","channels":["https://evil.test"]}],"activeFolder":"News"})).is_err());
        assert!(validate(&json!({"folders":[],"activeFolder":"missing"})).is_err());
    }
}
