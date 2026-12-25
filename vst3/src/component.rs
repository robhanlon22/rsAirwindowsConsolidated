//! Single component, shared control state and a UI-thread gesture connection.
use crate::{audio::Engine, view};
use airwindows_dsp::Metadata;
use airwindows_panel::Edit;
use atomic_refcell::AtomicRefCell;
use rs_consolidated::{BYPASS, COUNT, MONO, Parameters, STATE_SIZE, Session};
use rs_consolidated_editor::{Change, session};
use std::{cell::RefCell, rc::Rc};
use std::{
    ffi::{CStr, c_char},
    ptr,
};
use vst3::Steinberg::{int32, uint32};
use vst3::{
    Class, ComRef,
    Steinberg::{
        FUnknown, IBStream, IBStreamTrait, IPlugView, IPluginBaseTrait, TBool, TUID,
        Vst::{
            BusDirection, BusDirections, BusDirections_, BusInfo, BusInfo_, BusType, BusTypes_,
            IAudioProcessor, IComponent, IComponentHandler, IComponentTrait, IEditController,
            IEditControllerTrait, IProcessContextRequirements, IoMode, MediaType, MediaTypes_,
            ParameterInfo, RoutingInfo, String128, TChar, ViewType,
        },
        kInvalidArgument, kNotImplemented, kResultFalse, kResultOk, tresult,
    },
};
use vst3::{
    ComPtr,
    Steinberg::Vst::{
        IComponentHandlerTrait,
        ParameterInfo_::ParameterFlags_::{kCanAutomate, kIsBypass, kIsHidden, kIsList},
        RestartFlags_::{kLatencyChanged, kParamTitlesChanged, kParamValuesChanged},
    },
};

pub(super) struct Component {
    pub(super) audio: AtomicRefCell<Engine>,
    pub(super) session: Session,
    connection: Rc<Connection>,
}

impl Component {
    pub(super) fn new() -> Self {
        let session = session();
        Self {
            session,
            audio: AtomicRefCell::new(Engine::new()),
            connection: Rc::default(),
        }
    }
}

impl Class for Component {
    type Interfaces = (
        IComponent,
        IAudioProcessor,
        IEditController,
        IProcessContextRequirements,
    );
}

#[expect(unsafe_code, reason = "VST3 requires unsafe initialization callbacks")]
impl IPluginBaseTrait for Component {
    unsafe fn initialize(&self, _: *mut FUnknown) -> tresult {
        kResultOk
    }
    unsafe fn terminate(&self) -> tresult {
        drop(self.connection.handler.take());
        kResultOk
    }
}

pub(super) fn bus(media: MediaType, direction: BusDirection, index: i32) -> bool {
    media == MediaTypes_::kAudio as int32
        && index == 0
        && matches!(
            direction as BusDirections,
            BusDirections_::kInput | BusDirections_::kOutput
        )
}

#[expect(
    unsafe_code,
    reason = "VST3 bus and state callbacks use host-owned pointers"
)]
impl IComponentTrait for Component {
    unsafe fn getControllerClassId(&self, _: *mut TUID) -> tresult {
        // Single-component model. Query IEditController on this component.
        kNotImplemented
    }

    unsafe fn setIoMode(&self, _: IoMode) -> tresult {
        kResultOk
    }

    unsafe fn getBusCount(&self, media: MediaType, direction: BusDirection) -> i32 {
        i32::from(bus(media, direction, 0))
    }

    unsafe fn getBusInfo(
        &self,
        media: MediaType,
        direction: BusDirection,
        index: i32,
        out: *mut BusInfo,
    ) -> tresult {
        if !bus(media, direction, index) || out.is_null() {
            return kInvalidArgument;
        }
        let mut name = [0; 128];
        let text = if direction == BusDirections_::kInput as int32 {
            "Input"
        } else {
            "Output"
        };
        for (slot, ch) in name.iter_mut().zip(text.encode_utf16()) {
            *slot = ch;
        }
        let Ok(engine) = self.audio.try_borrow() else {
            return kResultFalse;
        };
        let channels = if direction == BusDirections_::kInput as int32 {
            engine.layout.inputs()
        } else {
            engine.layout.outputs()
        };
        let info = BusInfo {
            mediaType: media,
            direction,
            channelCount: channels as i32,
            name,
            busType: BusTypes_::kMain as BusType,
            flags: BusInfo_::BusFlags_::kDefaultActive as uint32,
        };
        // SAFETY: Called with writable storage for one BusInfo.
        unsafe { out.write(info) };
        kResultOk
    }

