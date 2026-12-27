//! App-owned web typography and YouTube tools, with messaging confined to an isolated world.
use super::*;
use serde_json::{Value, json};

pub(crate) fn world(mtm: MainThreadMarker) -> Retained<WKContentWorld> {
    unsafe { WKContentWorld::worldWithName(ns_string!("DooTube Tools"), mtm) }
}
const SOURCE: &str = concat!(
    "(() => {if(location.origin !== 'https://www.youtube.com') return;\n",
    include_str!("power/runtime.js"),
    "\n",
    include_str!("power/feed.js"),
    "\n",
    include_str!("power/folders.js"),
    "\n",
    include_str!("power/playlist.js"),
    "\n",
    include_str!("power/transcript.js"),
    "\n",
    include_str!("power/playback.js"),
    "\n",
    include_str!("power/community.js"),
    "\n",
    include_str!("power/dearrow.js"),
    "\nDT.start();})();"
);
pub(crate) fn install(controller: &WKUserContentController, mtm: MainThreadMarker) {
    let world = world(mtm);
    let font = settings::web_font(mtm);
    let font_script = web::web_font_script(font.as_deref());
    unsafe {
        for (source, time) in [
            (
                font_script.as_str(),
                WKUserScriptInjectionTime::AtDocumentStart,
            ),
            (SOURCE, WKUserScriptInjectionTime::AtDocumentEnd),
        ] {
            controller.addUserScript(
                &WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(
                    WKUserScript::alloc(mtm),
                    &ns(source),
                    time,
                    true,
                    &world,
                ),
            );
        }
    }
}
pub(crate) fn eval(web: &WKWebView, code: &str, mtm: MainThreadMarker) {
    unsafe {
        web.evaluateJavaScript_inFrame_inContentWorld_completionHandler(
            &ns(code),
            None,
            &world(mtm),
            None,
        )
    };
}
pub(crate) fn update(web: &WKWebView, mtm: MainThreadMarker) {
    eval(
        web,
        &format!("globalThis.DT?.settings({})", power_prefs::public()),
        mtm,
    );
}
fn reply(web: &WKWebView, token: &str, value: Value, mtm: MainThreadMarker) {
    eval(
        web,
        &format!("globalThis.DT?.resolve({}, {})", json!(token), value),
        mtm,
    );
}
fn desktop(url: &Url) -> bool {
    url.origin().ascii_serialization() == "https://www.youtube.com"
        && url.username().is_empty()
        && url.password().is_none()
}
fn authorize(url: &Url, message: &Value, settings: &Value) -> bool {
    let enabled = |key: &str| settings[key].as_bool() == Some(true);
    let matches = |path: &str, param: &str, field: &str| {
        url.path() == path
            && url
                .query_pairs()
                .find(|(k, _)| k == param)
                .is_some_and(|(_, v)| !v.is_empty() && Some(v.as_ref()) == message[field].as_str())
    };
    match message["type"].as_str().unwrap_or("") {
        "getSettings" => true,
        "copy" | "summary" | "dislikes" => {
            matches("/watch", "v", "id")
                && match message["type"].as_str() {
                    Some("copy") => enabled("transcriptEnabled"),
                    Some("summary") => enabled("transcriptEnabled") && enabled("summaryEnabled"),
                    _ => enabled("dislikes"),
                }
        }
        "dearrow" => {
            enabled("dearrow")
                && (url.path() == "/"
                    || url.path().starts_with("/feed/")
                    || url.path() == "/results"
                    || url.path() == "/watch"
                    || url.path() == "/playlist"
                    || url.path().starts_with("/@")
                    || url.path().starts_with("/channel/")
                    || url.path().starts_with("/c/")
                    || url.path().starts_with("/user/"))
                && message["ids"].as_array().is_some_and(|ids| {
                    !ids.is_empty()
                        && ids.len() <= 20
                        && ids.iter().all(|id| {
                            id.as_str().is_some_and(|s| {
                                s.len() == 11
                                    && s.bytes().all(|b| {
                                        b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
                                    })
                            })
                        })
                })
        }
        kind if kind.starts_with("playlist:") => {
            enabled("playlistTools") && matches("/playlist", "list", "playlistId")
        }
        "save" => message["patch"].as_object().is_some_and(|patch| {
            !patch.is_empty()
                && patch.keys().all(|k| match k.as_str() {
                    "folders" | "activeFolder" => {
                        enabled("foldersEnabled")
                            && (url.path() == "/"
                                || url.path().starts_with("/feed/")
                                || url.path() == "/results")
                    }
                    "speed" => enabled("speedEnabled") && url.path() == "/watch",
                    _ => false,
                })
        }),
        _ => false,
    }
}
impl AppDelegate {
    pub(crate) fn on_power_request(
        &self,
        incoming: &WKScriptMessage,
        web: &WKWebView,
        body: &AnyObject,
    ) {
        let Some(text) = body
            .downcast_ref::<NSString>()
            .filter(|s| s.length() <= 2_000_000)
        else {
            return;
        };
        // Font reconciliation is read-only and also used on Music; the Watch tools
        // below still require the desktop Watch pane and URL.
        if text.isEqualToString(ns_string!("webFont")) {
            if self.mode_of(web).is_some()
                && main_frame_url(incoming).is_some_and(|url| web::is_web_font_page(&url))
            {
                let mtm = self.mtm();
                let script = web::set_web_font_script(settings::web_font(mtm).as_deref());
                eval(web, &script, mtm);
            }
            return;
        }
        if self.mode_of(web) != Some(Mode::YouTube)
            || !main_frame_url(incoming).is_some_and(|url| desktop(&url))
        {
            return;
        }
        let Some(url) = (unsafe { web.URL() })
            .and_then(|url| url.absoluteString())
            .and_then(|s| Url::parse(&s.to_string()).ok())
            .filter(desktop)
        else {
            return;
        };
        let Ok(packet) = serde_json::from_str::<Value>(&text.to_string()) else {
            return;
        };
        let Some(token) = packet["token"]
            .as_str()
            .filter(|s| s.len() == 36 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
        else {
            return;
        };
        let mtm = self.mtm();
        let message = &packet["message"];
        let settings = power_prefs::public();
        let fail = |error: &str| reply(web, token, json!({"ok":false,"error":error}), mtm);
        if !authorize(&url, message, &settings) {
            fail("The page or tool setting changed.");
            return;
        }
        let kind = message["type"].as_str().unwrap_or("");
        match kind {
            "getSettings" => reply(web, token, json!({"ok":true,"settings":settings}), mtm),
            "save" => match power_prefs::save_page_patch(&message["patch"]) {
                Ok(()) => {
                    reply(web, token, json!({"ok":true}), mtm);
                    update(web, mtm);
                    self.refresh_settings();
                }
                Err(e) => fail(&e),
            },
            "copy" => {
                use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
                let Some(text) = message["text"]
                    .as_str()
                    .filter(|s| !s.is_empty() && s.len() <= 1_900_000)
                else {
                    fail("Transcript is empty or too large to copy.");
                    return;
                };
                let board = NSPasteboard::generalPasteboard();
                board.clearContents();
                if board.setString_forType(&ns(text), unsafe { NSPasteboardTypeString }) {
                    reply(web, token, json!({"ok":true}), mtm);
                } else {
                    fail("Could not write the clipboard.");
                }
            }
            _ => {
                if kind == "summary" {
                    let transcript = message["transcript"].as_str().unwrap_or("");
                    if transcript.trim().is_empty() || transcript.len() > 180_000 {
                        fail("Transcript is empty or exceeds the 180,000-byte limit.");
                        return;
                    }
                    let Some(endpoint) = settings["endpoint"]
                        .as_str()
                        .filter(|s| !s.is_empty() && Some(*s) == message["endpoint"].as_str())
                    else {
                        fail("Set a summary endpoint in Settings first.");
                        return;
                    };
                    let detail = format!(
                        "Send the transcript of video {} ({} bytes) to {} using model {}?",
                        message["id"].as_str().unwrap_or(""),
                        transcript.len(),
                        endpoint,
                        settings["model"].as_str().unwrap_or("")
                    );
                    if !lists::confirm(mtm, "Send this transcript?", &detail, "Send Transcript") {
                        fail("Transcript was not sent.");
                        return;
                    }
                }
                let cfg = power_prefs::connection(kind);
                let playlist = kind.starts_with("playlist:");
                let message = message.clone();
                let token = token.to_owned();
                std::thread::spawn(move || {
                    let result = if playlist {
                        power_playlist::request(&message, &cfg)
                    } else {
                        power_services::request(&message, &cfg)
                    }
                    .unwrap_or_else(|e| json!({"ok":false,"error":e}));
                    on_main(move |this| {
                        if let Some(pane) = this.pane(Mode::YouTube) {
                            reply(&pane.web, &token, result, this.mtm())
                        }
                    });
                });
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requests_must_match_current_route_and_feature() {
        let u = Url::parse("https://www.youtube.com/watch?v=aaaaaaaaaaa").unwrap();
        let m = json!({"type":"summary","id":"aaaaaaaaaaa"});
        assert!(authorize(
            &u,
            &m,
            &json!({"summaryEnabled":true,"transcriptEnabled":true})
        ));
        assert!(!authorize(&u, &m, &json!({"transcriptEnabled":true})));
        assert!(!authorize(
            &u,
            &json!({"id":"bbbbbbbbbbb","type":"dislikes"}),
            &json!({"dislikes":true})
        ));
        assert!(!authorize(
            &u,
            &json!({"type":"playlist:connect","playlistId":"a"}),
            &json!({"playlistTools":true})
        ));
        assert!(!authorize(
            &u,
            &json!({"type":"save","patch":{"endpoint":"https://elsewhere.example/"}}),
            &json!({"speedEnabled":true})
        ));
        assert!(authorize(
            &u,
            &json!({"type":"dearrow","ids":["aaaaaaaaaaa"]}),
            &json!({"dearrow":true})
        ));
        assert!(!authorize(
            &u,
            &json!({"type":"dearrow","ids":["bad"]}),
            &json!({"dearrow":true})
        ));
        assert!(!desktop(
            &Url::parse("https://www.youtube.com:444/watch").unwrap()
        ));
    }
    #[test]
    fn page_tools_cannot_act_outside_their_page_or_setting() {
        let url = |path: &str| Url::parse(&format!("https://www.youtube.com{path}")).unwrap();
        let all = json!({"transcriptEnabled":true,"playlistTools":true,"foldersEnabled":true,
            "speedEnabled":true,"dearrow":true});
        let allowed = |path: &str, message: Value| authorize(&url(path), &message, &all);

        let playlist = json!({"type":"playlist:remove","playlistId":"PL1"});
        assert!(allowed("/playlist?list=PL1", playlist.clone()));
        assert!(!allowed("/playlist?list=PL2", playlist.clone()));
        assert!(!authorize(
            &url("/playlist?list=PL1"),
            &playlist,
            &json!({})
        ));

        let copy = json!({"type":"copy","id":"abc"});
        assert!(allowed("/watch?v=abc", copy.clone()));
        assert!(!allowed("/shorts/abc", copy));
        assert!(!allowed("/watch?v=", json!({"type":"copy","id":""})));

        assert!(allowed(
            "/watch?v=a",
            json!({"type":"save","patch":{"speed":2}})
        ));
        assert!(allowed(
            "/feed/subscriptions",
            json!({"type":"save","patch":{"folders":[]}})
        ));
        assert!(!allowed(
            "/watch?v=a",
            json!({"type":"save","patch":{"folders":[]}})
        ));
        assert!(!allowed("/watch?v=a", json!({"type":"save","patch":{}})));
        assert!(!allowed(
            "/watch?v=a",
            json!({"type":"save","patch":{"speed":2,"endpoint":"x"}})
        ));

        let ids = vec!["aaaaaaaaaaa"; 21];
        assert!(!allowed("/", json!({"type":"dearrow","ids":ids})));
        assert!(!allowed("/", json!({"type":"unknown"})));
    }
}
