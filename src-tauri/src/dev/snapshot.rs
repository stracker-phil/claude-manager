//! `claude-manager dev snapshot <path>`: a PNG of a window, drawn by WebKit and AppKit instead of read from the
//! screen, so scripts/dev can capture the window while it stays in the background, covered or on another
//! Space, and the owner keeps the keyboard focus. The web view's snapshot gets the window's own traffic lights
//! (as a background window draws them) and its rounded corners, so it looks like a capture of the window.
//! `keep_painting` keeps a covered window's page running for the scripts that drive it.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{msg_send, sel};
use objc2_app_kit::{
    NSAffineTransformNSAppKitAdditions, NSBezierPath, NSBitmapImageFileType, NSBitmapImageRep,
    NSCompositingOperation, NSGraphicsContext, NSImage, NSWindingRule, NSWindowButton,
};
use objc2_foundation::{NSAffineTransform, NSDictionary, NSError, NSPoint, NSRect, NSSize};
use objc2_web_kit::WKWebView;
use tauri::{AppHandle, Manager, WebviewWindow};

use crate::error::{AppError, AppResult};

/// WebKit answers within a frame or two; a window that never paints must not hang the CLI.
const TIMEOUT: Duration = Duration::from_secs(10);

/// The corner radius of a macOS window with a toolbar, in points.
const CORNER_RADIUS: f64 = 16.0;

/// Writes the window `label` (the main window by default) to `path` as a PNG at the screen's pixel density,
/// and returns the path.
pub async fn snapshot(app: &AppHandle, label: Option<String>, path: PathBuf) -> AppResult<String> {
    let label = label.unwrap_or_else(|| crate::window::MAIN.to_string());
    let window = app
        .get_webview_window(&label)
        .ok_or_else(|| AppError::NotFound(format!("No window `{label}` to snapshot")))?;
    let (sender, reply) = tokio::sync::oneshot::channel::<Result<(), String>>();
    let target = path.clone();
    window
        .with_webview(move |webview| {
            // SAFETY: on macOS `inner` is the window's live WKWebView, and this closure runs on the main thread.
            let Some(web_view) = (unsafe { Retained::retain(webview.inner().cast::<WKWebView>()) })
            else {
                let _ = sender.send(Err("The window has no web view".into()));
                return;
            };
            let sender = Mutex::new(Some(sender));
            let view = web_view.clone();
            let done = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
                // SAFETY: WebKit passes either a valid image or a valid error, each for the block's duration.
                let result = match (unsafe { image.as_ref() }, unsafe { error.as_ref() }) {
                    (Some(image), _) => {
                        window_image(image, &view).and_then(|png| write_png(&png, &target))
                    }
                    (None, Some(error)) => Err(error.localizedDescription().to_string()),
                    (None, None) => Err("WebKit returned no image".into()),
                };
                if let Some(sender) = sender.lock().ok().and_then(|mut s| s.take()) {
                    let _ = sender.send(result);
                }
            });
            // SAFETY: no configuration means the visible bounds after the next paint; WebKit retains the block.
            unsafe { web_view.takeSnapshotWithConfiguration_completionHandler(None, &done) };
        })
        .map_err(|e| AppError::Internal(format!("Couldn't reach the web view: {e}")))?;
    match tokio::time::timeout(TIMEOUT, reply).await {
        Ok(Ok(Ok(()))) => Ok(path.display().to_string()),
        Ok(Ok(Err(message))) => Err(AppError::Io(format!(
            "Couldn't snapshot `{label}`: {message}"
        ))),
        Ok(Err(_)) => Err(AppError::Internal("The snapshot was dropped".into())),
        Err(_) => Err(AppError::Internal(format!(
            "`{label}` didn't paint a snapshot in time"
        ))),
    }
}

/// With `CLAUDE_MANAGER_BACKGROUND=1` (the windows of scripts/dev), keeps the window's page visible to WebKit
/// while the window is covered or on another Space. WebKit otherwise marks it hidden and stops animation frames,
/// so a sheet that fades in or a list that glides never finishes, and the snapshot shows the page mid-way.
/// Uses WebKit's private `_setWindowOcclusionDetectionEnabled:`, only in debug builds and only when present.
pub fn keep_painting(window: &WebviewWindow) {
    if !super::background() {
        return;
    }
    let result = window.with_webview(|webview| {
        // SAFETY: on macOS `inner` is the window's live WKWebView, and this closure runs on the main thread.
        let Some(web_view) = (unsafe { webview.inner().cast::<WKWebView>().as_ref() }) else {
            return;
        };
        let disable = sel!(_setWindowOcclusionDetectionEnabled:);
        if web_view.respondsToSelector(disable) {
            // SAFETY: the selector exists (checked above) and takes one BOOL.
            let _: () = unsafe { msg_send![web_view, _setWindowOcclusionDetectionEnabled: false] };
        }
    });
    if let Err(e) = result {
        log::warn!("Couldn't keep the covered window painting: {e}");
    }
}

/// The web view's snapshot with the window's traffic lights drawn on and its corners cut round.
fn window_image(
    snapshot: &NSImage,
    web_view: &WKWebView,
) -> Result<Retained<NSBitmapImageRep>, String> {
    let tiff = snapshot
        .TIFFRepresentation()
        .ok_or("The snapshot has no bitmap")?;
    let bitmap = NSBitmapImageRep::imageRepWithData(&tiff).ok_or("The snapshot has no bitmap")?;
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)
        .ok_or("The snapshot can't be drawn on")?;
    let size = bitmap.size();
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    draw_traffic_lights(&context, web_view, size);
    cut_corners(&context, size);
    context.flushGraphics();
    NSGraphicsContext::restoreGraphicsState_class();
    Ok(bitmap)
}

/// Draws the window's close, minimize and zoom buttons where they sit over the web view; `size` is the
/// drawing's size, which may differ from the web view's in points.
fn draw_traffic_lights(context: &NSGraphicsContext, web_view: &WKWebView, size: NSSize) {
    let Some(window) = web_view.window() else {
        return;
    };
    let view = web_view.convertRect_toView(web_view.bounds(), None);
    let scale = size.width / view.size.width;
    for kind in [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ] {
        let Some(button) = window.standardWindowButton(kind) else {
            continue;
        };
        if button.isHidden() {
            continue;
        }
        let bounds = button.bounds();
        let at = button.convertRect_toView(bounds, None);
        context.saveGraphicsState();
        let place = NSAffineTransform::transform();
        place.scaleBy(scale);
        place.translateXBy_yBy(at.origin.x - view.origin.x, at.origin.y - view.origin.y);
        place.concat();
        button.displayRectIgnoringOpacity_inContext(bounds, context);
        context.restoreGraphicsState();
    }
}

/// Clears what lies outside the window's rounded corners.
fn cut_corners(context: &NSGraphicsContext, size: NSSize) {
    let rect = NSRect::new(NSPoint::new(0.0, 0.0), size);
    let outside = NSBezierPath::bezierPathWithRect(rect);
    outside.appendBezierPath(&NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
        rect,
        CORNER_RADIUS,
        CORNER_RADIUS,
    ));
    outside.setWindingRule(NSWindingRule::EvenOdd);
    context.setCompositingOperation(NSCompositingOperation::Clear);
    outside.fill();
}

fn write_png(bitmap: &NSBitmapImageRep, path: &Path) -> Result<(), String> {
    // SAFETY: an empty property dictionary is valid for every file type.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .ok_or("The snapshot couldn't be encoded as PNG")?;
    std::fs::write(path, png.to_vec()).map_err(|e| e.to_string())
}