    unsafe fn getRoutingInfo(&self, _: *mut RoutingInfo, _: *mut RoutingInfo) -> tresult {
        kNotImplemented
    }

    unsafe fn activateBus(
        &self,
        media: MediaType,
        direction: BusDirection,
        index: i32,
        active: TBool,
    ) -> tresult {
        if !bus(media, direction, index) {
            return kInvalidArgument;
        }
        let Ok(mut engine) = self.audio.try_borrow_mut() else {
            return kResultFalse;
        };
        if direction == BusDirections_::kInput as int32 {
            engine.input = active != 0;
        } else {
            engine.output = active != 0;
        }
        kResultOk
    }

    unsafe fn setActive(&self, active: TBool) -> tresult {
        let Ok(mut engine) = self.audio.try_borrow_mut() else {
            return kResultFalse;
        };
        if active != 0
            && !engine.active
            && (engine.rate == 0. || self.session.activate(engine.rate, engine.layout).is_none())
        {
            return kResultFalse;
        }
        engine.active = active != 0;
        kResultOk
    }

    unsafe fn setState(&self, stream: *mut IBStream) -> tresult {
        let mut data = [0; STATE_SIZE];
        // SAFETY: The host lends the stream for the duration of this call.
        let Some(stream) = (unsafe { ComRef::from_raw(stream) }) else {
            return kResultFalse;
        };
        if transfer(stream, &mut data, false) && self.session.restore(&data).is_some() {
            self.connection.selection();
            kResultOk
        } else {
            kResultFalse
        }
    }

    unsafe fn getState(&self, stream: *mut IBStream) -> tresult {
        // SAFETY: The host lends the stream for the duration of this call.
        let Some(stream) = (unsafe { ComRef::from_raw(stream) }) else {
            return kResultFalse;
        };
        if transfer(stream, &mut self.session.state(), true) {
            kResultOk
        } else {
            kResultFalse
        }
    }
}

#[expect(
    unsafe_code,
    reason = "Use a borrowed VST3 IBStream for state transfer"
)]
fn transfer(stream: ComRef<'_, IBStream>, data: &mut [u8; STATE_SIZE], write: bool) -> bool {
    let mut bytes = &mut data[..];
    while !bytes.is_empty() {
        let mut count = 0;
        let ptr = bytes.as_mut_ptr().cast();
        let len = bytes.len() as i32;
        // SAFETY: The byte slice has len readable/writable bytes, and count is valid storage.
        let status = unsafe {
            if write {
                stream.write(ptr, len, &mut count)
            } else {
                stream.read(ptr, len, &mut count)
            }
        };
        if status != kResultOk || !(1..=len).contains(&count) {
            return false;
        }
        bytes = &mut bytes[count as usize..];
    }
    true
}

#[expect(
    unsafe_code,
    reason = "VST3 controller ABI and host-provided view name"
)]
impl IEditControllerTrait for Component {
    unsafe fn setComponentState(&self, _: *mut IBStream) -> tresult {
        kResultOk
    }
    unsafe fn setState(&self, _: *mut IBStream) -> tresult {
        kNotImplemented
    }
    unsafe fn getState(&self, _: *mut IBStream) -> tresult {
        kNotImplemented
    }
    unsafe fn getParameterCount(&self) -> i32 {
        COUNT as i32
    }
    unsafe fn getParameterInfo(&self, index: i32, info: *mut ParameterInfo) -> tresult {
        let Some(param) = self.parameter_info(index) else {
            return kInvalidArgument;
        };
        if info.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: The host provides writable ParameterInfo storage.
        unsafe { info.write(param) };
        kResultOk
    }

