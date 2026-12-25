//! A parameter tree follows the chosen effect. Stable identifiers follow the slots.
//! The audio callback reads Rust state directly and never traverses the tree.
use airwindows_panel::Edit;
use block2::RcBlock;
use objc2::rc::{Retained, Weak};
use objc2_audio_toolbox::{
    AUAudioUnit, AUAudioUnitPreset, AUParameter, AUParameterAutomationEventType as Action,
    AUParameterTree, AudioUnitParameterOptions as Flags, AudioUnitParameterUnit as Unit,
};
use objc2_foundation::{NSArray, NSString};
use rs_consolidated::{BYPASS, COUNT, MONO, Parameters, Session};
use rs_consolidated_catalog::{Entry, entries};
use std::ptr::{self, NonNull};

// Use each individual effect's stable four-character subtype. A new catalog
// entry can change a row number without changing the saved preset number.
fn number(entry: &Entry) -> isize {
    u32::from_be_bytes(entry.metadata.au_subtype()) as isize
}

#[expect(unsafe_code, reason = "Create and fill one AudioToolbox preset")]
pub(super) fn preset(entry: &Entry) -> Retained<AUAudioUnitPreset> {
    // SAFETY: Both properties are set on the new object before returning it.
    unsafe {
        let p = AUAudioUnitPreset::new();
        p.setNumber(number(entry));
        p.setName(&NSString::from_str(entry.metadata.name));
        p
    }
}
#[expect(unsafe_code, reason = "Read the factory preset number")]
pub(super) fn lookup(preset: &AUAudioUnitPreset) -> Option<&'static Entry> {
    // SAFETY: The host retains this preset through the property setter.
    let n = unsafe { preset.number() };
    entries().find(|e| number(e) == n)
}

#[expect(
    unsafe_code,
    reason = "Read the immutable address from the AU parameter block argument"
)]
fn index(parameter: NonNull<AUParameter>) -> usize {
    // SAFETY: Every implementor block receives a live parameter from its tree.
    unsafe { parameter.as_ref().address() as usize }
}

#[expect(
    unsafe_code,
    reason = "Configure the selected effect's AU parameter tree and callbacks"
)]
pub(super) fn tree(session: &Session, unit: &super::unit::Unit) -> Retained<AUParameterTree> {
    let selection = session.selection();
    let entry = session.entry();
    let mut children = Vec::with_capacity(COUNT);
    for i in 0..COUNT {
        let Some(name) = entry.label(i) else { continue };
        let discrete = matches!(i, BYPASS | MONO);
        let mut flags =
            Flags::Flag_IsReadable | Flags::Flag_IsWritable | Flags::Flag_ValuesHaveStrings;
        if entry.metadata.setup_parameter() == Some(i) {
            flags |= Flags::Flag_NonRealTime;
        } else if !discrete && entry.metadata.menu(i).is_none() {
            flags |= Flags::Flag_CanRamp;
        }
        let unit = if discrete {
            Unit::Boolean
        } else {
            Unit::Generic
        };
        // SAFETY: Each address and identifier is unique and the strings are copied by the tree.
        let p = unsafe {
            AUParameterTree::createParameterWithIdentifier_name_address_min_max_unit_unitName_flags_valueStrings_dependentParameters(
                &NSString::from_str(&format!("slot{i}")), &NSString::from_str(name),
                i as u64,0.,1.,unit,None,flags,None,None,
            )
        };
        // AudioToolbox can return the cached value before consulting the
        // provider on the first read after a preset or document change.
        // SAFETY: The parameter is private until its parent tree is installed.
        unsafe { p.setValue(session.value(i)) };
        children.push(p.into_super());
    }
    // SAFETY: The immutable array contains AUParameterNode subclasses.
    let tree = unsafe {
        AUParameterTree::createTreeWithChildren(&NSArray::from_retained_slice(&children))
    };
    // A host may retain an old tree beyond the lifetime of its unit. Only a
    // non-real-time setup control needs to message the unit.
    let owner = Weak::new(unit);
    let setup = entry.metadata.setup_parameter();
    let s = session.clone();
    let observe = RcBlock::new(move |param: NonNull<AUParameter>, value: f32| {
        let i = index(param);
        let previous = (setup == Some(i)).then(|| s.latency());
        if s.set_for_selection(selection, i, value)
            && let Some(before) = previous
            && before != s.latency()
            && let Some(unit) = owner.load()
        {
            unit.timing_changed();
        }
    });
    let s = session.clone();
    let provide = RcBlock::new(move |param: NonNull<AUParameter>| s.value(index(param)));
    let s = session.clone();
    let string = RcBlock::new(move |param: NonNull<AUParameter>, x: *const f32| {
        let i = index(param);
        // SAFETY: A non-null optional pointer is the host's float for this call.
        let value = unsafe { x.as_ref() }.copied().unwrap_or_else(|| s.value(i));
        let text = NSString::from_str(&entry.display(i, value));
        // SAFETY: Return a non-null autoreleased NSString (+0) to the caller.
        unsafe { NonNull::new_unchecked(Retained::autorelease_return(text)) }
    });
    let s = session.clone();
    let parse = RcBlock::new(
        move |param: NonNull<AUParameter>, text: NonNull<NSString>| {
            let i = index(param);
            // SAFETY: AudioToolbox lends the string for the callback.
            let text = unsafe { text.as_ref() }.to_string();
            entry.parse(i, &text).unwrap_or_else(|| s.value(i))
        },
    );
    // SAFETY: The tree copies each block. Blocks retain the shared session,
    // with only a zeroing weak reference back to the AU.
    unsafe {
        tree.setImplementorValueObserver(RcBlock::as_ptr(&observe));
        tree.setImplementorValueProvider(RcBlock::as_ptr(&provide));
        tree.setImplementorStringFromValueCallback(RcBlock::as_ptr(&string));
        tree.setImplementorValueFromStringCallback(RcBlock::as_ptr(&parse));
    }
    tree
}

#[expect(
    unsafe_code,
    reason = "Forward editor gestures to AU observers on the main thread"
)]
pub(super) fn send(unit: &AUAudioUnit, session: &Session, edit: Edit) -> bool {
    let (slot, action, x) = match edit {
        Edit::Begin(i) => (i, Action::Touch, session.value(i)),
        Edit::Set(i, x) => (i, Action::Value, x),
        Edit::End(i) => (i, Action::Release, session.value(i)),
        _ => return false,
    };
    // SAFETY: Hold the tree's live parameter during the synchronous notification.
    // No editor or engine lock is held if an observer calls back into the unit.
    unsafe {
        if let Some(p) = unit
            .parameterTree()
            .and_then(|t| t.parameterWithAddress(slot as u64))
        {
            p.setValue_originator_atHostTime_eventType(x, ptr::null_mut(), 0, action);
        }
    }
    action == Action::Value && session.entry().metadata.setup_parameter() == Some(slot)
}
