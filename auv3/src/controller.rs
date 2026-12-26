//! The host may request the view before or after it creates the audio unit.
use crate::unit;
use airwindows_auv3_core::fail;
use objc2::{
    DefinedClass, MainThreadOnly, define_class, msg_send,
    rc::{Allocated, Retained, Weak},
};
use objc2_app_kit::NSView;
use objc2_audio_toolbox::{self as au, AUAudioUnit, AUAudioUnitFactory, AudioComponentDescription};
use objc2_core_audio_kit::AUViewController;
use objc2_foundation::{
    NSBundle, NSError, NSExtensionRequestHandling, NSObjectProtocol, NSPoint, NSRect, NSSize,
    NSString,
};
use raw_window_handle::{AppKitWindowHandle, WindowHandle};
use rs_consolidated::{EditorSize, Session};
use rs_consolidated_editor::Editor;
use rs_consolidated_product::{AU_MANUFACTURER, AUV3_SUBTYPE};
use std::{cell::RefCell, ptr::NonNull};
use std::{rc::Rc, sync::OnceLock};

pub(super) struct ControllerState {
    unit: OnceLock<Retained<unit::Unit>>,
    session: Session,
    editor: RefCell<Option<Editor>>,
}

define_class!(
    // SAFETY: AUViewController is a main-thread-only NSViewController. Views
    // are created and detached on AppKit's thread. A single assignment joins the
    // factory result to the editor regardless of their order of creation.
    #[unsafe(super = AUViewController)]
    #[name = "RSAirwindowsConsolidatedViewController"]
    #[ivars = ControllerState]
    pub(super) struct Controller;

    // SAFETY: Both protocols are inherited from AUViewController.
    unsafe impl NSObjectProtocol for Controller {}
    // SAFETY: The AUViewController superclass handles extension requests.
    unsafe impl NSExtensionRequestHandling for Controller {}

    // SAFETY: At most one audio unit per controller as required by Core Audio.
    unsafe impl AUAudioUnitFactory for Controller {
        #[expect(unsafe_code, reason = "Implement the AudioToolbox unit factory")]
        #[unsafe(method_id(createAudioUnitWithComponentDescription:error:))]
        fn create(
            &self,
            desc: AudioComponentDescription,
            error: *mut *mut NSError,
        ) -> Option<Retained<AUAudioUnit>> {
            // SAFETY: This is the factory's borrowed description and error slot.
            unsafe { self.make_unit(desc,error) }
        }
    }

    impl Controller {
        #[expect(unsafe_code, reason = "Call the AppKit superclass initializer")]
        #[unsafe(method_id(initWithNibName:bundle:))]
        fn initialize(
            this: Allocated<Self>,
            name: Option<&NSString>,
            bundle: Option<&NSBundle>,
        ) -> Retained<Self> {
            let session = rs_consolidated_editor::session();
            let this = this.set_ivars(ControllerState {
                unit: OnceLock::new(),
                session,
                editor: RefCell::default(),
            });
            // SAFETY: Newly allocated NSViewController subclass, forwarded designated initializer.
            unsafe { msg_send![super(this), initWithNibName: name, bundle: bundle] }
        }

        #[unsafe(method(loadView))]
        fn load(&self) {
            let size = self.ivars().session.size();
            let size = NSSize::new(size.width.into(), size.height.into());
            let view =
                NSView::initWithFrame(NSView::alloc(self.mtm()), NSRect::new(NSPoint::ZERO, size));
            // AppKit infers a fixed window size from a controller's initial
            // frame unless the root view provides its own layout constraints.
            view.setTranslatesAutoresizingMaskIntoConstraints(false);
            let (min, max) = (EditorSize::MIN, EditorSize::MAX);
            for (anchor, lower, upper) in [
                (view.widthAnchor(), min.width, max.width),
                (view.heightAnchor(), min.height, max.height),
            ] {
                anchor.constraintGreaterThanOrEqualToConstant(lower.into()).setActive(true);
                anchor.constraintLessThanOrEqualToConstant(upper.into()).setActive(true);
            }
            self.setView(&view);
            self.setPreferredContentSize(size);
        }

        #[expect(unsafe_code, reason = "Borrow the visible AppKit parent")]
        #[unsafe(method(viewDidAppear))]
        fn appear(&self) {
            // SAFETY: Forward the AppKit appearance notification to AUViewController.
            let () = unsafe { msg_send![super(self), viewDidAppear] };
            let state = self.ivars();
            if state.editor.borrow().is_none() {
                let parent = self.view();
                let raw = AppKitWindowHandle::new(NonNull::from(&*parent).cast());
                // SAFETY: Controller retains the parent until viewWillDisappear.
                let handle = unsafe { WindowHandle::borrow_raw(raw.into()) };
                let owner = Weak::new(self);
                let notify = Rc::new(move |change| {
                    if let Some(controller) = owner.load()
                        && let Some(unit) = controller.ivars().unit.get()
                    {
                        unit.notify(change);
                    }
                });
                if let Ok(editor) = Editor::attach(&state.session, handle, notify)
                    && editor.show()
                {
                    state.editor.replace(Some(editor));
                }
            }
        }

        #[expect(unsafe_code, reason = "Forward native layout changes")]
        #[unsafe(method(viewDidLayout))]
        fn layout(&self) {
            // SAFETY: Forward the AppKit layout notification to AUViewController.
            let () = unsafe { msg_send![super(self), viewDidLayout] };
            let s = self.view().bounds().size;
            let size = EditorSize {
                width: s.width.round() as u32,
                height: s.height.round() as u32,
            }
            .constrained();
            let state = self.ivars();
            if let Some(editor) = state.editor.borrow().as_ref() {
                editor.resize(size);
            } else {
                state.session.set_size(size);
            }
        }

        #[expect(unsafe_code, reason = "Forward native visibility changes")]
        #[unsafe(method(viewWillDisappear))]
        fn disappear(&self) {
            drop(self.ivars().editor.take());
            // SAFETY: The child surface has already been released on this thread.
            let () = unsafe { msg_send![super(self), viewWillDisappear] };
        }
    }
);

impl Controller {
    #[expect(
        unsafe_code,
        reason = "Initialize a single AU for this view controller"
    )]
    unsafe fn make_unit(
        &self,
        desc: AudioComponentDescription,
        error: *mut *mut NSError,
    ) -> Option<Retained<AUAudioUnit>> {
        // The component description also identifies every saved document.
        if desc.componentType != u32::from_be_bytes(*b"aufx")
            || desc.componentSubType.to_be_bytes() != AUV3_SUBTYPE.as_bytes()
            || desc.componentManufacturer.to_be_bytes() != AU_MANUFACTURER.as_bytes()
        {
            // SAFETY: Factory caller supplies a nullable autoreleased NSError slot.
            unsafe { fail(error, au::kAudioComponentErr_UnsupportedType) };
            return None;
        }
        let state = self.ivars();
        if state.unit.get().is_some() {
            // SAFETY: Factory caller supplies a nullable autoreleased NSError slot.
            unsafe { fail(error, au::kAudioUnitErr_Initialized) };
            return None;
        }
        // SAFETY: The host lends the optional error slot until this call returns.
        let unit = unsafe { unit::make(desc, state.session.clone(), error) }?;
        if state.unit.set(unit.clone()).is_err() {
            // SAFETY: A concurrent factory call already published the sole unit.
            unsafe { fail(error, au::kAudioUnitErr_Initialized) };
            return None;
        }
        Some(unit.into_super())
    }
}