    unsafe fn getParamStringByValue(&self, id: u32, value: f64, out: *mut String128) -> tresult {
        if id as usize >= COUNT || !value.is_finite() || out.is_null() {
            return kInvalidArgument;
        }
        let entry = self.session.entry();
        let index = id as usize;
        let value = to_kernel(entry.metadata, index, value.clamp(0., 1.));
        let text = if index < entry.metadata.params.len() {
            wide(&entry.metadata.display(index, value))
        } else if entry.label(index).is_some() {
            wide(&entry.display(index, value as f32))
        } else {
            wide(&format!("{value:.3}"))
        };
        // SAFETY: VST3 provides storage for 128 UTF-16 code units.
        unsafe { out.write(text) };
        kResultOk
    }

    unsafe fn getParamValueByString(&self, id: u32, text: *mut TChar, out: *mut f64) -> tresult {
        if id as usize >= COUNT || text.is_null() || out.is_null() {
            return kInvalidArgument;
        }
        let mut buf = [0; 128];
        for (i, unit) in buf.iter_mut().enumerate() {
            // SAFETY: VST3 supplies a NUL-terminated string. Stop at its NUL
            // even when a host passes less than a full String128.
            let ch = unsafe { text.add(i).read() };
            if ch == 0 {
                let Ok(s) = String::from_utf16(&buf[..i]) else {
                    return kResultFalse;
                };
                let Some(result) = self.parse(id, &s) else {
                    return kResultFalse;
                };
                // SAFETY: The host supplies space for one f64.
                unsafe { out.write(result) };
                return kResultOk;
            }
            *unit = ch;
        }
        kResultFalse
    }

    unsafe fn normalizedParamToPlain(&self, id: u32, x: f64) -> f64 {
        if id as usize >= COUNT || !x.is_finite() {
            return 0.;
        }
        let n = self.steps(id as usize);
        if n != 0 {
            choice(n, x) as f64
        } else {
            x.clamp(0., 1.)
        }
    }
    unsafe fn plainParamToNormalized(&self, id: u32, x: f64) -> f64 {
        if id as usize >= COUNT || !x.is_finite() {
            return 0.;
        }
        let n = self.steps(id as usize);
        if n != 0 {
            (x.round() / n as f64).clamp(0., 1.)
        } else {
            x.clamp(0., 1.)
        }
    }
    unsafe fn getParamNormalized(&self, id: u32) -> f64 {
        let i = id as usize;
        if i >= COUNT {
            return 0.;
        }
        from_kernel(
            self.session.entry().metadata,
            i,
            f64::from(self.session.value(i)),
        )
    }
    unsafe fn setParamNormalized(&self, id: u32, value: f64) -> tresult {
        let i = id as usize;
        if i >= COUNT || !value.is_finite() {
            return kInvalidArgument;
        }
        let meta = self.session.entry().metadata;
        let before = self.session.latency();
        self.session
            .set(i, to_kernel(meta, i, value.clamp(0., 1.)) as f32);
        if self.session.latency() != before {
            self.connection.restart(kLatencyChanged);
        }
        kResultOk
    }
    unsafe fn setComponentHandler(&self, handler: *mut IComponentHandler) -> tresult {
        // SAFETY: The host lends a valid interface or null to disconnect.
        let handler = unsafe { ComRef::from_raw(handler) }.map(|h| h.to_com_ptr());
        drop(self.connection.handler.replace(handler));
        kResultOk
    }

    unsafe fn createView(&self, name: *const c_char) -> *mut IPlugView {
        // SAFETY: Non-null view names and the SDK constant are terminated C strings.
        if name.is_null() || unsafe { CStr::from_ptr(name) != CStr::from_ptr(ViewType::kEditor) } {
            return ptr::null_mut();
        }
        let connection = Rc::clone(&self.connection);
        let session = self.session.clone();
        view::create(
            self.session.clone(),
            Rc::new(move |change| connection.notify(&session, change)),
        )
    }
}

// VST3 divides [0,1] into equal-width bins. The kernel's selector (including
// old presets) can use different thresholds and even narrow, uneven bins.
pub(super) fn choice(steps: usize, value: f64) -> usize {
    ((value * (steps + 1) as f64) as usize).min(steps)
}

