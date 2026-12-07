use serde::Deserialize;

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct BarTooltip {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    text: String,
}

#[tauri::command]
pub(crate) fn bar_tooltip(
    window: tauri::WebviewWindow,
    tooltip: Option<BarTooltip>,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if window.label().starts_with("bar-") {
        let target = window.clone();
        return window
            .run_on_main_thread(move || native::apply(&target, tooltip))
            .map_err(|error| error.to_string());
    }
    let _ = (window, tooltip);
    Err("This window has no Workspace bar.".into())
}

#[cfg(target_os = "macos")]
mod native {
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSAutoresizingMaskOptions, NSUserInterfaceItemIdentification, NSView, NSWindow,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

    use super::BarTooltip;

    const IDENTIFIER: &str = "nimble-bar-tooltip";

    pub(super) fn apply(window: &tauri::WebviewWindow, tooltip: Option<BarTooltip>) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let Ok(pointer) = window.ns_window() else {
            return;
        };
        let Some(window) = (unsafe { pointer.cast::<NSWindow>().as_ref() }) else {
            return;
        };
        let Some(content) = window.contentView() else {
            return;
        };
        for view in content.subviews().iter() {
            if view
                .identifier()
                .is_some_and(|identifier| identifier.to_string() == IDENTIFIER)
            {
                view.removeFromSuperview();
            }
        }
        let Some(tooltip) = tooltip else {
            return;
        };
        let y = if content.isFlipped() {
            tooltip.y
        } else {
            content.bounds().size.height - tooltip.y - tooltip.height
        };
        let frame = NSRect::new(
            NSPoint::new(tooltip.x, y),
            NSSize::new(tooltip.width, tooltip.height),
        );
        let view = NSView::initWithFrame(NSView::alloc(mtm), frame);
        view.setIdentifier(Some(&NSString::from_str(IDENTIFIER)));
        view.setToolTip(Some(&NSString::from_str(&tooltip.text)));
        if !content.isFlipped() {
            view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinYMargin);
        }
        window.setAllowsToolTipsWhenApplicationIsInactive(true);
        content.addSubview(&view);
    }
}
