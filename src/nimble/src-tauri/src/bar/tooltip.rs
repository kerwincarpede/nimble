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
pub(crate) fn bar_tooltips(
    window: tauri::WebviewWindow,
    tooltips: Vec<BarTooltip>,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if window.label().starts_with("bar-") {
        let target = window.clone();
        return window
            .run_on_main_thread(move || native::apply(&target, &tooltips))
            .map_err(|error| error.to_string());
    }
    let _ = (window, tooltips);
    Err("This window has no Workspace bar.".into())
}

#[cfg(target_os = "macos")]
mod native {
    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
    use objc2_app_kit::{
        NSAutoresizingMaskOptions, NSResponder, NSUserInterfaceItemIdentification, NSView, NSWindow,
    };
    use objc2_foundation::{NSObject, NSPoint, NSRect, NSSize, NSString};

    use super::BarTooltip;

    const IDENTIFIER: &str = "nimble-bar-tooltip";

    define_class!(
        #[unsafe(super(NSView, NSResponder, NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "NimbleBarTooltip"]
        struct TooltipView;

        impl TooltipView {
            #[unsafe(method(hitTest:))]
            fn hit_test(&self, _point: NSPoint) -> *mut NSView {
                std::ptr::null_mut()
            }
        }
    );

    pub(super) fn apply(window: &tauri::WebviewWindow, tooltips: &[BarTooltip]) {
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
        window.setAllowsToolTipsWhenApplicationIsInactive(true);
        for tooltip in tooltips {
            place(mtm, &content, tooltip);
        }
    }

    fn place(mtm: MainThreadMarker, content: &NSView, tooltip: &BarTooltip) {
        let y = if content.isFlipped() {
            tooltip.y
        } else {
            content.bounds().size.height - tooltip.y - tooltip.height
        };
        let frame = NSRect::new(
            NSPoint::new(tooltip.x, y),
            NSSize::new(tooltip.width, tooltip.height),
        );
        let view = TooltipView::alloc(mtm).set_ivars(());
        let view: Retained<TooltipView> = unsafe { msg_send![super(view), initWithFrame: frame] };
        view.setIdentifier(Some(&NSString::from_str(IDENTIFIER)));
        if !content.isFlipped() {
            view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinYMargin);
        }
        content.addSubview(&view);
        view.setToolTip(Some(&NSString::from_str(&tooltip.text)));
    }
}
