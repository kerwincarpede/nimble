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

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

#[tauri::command]
pub(crate) fn bar_tooltips(
    window: tauri::WebviewWindow,
    tooltips: Vec<BarTooltip>,
    side: Side,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if window.label().starts_with("bar-") {
        let target = window.clone();
        return window
            .run_on_main_thread(move || native::apply(&target, &tooltips, side))
            .map_err(|error| error.to_string());
    }
    let _ = (window, tooltips, side);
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

    use super::{BarTooltip, Side};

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

    pub(super) fn apply(window: &tauri::WebviewWindow, tooltips: &[BarTooltip], side: Side) {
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
        for view in content.subviews().to_vec() {
            if view
                .identifier()
                .is_some_and(|identifier| identifier.to_string() == IDENTIFIER)
            {
                view.removeFromSuperview();
            }
        }
        window.setAllowsToolTipsWhenApplicationIsInactive(true);
        for tooltip in tooltips {
            place(mtm, &content, tooltip, side);
        }
    }

    fn place(mtm: MainThreadMarker, content: &NSView, tooltip: &BarTooltip, side: Side) {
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
        view.setAutoresizingMask(free_margins(side, content.isFlipped()));
        content.addSubview(&view);
        view.setToolTip(Some(&NSString::from_str(&tooltip.text)));
    }

    fn free_margins(side: Side, flipped: bool) -> NSAutoresizingMaskOptions {
        let (above, below) = if flipped {
            (
                NSAutoresizingMaskOptions::ViewMinYMargin,
                NSAutoresizingMaskOptions::ViewMaxYMargin,
            )
        } else {
            (
                NSAutoresizingMaskOptions::ViewMaxYMargin,
                NSAutoresizingMaskOptions::ViewMinYMargin,
            )
        };
        match side {
            Side::Top | Side::Left => below | NSAutoresizingMaskOptions::ViewMaxXMargin,
            Side::Bottom => above | NSAutoresizingMaskOptions::ViewMaxXMargin,
            Side::Right => below | NSAutoresizingMaskOptions::ViewMinXMargin,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_name_stays_with_its_row_when_the_window_grows_for_a_panel() {
            use NSAutoresizingMaskOptions as Margin;
            assert_eq!(
                free_margins(Side::Top, false),
                Margin::ViewMinYMargin | Margin::ViewMaxXMargin
            );
            assert_eq!(
                free_margins(Side::Bottom, false),
                Margin::ViewMaxYMargin | Margin::ViewMaxXMargin
            );
            assert_eq!(
                free_margins(Side::Bottom, true),
                Margin::ViewMinYMargin | Margin::ViewMaxXMargin
            );
            assert_eq!(
                free_margins(Side::Right, false),
                Margin::ViewMinYMargin | Margin::ViewMinXMargin
            );
        }
    }
}
