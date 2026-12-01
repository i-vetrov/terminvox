//! Web preview pane: a second system web view laid over a pane of the window. It only shows pages.
//!
//! What a page in it can and cannot do:
//! - It is a separate web view with its own content process, not an iframe in ours.
//! - It can reach none of the app's commands: no capability names this web view, and Tauri rejects every
//!   command that comes from a remote origin without one (tauri `src/webview/mod.rs`, `on_message`).
//!   Re-check that rule when upgrading Tauri.
//! - Storage is private (incognito) and gone when the pane closes.
//! - Only http and https load. Pop-ups, new windows, downloads, camera, microphone and location are refused.
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use tauri::webview::{NewWindowResponse, PageLoadEvent, PermissionResponse, WebviewBuilder};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, Url, Webview, WebviewUrl, Window};

#[derive(Default)]
pub struct Preview(Mutex<Option<Webview>>);

/// Where the pane is, in CSS pixels of the main page.
#[derive(Clone, Copy, serde::Deserialize)]
pub struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

// A phone browser, so sites that pick their layout by user agent serve the mobile one.
const PHONE_UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";

/// Pages we are willing to show: the web, and never the app's own origin.
pub fn allowed(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https") && !matches!(url.host_str(), None | Some("tauri.localhost"))
}

fn place(view: &Webview, r: Rect) -> tauri::Result<()> {
    view.set_position(LogicalPosition::new(r.x, r.y))?;
    view.set_size(LogicalSize::new(r.w.max(1.0), r.h.max(1.0)))
}

fn take(state: &Preview) -> Option<Webview> {
    state.0.lock().unwrap().take()
}

/// Show `url` in the pane. A new web view every time: the user agent is fixed at creation, and nothing
/// (cookies, history) should carry over from the page before.
#[tauri::command]
pub async fn preview_open(app: AppHandle, window: Window, state: State<'_, Preview>, url: String, rect: Rect, mobile: bool) -> Result<(), String> {
    static N: AtomicU32 = AtomicU32::new(0);
    let url = Url::parse(&url).map_err(|e| e.to_string())?;
    if !allowed(&url) {
        return Err("Only http and https pages can be shown".into());
    }
    if let Some(old) = take(&state) {
        let _ = old.close();
    }
    let label = format!("preview-{}", N.fetch_add(1, Ordering::Relaxed));
    let (nav, opener) = (app.clone(), app.clone());
    let own = label.clone();
    let mut builder = WebviewBuilder::new(&label, WebviewUrl::External(url))
        .incognito(true)
        .devtools(false)
        .on_navigation(|url| allowed(url) || url.as_str() == "about:blank")
        // a link that wants a new tab or window loads here instead; pop-ups never open
        .on_new_window(move |url, _| {
            if allowed(&url)
                && let Some(view) = opener.get_webview(&own)
            {
                std::thread::spawn(move || view.navigate(url));
            }
            NewWindowResponse::Deny
        })
        .on_download(|_, _| false)
        .on_permission_request(|_, _| PermissionResponse::Deny)
        .on_page_load(move |view, load| {
            // the header shows where you really are, redirects included
            let _ = nav.emit_to("main", "preview-page", (view.label(), load.url().as_str(), matches!(load.event(), PageLoadEvent::Finished)));
        });
    if mobile {
        builder = builder.user_agent(PHONE_UA);
    }
    let view = window
        .add_child(builder, LogicalPosition::new(rect.x, rect.y), LogicalSize::new(rect.w.max(1.0), rect.h.max(1.0)))
        .map_err(|e| e.to_string())?;
    *state.0.lock().unwrap() = Some(view);
    Ok(())
}

/// Follow the pane as it moves or resizes; `visible: false` gets the web view out of the way of a dialog.
#[tauri::command]
pub async fn preview_place(state: State<'_, Preview>, rect: Rect, visible: bool) -> Result<(), String> {
    let guard = state.0.lock().unwrap();
    let Some(view) = guard.as_ref() else { return Ok(()) };
    if visible {
        place(view, rect).and_then(|_| view.show())
    } else {
        view.hide()
    }
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn preview_reload(state: State<'_, Preview>) -> Result<(), String> {
    match state.0.lock().unwrap().as_ref() {
        Some(view) => view.reload().map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

#[tauri::command]
pub async fn preview_close(state: State<'_, Preview>) -> Result<(), String> {
    match take(&state) {
        Some(view) => view.close().map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_pages_are_allowed() {
        let ok = |s: &str| allowed(&Url::parse(s).unwrap());
        assert!(ok("https://example.com/a?b#c"));
        assert!(ok("http://localhost:5173/"));
        assert!(!ok("file:///etc/passwd"));
        assert!(!ok("tauri://localhost/"));
        assert!(!ok("http://tauri.localhost/")); // the app's own origin on Windows
        assert!(!ok("javascript:alert(1)"));
        assert!(!ok("data:text/html,hi"));
        assert!(!ok("ipc://localhost/pty_spawn"));
    }
}
