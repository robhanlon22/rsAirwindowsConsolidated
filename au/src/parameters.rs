//! AU menus expose integer indices. Continuous controls keep normalized travel.
use crate::{BUSY, Plugin, guard, properties};
use objc2_audio_toolbox as au;
use rs_consolidated::{BYPASS, Parameters};
use std::mem::MaybeUninit;

impl Plugin {
    pub(super) fn parameter(&self, index: usize) -> bool {
        index != BYPASS && self.session.entry().label(index).is_some()
    }
    pub(super) fn host_parameter(&self, index: usize, x: f32) -> f32 {
        self.session
            .entry()
            .metadata
            .menu(index)
            .map_or(x, |m| m.index(x) as f32)
    }
    pub(super) fn normalized_parameter(&self, index: usize, value: f32) -> Option<f32> {
        let entry = self.session.entry();
        if !value.is_finite() {
            return None;
        }
        if entry.metadata.menu(index).is_some() {
            return entry
                .metadata
                .params
                .get(index)?
                .normalize_host_value(f64::from(value.round()))
                .map(|x| x as f32);
        }
        entry.normalized(index, value)
    }
}

pub(super) extern "C" fn get(
    unit: &Plugin,
    id: u32,
    scope: u32,
    elem: u32,
    out: Option<&mut MaybeUninit<f32>>,
) -> i32 {
    let index = id as usize;
    let Some(out) = out.filter(|_| scope == 0 && elem == 0 && unit.parameter(index)) else {
        return au::kAudioUnitErr_InvalidParameter;
    };
    out.write(unit.host_parameter(index, unit.session.value(index)));
    0
}
pub(super) extern "C" fn set(
    unit: &Plugin,
    id: u32,
    scope: u32,
    elem: u32,
    value: f32,
    offset: u32,
) -> i32 {
    guard(|| {
        let index = id as usize;
        if scope != 0 || elem != 0 || !unit.parameter(index) {
            return Err(au::kAudioUnitErr_InvalidParameter);
        }
        let x = unit
            .normalized_parameter(index, value)
            .ok_or(au::kAudioUnitErr_InvalidParameterValue)?;
        let setup = unit.session.entry().metadata.setup_parameter() == Some(index);
        if offset == 0 {
            unit.session.set(index, x);
            if setup {
                properties::changed(unit, au::kAudioUnitProperty_Latency, 0, 0);
            }
            return Ok(());
        }
        if setup || offset >= unit.setup.try_borrow().map_err(|_| BUSY)?.max_frames {
            return Err(au::kAudioUnitErr_InvalidParameterValue);
        }
        unit.schedule
            .try_borrow_mut()
            .map_err(|_| BUSY)?
            .push(unit, std::iter::once((offset as usize, index, x)))
    })
}
