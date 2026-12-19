//! The one reader for full macOS window lists. Each caller passes the
//! options it wants and reads only the fields it needs from each entry.
//! Reads that return only window numbers stay with their callers.

use std::ops::Deref;

use core_foundation::{
    array::CFArray,
    base::{CFType, TCFType},
    dictionary::CFDictionary,
    string::CFString,
};
use core_graphics::window::{CGWindowID, CGWindowListOption, copy_window_info};

/// A window list from the window server.
pub(crate) struct WindowList(CFArray);

/// One window in a [`WindowList`]. Its fields are read lazily by key.
pub(crate) struct WindowInfo(CFDictionary<CFString, CFType>);

impl WindowList {
    /// Asks the window server for the windows `options` selects, relative
    /// to `window` when the options need one.
    pub(crate) fn copy(options: CGWindowListOption, window: CGWindowID) -> Option<Self> {
        copy_window_info(options, window).map(Self)
    }

    /// Each window in the list, front to back, skipping empty entries.
    pub(crate) fn entries(&self) -> impl Iterator<Item = WindowInfo> + '_ {
        self.0
            .get_all_values()
            .into_iter()
            .filter(|item| !item.is_null())
            .map(|item| WindowInfo(unsafe { CFDictionary::wrap_under_get_rule(item.cast()) }))
    }
}

impl Deref for WindowInfo {
    type Target = CFDictionary<CFString, CFType>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
