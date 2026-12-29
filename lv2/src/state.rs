//! Project chunks use the same little-endian representation as CLAP, VST3 and AU.
//! Factory presets identify an effect by name and carry normalized port values.
use super::{EFFECT, SESSION, plugin::Plugin};
use airwindows_lv2_core::map;
use lv2_sys::{
    LV2_ATOM__Chunk, LV2_ATOM__String, LV2_Feature, LV2_Handle, LV2_STATE__interface,
    LV2_State_Flags, LV2_State_Handle, LV2_State_Interface, LV2_State_Retrieve_Function,
    LV2_State_Status as Status, LV2_State_Status_LV2_STATE_ERR_BAD_TYPE as BAD_TYPE,
    LV2_State_Status_LV2_STATE_ERR_NO_FEATURE as NO_FEATURE,
    LV2_State_Status_LV2_STATE_ERR_UNKNOWN as ERROR, LV2_State_Status_LV2_STATE_SUCCESS as OK,
    LV2_State_Store_Function,
};
use rs_consolidated::{STATE_SIZE, Session};
use std::{
    ffi::{CStr, c_char, c_void},
    panic::{AssertUnwindSafe, catch_unwind},
    ptr::null,
    slice,
};

#[derive(Clone, Copy)]
pub(super) struct Ids {
    session: u32,
    effect: u32,
    chunk: u32,
    string: u32,
}
impl Ids {
    pub(super) unsafe fn map(features: *const *const LV2_Feature) -> Option<Self> {
        // SAFETY: The host lends the URID mapper for this call.
        let id = |uri: &CStr| unsafe { map(features, uri) };
        Some(Self {
            session: id(SESSION)?,
            effect: id(EFFECT)?,
            chunk: id(CStr::from_bytes_with_nul(LV2_ATOM__Chunk).ok()?)?,
            string: id(CStr::from_bytes_with_nul(LV2_ATOM__String).ok()?)?,
        })
    }
}

unsafe extern "C" fn save(
    handle: LV2_Handle,
    store: LV2_State_Store_Function,
    data: LV2_State_Handle,
    _: u32,
    features: *const *const LV2_Feature,
) -> Status {
    // SAFETY: The host keeps the instance live through save, which may race run.
    let (Some(p), Some(store)) = (unsafe { handle.cast::<Plugin>().as_ref() }, store) else {
        return ERROR;
    };
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: A host can supply the mapper just for this state callback.
        let Some(ids) = p.ids.or_else(|| unsafe { Ids::map(features) }) else {
            return NO_FEATURE;
        };
        let bytes = p.session.state();
        let flags = LV2_State_Flags::LV2_STATE_IS_POD | LV2_State_Flags::LV2_STATE_IS_PORTABLE;
        // SAFETY: The host copies the portable byte array during this call.
        unsafe {
            store(
                data,
                ids.session,
                bytes.as_ptr().cast(),
                bytes.len(),
                ids.chunk,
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
    features: *const *const LV2_Feature,
) -> Status {
    // SAFETY: The host keeps the instance and retrieval callback live for restore.
    let (Some(p), Some(get)) = (unsafe { handle.cast::<Plugin>().as_ref() }, get) else {
        return ERROR;
    };
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: A host can supply the mapper just for this state callback.
        let Some(ids) = p.ids.or_else(|| unsafe { Ids::map(features) }) else {
            return NO_FEATURE;
        };
        let property = |key| {
            let (mut size, mut ty, mut flags) = (0, 0, 0);
            // SAFETY: The host fills the out parameters and lends the result until restore returns.
            let raw = unsafe { get(data, key, &mut size, &mut ty, &mut flags) };
            (!raw.is_null()).then_some((raw, size, ty))
        };
        if let Some((raw, len, ty)) = property(ids.session) {
            if ty != ids.chunk || len != STATE_SIZE {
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
        let entry = if let Some((raw, len, ty)) = property(ids.effect) {
            if ty != ids.string || !(2..=128).contains(&len) {
                return BAD_TYPE;
            }
            // SAFETY: LV2 specifies len initialized bytes, including the final NUL.
            let bytes = unsafe { slice::from_raw_parts(raw.cast(), len) };
            let name = CStr::from_bytes_with_nul(bytes)
                .ok()
                .and_then(|name| name.to_str().ok());
            let Some(effect) = name.and_then(rs_consolidated::catalog::find) else {
                return BAD_TYPE;
            };
            effect
        } else {
            // LV2 requires a graceful reset for an empty property map.
            rs_consolidated::catalog::GALACTIC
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
