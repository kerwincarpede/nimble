use std::{any::Any, fmt, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Support {
    pub management: bool,
    pub layout: bool,
    pub drag: bool,
    pub animation: bool,
    pub automation: bool,
}

impl Support {
    pub const ALL: Self = Self {
        management: true,
        layout: true,
        drag: true,
        animation: true,
        automation: true,
    };
    pub const NONE: Self = Self {
        management: false,
        layout: false,
        drag: false,
        animation: false,
        automation: false,
    };

    pub(crate) fn on(self, macos: bool) -> Self {
        Self {
            automation: self.automation && macos,
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hiding {
    Park,
    Minimise,
}

trait NativeWindow: Any {
    fn same(&self, other: &(dyn NativeWindow + 'static)) -> bool;
}

impl<T: PartialEq + 'static> NativeWindow for T {
    fn same(&self, other: &(dyn NativeWindow + 'static)) -> bool {
        let other: &(dyn Any + 'static) = other;
        other.downcast_ref::<T>() == Some(self)
    }
}

#[derive(Clone)]
pub struct WindowHandle(Rc<dyn NativeWindow>);

impl WindowHandle {
    pub fn new(native: impl PartialEq + 'static) -> Self {
        Self(Rc::new(native))
    }

    pub fn native<T: 'static>(&self) -> Option<&T> {
        let native: &(dyn Any + 'static) = &*self.0;
        native.downcast_ref()
    }
}

impl PartialEq for WindowHandle {
    fn eq(&self, other: &Self) -> bool {
        (*self.0).same(&*other.0)
    }
}

impl fmt::Debug for WindowHandle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("WindowHandle")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_match_only_the_same_kind_of_native_window() {
        let window = WindowHandle::new(7_u32);
        assert_eq!(window, WindowHandle::new(7_u32));
        assert_ne!(window, WindowHandle::new(8_u32));
        assert_ne!(window, WindowHandle::new(7_u64));
        assert_eq!(window.native::<u32>(), Some(&7));
        assert_eq!(window.native::<u64>(), None);
    }

    #[test]
    fn automation_needs_macos_whatever_the_backend_supports() {
        assert_eq!(Support::ALL.on(true), Support::ALL);
        let elsewhere = Support::ALL.on(false);
        assert!(!elsewhere.automation);
        assert!(elsewhere.management && elsewhere.layout && elsewhere.drag && elsewhere.animation);
        assert_eq!(Support::NONE.on(true), Support::NONE);
    }
}
