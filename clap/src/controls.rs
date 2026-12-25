//! Slot IDs and normalized ranges stay stable as the selected processor changes.
//! The host gets the selected processor's names, units and string conversions.
use crate::Main;
use clack_extensions::params::{
    ParamDisplayWriter, ParamInfo, ParamInfoFlags, ParamInfoWriter, PluginMainThreadParams,
};
use clack_plugin::{events::event_types::ParamValueEvent, prelude::*, utils::Cookie};
use rs_consolidated::{BYPASS, COUNT, MONO, Parameters};
use std::{
    ffi::CStr,
    fmt::{self, Write},
};

fn index(id: ClapId) -> Option<usize> {
    let i = id.get() as usize;
    (i < COUNT).then_some(i)
}

pub(super) fn changes<'a>(
    input: &'a InputEvents<'_>,
) -> impl Iterator<Item = (usize, usize, f32)> + 'a {
    input.iter().filter_map(|raw| {
        let event = raw.as_event::<ParamValueEvent>()?;
        if !event.pckn().matches_all() || !event.value().is_finite() {
            return None;
        }
        let i = index(event.param_id()?)?;
        Some((
            event.header().time() as usize,
            i,
            event.value().clamp(0., 1.) as f32,
        ))
    })
}

impl PluginMainThreadParams for Main<'_> {
    fn count(&self) -> u32 {
        COUNT as u32
    }
    fn get_info(&self, index: u32, writer: &mut ParamInfoWriter<'_>) {
        let i = index as usize;
        if i >= COUNT {
            return;
        }
        let entry = self.shared.session.entry();
        let mut flags = ParamInfoFlags::REQUIRES_PROCESS;
        if self.setup.get() != Some(i) {
            flags |= ParamInfoFlags::IS_AUTOMATABLE;
        }
        if i == BYPASS {
            flags |= ParamInfoFlags::IS_BYPASS;
        }
        if matches!(i, BYPASS | MONO) {
            flags |= ParamInfoFlags::IS_STEPPED;
        }
        let fallback;
        let name = if let Some(name) = entry.label(i) {
            name
        } else {
            flags |= ParamInfoFlags::IS_HIDDEN;
            fallback = format!("Control {}", i + 1);
            &fallback
        };
        writer.set(&ParamInfo {
            id: ClapId::new(index),
            name: name.as_bytes(),
            module: b"",
            flags,
            cookie: Cookie::empty(),
            min_value: 0.,
            max_value: 1.,
            default_value: f64::from(entry.default_value(i)),
        });
    }
    fn get_value(&self, id: ClapId) -> Option<f64> {
        Some(f64::from(self.shared.session.value(index(id)?)))
    }
    fn value_to_text(
        &self,
        id: ClapId,
        value: f64,
        writer: &mut ParamDisplayWriter<'_>,
    ) -> fmt::Result {
        let i = index(id).ok_or(fmt::Error)?;
        if !value.is_finite() {
            return Err(fmt::Error);
        }
        let entry = self.shared.session.entry();
        let v = value.clamp(0., 1.) as f32;
        let text = if entry.label(i).is_some() {
            entry.display(i, v)
        } else {
            format!("{v:.3}")
        };
        if text.len() > writer.remaining_len() {
            return Err(fmt::Error);
        }
        writer.write_str(&text)
    }
    fn text_to_value(&self, id: ClapId, text: &CStr) -> Option<f64> {
        let i = index(id)?;
        let text = text.to_str().ok()?.trim();
        let entry = self.shared.session.entry();
        if entry.label(i).is_none() {
            return text.parse().ok().filter(|x| (0.0..=1.0).contains(x));
        }
        Some(f64::from(entry.parse(i, text)?))
    }
    fn flush(&self, input: &InputEvents<'_>, output: &mut OutputEvents<'_>) {
        for (_, i, x) in changes(input) {
            self.shared.session.set(i, x);
        }
        self.shared.edits.flush(output);
    }
}
