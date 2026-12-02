//! iOS: the system's document picker, for the launcher's choices (`launcher/src/ios.rs`'s `Request::Pick`): a file to
//! read (a save to import, a mod's .zip, the setup's NSPs and keys) or a folder (to export a save into). The file is
//! used where it is, not copied: an NSP is several GB.

use std::{cell::RefCell, sync::mpsc::Sender};

use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
    runtime::ProtocolObject,
};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSURL};
use objc2_ui_kit::{UIDocumentPickerDelegate, UIDocumentPickerViewController, UIViewController};
use objc2_uniform_type_identifiers::{UTTypeFolder, UTTypeItem};

/// Where the picked path goes; `None` when the player cancelled
pub type Answer = Sender<Option<String>>;

pub struct Ivars {
    answer: RefCell<Option<Answer>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and `Delegate` does not implement `Drop`
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "OpenCatboxPickerDelegate"]
    #[ivars = Ivars]
    pub struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UIDocumentPickerDelegate for Delegate {
        #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
        fn picked(&self, _picker: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
            let path = urls.firstObject().and_then(|url| {
                // a file outside the app's own folder is readable (and a folder writable) only with this
                // shortcut: the access is never given back, so it lasts until the app ends; fine for a few picks
                // SAFETY: a URL the picker just gave
                unsafe { url.startAccessingSecurityScopedResource() };
                url.path()
            });
            self.answer(path.map(|path| path.to_string()));
        }

        #[unsafe(method(documentPickerWasCancelled:))]
        fn cancelled(&self, _picker: &UIDocumentPickerViewController) {
            self.answer(None);
        }
    }
);

impl Delegate {
    fn answer(&self, path: Option<String>) {
        if let Some(answer) = self.ivars().answer.take() {
            let _ = answer.send(path);
        }
    }
}

/// Shows the picker over `controller`, for a file or a folder. The picker holds its delegate weakly: keep the one
/// returned until it has answered.
pub fn show(
    mtm: MainThreadMarker,
    controller: &UIViewController,
    folder: bool,
    answer: Answer,
) -> Retained<Delegate> {
    let delegate = mtm.alloc::<Delegate>().set_ivars(Ivars {
        answer: RefCell::new(Some(answer)),
    });
    // SAFETY: NSObject's init, as objc2's documentation does it
    let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
    // SAFETY: the system's constant types
    let kind = unsafe { if folder { UTTypeFolder } else { UTTypeItem } };
    let picker = UIDocumentPickerViewController::initForOpeningContentTypes(
        mtm.alloc(),
        &NSArray::from_slice(&[kind]),
    );
    picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    controller.presentViewController_animated_completion(&picker, true, None);
    delegate
}
