//! iOS: the system's share sheet, for a screenshot from the launcher's Screenshots tab (`launcher/src/ios.rs`'s
//! `Request::Share`): Messages, AirDrop, other apps, and Save Image to Photos (`NSPhotoLibraryAddUsageDescription` in
//! `ios/Info.plist`).

use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained, runtime::AnyObject};
use objc2_foundation::{NSArray, NSString};
use objc2_ui_kit::{UIActivityViewController, UIImage, UIViewController};
use tracing::warn;

/// Shows the share sheet for the picture at `path` over `controller`
pub fn image(mtm: MainThreadMarker, controller: &UIViewController, path: &str) {
    let Some(picture) = UIImage::imageWithContentsOfFile(&NSString::from_str(path)) else {
        warn!("Sharing: could not read {path}");
        return;
    };
    let picture: Retained<AnyObject> = picture.into();
    // SAFETY: an array of one image, and no activities of the app's own
    let sheet = unsafe {
        UIActivityViewController::initWithActivityItems_applicationActivities(
            UIActivityViewController::alloc(mtm),
            &NSArray::from_retained_slice(&[picture]),
            None,
        )
    };
    // an iPad shows the sheet as a popover, which needs a place to point at
    if let Some(popover) = sheet.popoverPresentationController() {
        popover.setSourceView(controller.view().as_deref());
    }
    controller.presentViewController_animated_completion(&sheet, true, None);
}
