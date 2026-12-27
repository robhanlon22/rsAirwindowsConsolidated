//! AUv2 Cocoa view factory. The registry connects the opaque AudioUnit passed
//! by AppKit to a shared session. It is never used by a render selector.
use crate::{BUSY, Status};
use airwindows_panel::Edit;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send, rc::Retained,
};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSView};
use objc2_audio_toolbox::{self as au, AudioUnitEventType, AudioUnitParameter};
use objc2_audio_toolbox::{AudioUnit, AudioUnitCocoaViewInfo};
use objc2_core_foundation::{CFRetained, CFString, CFURL};
use objc2_foundation::{NSBundle, NSObjectProtocol, NSPoint, NSRect, NSSize};
use raw_window_handle::{AppKitWindowHandle, WindowHandle};
use rs_consolidated::{BYPASS, EditorSize, Session};
use rs_consolidated_editor::{Change, Editor};
use std::{
    cell::RefCell,
    collections::HashMap,
    panic::catch_unwind,
    ptr::{NonNull, null_mut},
    sync::{LazyLock, Mutex},
};
use std::{
    ffi::c_void,
    rc::Rc,
    sync::{Arc, Weak},
};

static SESSIONS: LazyLock<Mutex<HashMap<usize, Arc<Session>>>> = LazyLock::new(Mutex::default);

pub(super) fn register(unit: AudioUnit, session: Session) -> Status {
    SESSIONS
        .lock()
        .map_err(|_| BUSY)?
        .insert(unit.addr(), Arc::new(session));
    Ok(())
}

pub(super) fn unregister(unit: AudioUnit) -> Status {
    SESSIONS.lock().map_err(|_| BUSY)?.remove(&unit.addr());
    Ok(())
}

#[expect(
    unsafe_code,
    reason = "Ask Foundation for the AU factory's owning bundle"
)]
pub(super) fn info() -> AudioUnitCocoaViewInfo {
    let factory = class!(RSConsolidatedCocoaFactory);
    // SAFETY: factory.m defines the class in this loaded Audio Unit image.
    let bundle = unsafe { NSBundle::bundleForClass(factory) };
    let url = CFRetained::<CFURL>::from(&*bundle.bundleURL());
    let name = CFString::from_str(&factory.name().to_string_lossy());
    AudioUnitCocoaViewInfo {
        mCocoaAUViewBundleLocation: CFRetained::into_raw(url),
        mCocoaAUViewClass: [CFRetained::into_raw(name)],
    }
}

// The AudioUnit is only a registry key. Transfer one retained view to ARC,
// or return nil on failure without unwinding through the host.
#[expect(
    unsafe_code,
    reason = "Entry point for the bundled AUCocoaUIBase factory"
)]
#[unsafe(export_name = "rsAirwindowsConsolidatedCreateCocoaView")]
extern "C" fn cocoa_view(unit: AudioUnit, preferred: NSSize) -> *mut NSView {
    catch_unwind(std::panic::AssertUnwindSafe(|| {
        create_view(unit, preferred)
    }))
    .ok()
    .flatten()
    .map_or(null_mut(), Retained::into_raw)
}

struct ViewState {
    unit: AudioUnit,
    live: Weak<Session>,
    session: Session,
    editor: RefCell<Option<Editor>>,
}

define_class!(
    // SAFETY: NSView is confined to AppKit's main thread. objc2 owns the ivars.
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[name = "RSConsolidatedHostView"]
    #[ivars = ViewState]
    struct RSConsolidatedHostView;

    // SAFETY: Inherit NSObject's implementation.
    unsafe impl NSObjectProtocol for RSConsolidatedHostView {}

    impl RSConsolidatedHostView {
        // SAFETY: AppKit invokes this NSView override on the main thread.
        #[expect(unsafe_code, reason = "Attach to the native view after AppKit moves it")]
        #[unsafe(method(viewDidMoveToWindow))]
        fn did_move(&self) {
            // SAFETY: The selector and argument list match NSView.
            let () = unsafe { msg_send![super(self), viewDidMoveToWindow] };
            let state = self.ivars();
            if self.window().is_none() {
                drop(state.editor.take());
            } else if state.editor.borrow().is_none() {
                // A host may create and measure views it never attaches.
                // Remember only the frame of a view that entered a window.
                state.session.set_size(editor_size(self.frame().size));
                let raw = AppKitWindowHandle::new(NonNull::from(self).cast());
                // SAFETY: self owns the editor. Detach it before releasing the window.
                let handle = unsafe { WindowHandle::borrow_raw(raw.into()) };
                let live = Weak::clone(&state.live);
                let unit = state.unit;
                let notify = Rc::new(move |change| {
                    if let Some(session) = live.upgrade() { send(unit, &session, change); }
                });
                if let Ok(editor) = Editor::attach(&state.session, handle, notify)
                    && editor.show()
                {
                    state.editor.replace(Some(editor));
                }
            }
        }

        // SAFETY: This matches the AppKit setFrameSize: signature.
        #[expect(unsafe_code, reason = "Forward frame changes to NSView")]
        #[unsafe(method(setFrameSize:))]
        fn resize(&self, size: NSSize) {
            // SAFETY: Invoke the NSView superclass before resizing its child.
            let () = unsafe { msg_send![super(self), setFrameSize: size] };
            if let Some(editor) = self.ivars().editor.borrow().as_ref() {
                editor.resize(editor_size(size));
            }
        }
    }
);

