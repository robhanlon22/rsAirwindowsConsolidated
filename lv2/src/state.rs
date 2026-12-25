//! Project chunks use the same little-endian representation as CLAP, VST3 and AU.
//! Factory presets identify an effect by name and carry normalized port values.
use super::{
    EFFECT, SESSION,
    plugin::{Plugin, feature},
};
use lv2_sys::{
    LV2_ATOM__Chunk, LV2_ATOM__String, LV2_Feature, LV2_Handle, LV2_STATE__interface,
    LV2_State_Flags, LV2_State_Handle, LV2_State_Interface, LV2_State_Retrieve_Function,
    LV2_State_Status as Status, LV2_State_Status_LV2_STATE_ERR_BAD_TYPE as BAD_TYPE,
    LV2_State_Status_LV2_STATE_ERR_UNKNOWN as ERROR, LV2_State_Status_LV2_STATE_SUCCESS as OK,
    LV2_State_Store_Function, LV2_URID__map, LV2_URID_Map,
};
use rs_consolidated::{STATE_SIZE, Session};
use std::{
    ffi::{CStr, c_char, c_void},
    panic::{AssertUnwindSafe, catch_unwind},
    ptr::null,
    slice,
};

pub(super) struct Ids {
    session: u32,
    effect: u32,
    chunk: u32,
    string: u32,
}
impl Ids {
    pub(super) unsafe fn map(features: *const *const LV2_Feature) -> Option<Self> {
        // SAFETY: An LV2 urid:map feature contains the host's LV2_URID_Map.
        let mapper = unsafe { &*feature(features, LV2_URID__map)?.cast::<LV2_URID_Map>() };
        let f = mapper.map?;
        let id = |name: &[u8]| {
            // SAFETY: All callers pass NUL-terminated static URI constants.
            let value = unsafe { f(mapper.handle, name.as_ptr().cast()) };
            (value != 0).then_some(value)
        };
        Some(Self {
            session: id(SESSION.to_bytes_with_nul())?,
            effect: id(EFFECT.to_bytes_with_nul())?,
            chunk: id(LV2_ATOM__Chunk)?,
            string: id(LV2_ATOM__String)?,
        })
    }
}

unsafe extern "C" fn save(
    handle: LV2_Handle,
    store: LV2_State_Store_Function,
    data: LV2_State_Handle,
    _: u32,
    _: *const *const LV2_Feature,
) -> Status {
    // SAFETY: The host keeps the instance live through save, which may race run.
    let (Some(p), Some(store)) = (unsafe { handle.cast::<Plugin>().as_ref() }, store) else {
        return ERROR;
    };
    catch_unwind(AssertUnwindSafe(|| {
        let bytes = p.session.state();
        let flags = LV2_State_Flags::LV2_STATE_IS_POD | LV2_State_Flags::LV2_STATE_IS_PORTABLE;
        // SAFETY: The host copies the portable byte array during this call.
        unsafe {
            store(
                data,
                p.ids.session,
                bytes.as_ptr().cast(),
                bytes.len(),
                p.ids.chunk,
                flags.into(),
            )
        }
    }))
    .unwrap_or(ERROR)
}

unsafe extern "C" fn restore(
    handle: LV2_Handle,
    get: LV2_State_Retrieve_Function,
    data: LV2_State_Handle,
    _: u32,
    _: *const *const LV2_Feature,
) -> Status {
    // SAFETY: The host keeps the instance and retrieval callback live for restore.
    let (Some(p), Some(get)) = (unsafe { handle.cast::<Plugin>().as_ref() }, get) else {
        return ERROR;
    };
    catch_unwind(AssertUnwindSafe(|| {
        let property = |key| {
            let (mut size, mut ty, mut flags) = (0, 0, 0);
            // SAFETY: The host fills the out parameters and lends the result until restore returns.
            let raw = unsafe { get(data, key, &mut size, &mut ty, &mut flags) };
            (!raw.is_null()).then_some((raw, size, ty))
        };
        if let Some((raw, len, ty)) = property(p.ids.session) {
            if ty != p.ids.chunk || len != STATE_SIZE {
                return BAD_TYPE;
            }
            // SAFETY: The host supplied exactly STATE_SIZE bytes under the session key.
            let bytes = unsafe { slice::from_raw_parts(raw.cast(), len) };
            return if p.session.restore(bytes).is_some() {
                OK
            } else {
                BAD_TYPE
            };
        }
        let entry = if let Some((raw, len, ty)) = property(p.ids.effect) {
            if ty != p.ids.string || !(2..=128).contains(&len) {
                return BAD_TYPE;
            }
            // SAFETY: LV2 specifies len initialized bytes, including the final NUL.
            let bytes = unsafe { slice::from_raw_parts(raw.cast(), len) };
            let name = CStr::from_bytes_with_nul(bytes)
                .ok()
                .and_then(|name| name.to_str().ok());
            let Some(effect) = name.and_then(rs_consolidated_catalog::find) else {
                return BAD_TYPE;
            };
            effect
        } else {
            // LV2 requires a graceful reset for an empty property map.
            rs_consolidated_catalog::GALACTIC
        };
        let preset = Session::new(entry);
        preset.set_size(p.session.size());
        if p.session.restore(&preset.state()).is_some() {
            OK
        } else {
            ERROR
        }
    }))
    .unwrap_or(ERROR)
}

static STATE: LV2_State_Interface = LV2_State_Interface {
    save: Some(save),
    restore: Some(restore),
};

pub(super) unsafe extern "C" fn extension(uri: *const c_char) -> *const c_void {
    // SAFETY: The host supplies a NUL-terminated URI when non-null.
    if !uri.is_null() && unsafe { CStr::from_ptr(uri) }.to_bytes_with_nul() == LV2_STATE__interface
    {
        (&raw const STATE).cast()
    } else {
        null()
    }
}
