use objc2::AnyThread;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSCompositingOperation, NSImage, NSWorkspace,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

use super::{PNG, found_icon};
use crate::workspace::bundle_path;

const ICON_POINTS: f64 = 32.0;

#[allow(deprecated)]
pub(crate) fn png(icon: &NSImage) -> Option<(&'static str, Vec<u8>)> {
    autoreleasepool(|_| {
        let size = NSSize::new(ICON_POINTS, ICON_POINTS);
        let small = NSImage::initWithSize(NSImage::alloc(), size);
        small.lockFocus();
        icon.drawInRect_fromRect_operation_fraction(
            NSRect::new(NSPoint::new(0.0, 0.0), size),
            NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0)),
            NSCompositingOperation::Copy,
            1.0,
        );
        small.unlockFocus();
        let tiff = small.TIFFRepresentation()?;
        let bitmap = NSBitmapImageRep::imageRepWithData(&tiff)?;
        let png = unsafe {
            bitmap.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &NSDictionary::new(),
            )
        }?;
        Some((PNG, png.to_vec()))
    })
}

pub(super) fn icon(bundle_id: &str) -> Option<String> {
    let id = bundle_id.trim();
    if id.is_empty() || id.contains('\0') {
        return None;
    }
    found_icon(id, || {
        autoreleasepool(|_| {
            let workspace = NSWorkspace::sharedWorkspace();
            let path = workspace
                .URLForApplicationWithBundleIdentifier(&NSString::from_str(id))
                .and_then(|url| url.path())
                .or_else(|| bundle_path(id).map(|path| NSString::from_str(&path)))?;
            png(&workspace.iconForFile(&path))
        })
    })
}