fn editor_size(size: NSSize) -> EditorSize {
    EditorSize {
        width: size.width.round() as u32,
        height: size.height.round() as u32,
    }
    .constrained()
}

#[expect(
    unsafe_code,
    reason = "Initialize the AppKit view through its superclass"
)]
fn create_view(unit: AudioUnit, preferred: NSSize) -> Option<Retained<NSView>> {
    let main = MainThreadMarker::new()?;
    let live = Arc::downgrade(SESSIONS.lock().ok()?.get(&unit.addr())?);
    let session = live.upgrade()?.as_ref().clone();
    let points = |size: EditorSize| NSSize::new(size.width.into(), size.height.into());
    let natural = EditorSize::default();
    let saved = session.size();
    let fitted = airwindows_au_core::opening_size(
        main,
        points(natural),
        preferred,
        (saved != natural).then(|| points(saved)),
    );
    let frame = NSRect::new(NSPoint::ZERO, points(editor_size(fitted)));
    let object = RSConsolidatedHostView::alloc(main).set_ivars(ViewState {
        unit,
        live,
        session,
        editor: RefCell::default(),
    });
    // SAFETY: The NSView subclass is newly allocated with initialized ivars.
    let view: Retained<RSConsolidatedHostView> =
        unsafe { msg_send![super(object), initWithFrame: frame] };
    view.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    Some(view.into_super())
}
// The generated bindings omit the anonymous union in AudioUnitEvent.
// Its two alternatives are AudioUnitParameter and AudioUnitProperty,
// identical in size and alignment. We send only parameter events.
#[repr(C)]
struct ParameterEvent {
    kind: AudioUnitEventType,
    parameter: AudioUnitParameter,
}

#[expect(
    unsafe_code,
    reason = "SDK gesture function omitted by the generated bindings"
)]
unsafe extern "C-unwind" {
    fn AUEventListenerNotify(
        listener: *mut c_void,
        sender: *mut c_void,
        event: *const ParameterEvent,
    ) -> i32;
}

#[expect(
    unsafe_code,
    reason = "notify Audio Unit listeners while the Cocoa view is live"
)]
fn send(unit: AudioUnit, session: &Session, change: Change) {
    let desc = session.entry().metadata;
    let edit = match change {
        Change::Player(_) => return,
        Change::Selection => {
            let name = CFString::from_str(desc.name);
            let preset = au::AUPreset {
                presetNumber: -1,
                presetName: &*name,
            };
            // SAFETY: PresentPreset copies the name and notifies listeners synchronously.
            unsafe {
                au::AudioUnitSetProperty(
                    unit,
                    au::kAudioUnitProperty_PresentPreset,
                    0,
                    0,
                    (&raw const preset).cast(),
                    size_of_val(&preset) as u32,
                );
            }
            return;
        }
        Change::Gesture(Edit::Set(BYPASS, x)) => {
            let value = u32::from(x >= 0.5);
            // SAFETY: kAudioUnitProperty_BypassEffect reads one UInt32 synchronously.
            unsafe {
                au::AudioUnitSetProperty(
                    unit,
                    au::kAudioUnitProperty_BypassEffect,
                    0,
                    0,
                    (&raw const value).cast(),
                    4,
                );
            }
            return;
        }
        Change::Gesture(edit) => edit,
    };
    let (index, kind) = match edit {
        Edit::Begin(i) => (i, AudioUnitEventType::BeginParameterChangeGesture),
        Edit::End(i) => (i, AudioUnitEventType::EndParameterChangeGesture),
        Edit::Set(i, _) => (i, AudioUnitEventType::ParameterValueChange),
        _ => return,
    };
    if index == BYPASS {
        return;
    }
    let mut parameter = AudioUnitParameter {
        mAudioUnit: unit,
        mParameterID: index as u32,
        mScope: au::kAudioUnitScope_Global,
        mElement: 0,
    };
    // SAFETY: The editor belongs to this live AudioUnit on the main thread.
    // The stack parameter or gesture remains valid through the synchronous
    // SDK call. AUParameterSet notifies all listeners of the new value.
    unsafe {
        if let Edit::Set(_, x) = edit {
            let value = desc.menu(index).map_or(x, |m| m.index(x) as f32);
            au::AUParameterSet(
                null_mut(),
                null_mut(),
                NonNull::from(&mut parameter),
                value,
                0,
            );
        } else {
            let event = ParameterEvent { kind, parameter };
            AUEventListenerNotify(null_mut(), null_mut(), &raw const event);
        }
    }
}