pub(super) fn from_kernel(desc: &Metadata, index: usize, value: f64) -> f64 {
    desc.menu_index(index, value)
        .map_or(value, |i| i as f64 / desc.menu_steps(index) as f64)
}

pub(super) fn to_kernel(desc: &Metadata, index: usize, value: f64) -> f64 {
    let steps = desc.menu_steps(index);
    if steps == 0 {
        value
    } else {
        desc.menu_value(index, choice(steps, value))
            .unwrap_or_default()
    }
}

fn wide<const N: usize>(s: &str) -> [TChar; N] {
    let mut out = [0; N];
    let mut used = 0;
    for ch in s.chars() {
        if used + ch.len_utf16() >= N {
            break;
        }
        used += ch.encode_utf16(&mut out[used..]).len();
    }
    out
}

impl Component {
    fn steps(&self, i: usize) -> usize {
        if matches!(i, BYPASS | MONO) {
            1
        } else {
            self.session.entry().metadata.menu_steps(i)
        }
    }
    fn parameter_info(&self, index: i32) -> Option<ParameterInfo> {
        let i = index as usize;
        if i >= COUNT {
            return None;
        }
        let e = self.session.entry();
        let meta = e.metadata;
        let fallback;
        let title = if let Some(name) = e.label(i) {
            name
        } else {
            fallback = format!("Control {}", i + 1);
            &fallback
        };
        let short = meta.params.get(i).map_or(title, |p| p.short_name);
        let steps = self.steps(i);
        let flags = if i == BYPASS {
            kCanAutomate | kIsBypass
        } else if e.label(i).is_none() {
            kIsHidden
        } else if meta.setup_parameter() == Some(i) {
            kIsList
        } else if steps > 0 {
            kCanAutomate | kIsList
        } else {
            kCanAutomate
        };
        Some(ParameterInfo {
            id: i as u32,
            title: wide(title),
            shortTitle: wide(short),
            units: wide(meta.unit(i)),
            stepCount: steps as i32,
            defaultNormalizedValue: from_kernel(meta, i, f64::from(e.default_value(i))),
            unitId: 0,
            flags,
        })
    }
    fn parse(&self, id: u32, text: &str) -> Option<f64> {
        let i = id as usize;
        let e = self.session.entry();
        if e.label(i).is_none() {
            return text.trim().parse().ok().filter(|x| (0.0..=1.0).contains(x));
        }
        Some(from_kernel(e.metadata, i, f64::from(e.parse(i, text)?)))
    }
}

/// Main-thread-only. Release the borrow before invoking any of the host's
/// methods, including when a restart re-enters the controller.
#[derive(Default)]
struct Connection {
    handler: RefCell<Option<ComPtr<IComponentHandler>>>,
}
#[expect(
    unsafe_code,
    reason = "notify a retained VST3 host interface on the UI thread"
)]
impl Connection {
    fn restart(&self, flags: i32) {
        let handler = self.handler.borrow().clone();
        if let Some(host) = handler {
            // SAFETY: The retained handler belongs to this controller.
            unsafe {
                host.restartComponent(flags);
            }
        }
    }
    fn selection(&self) {
        self.restart(kParamTitlesChanged | kParamValuesChanged | kLatencyChanged);
    }
    fn notify(&self, session: &Session, change: Change) {
        let handler = self.handler.borrow().clone();
        let Some(h) = handler else {
            return;
        };
        // SAFETY: Host interface retained for these calls. Every edit is
        // emitted on the UI thread and carries a valid normalized slot.
        unsafe {
            match change {
                Change::Selection => self.selection(),
                Change::Gesture(Edit::Begin(i)) => {
                    h.beginEdit(i as u32);
                }
                Change::Gesture(Edit::Set(i, x)) => {
                    let meta = session.entry().metadata;
                    h.performEdit(i as u32, from_kernel(meta, i, f64::from(x)));
                    if meta.setup_parameter() == Some(i) {
                        self.restart(kLatencyChanged);
                    }
                }
                Change::Gesture(Edit::End(i)) => {
                    h.endEdit(i as u32);
                }
                _ => {}
            }
        }
    }
}
