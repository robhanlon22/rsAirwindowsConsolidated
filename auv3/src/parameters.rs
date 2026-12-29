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
use rs_consolidated::catalog::{Entry, entries};
use rs_consolidated::{BYPASS, COUNT, MONO, Parameters, Session};
use std::{
    ptr::{self, NonNull},
    sync::{
        Arc,
        atomic::{
            AtomicU64,
            Ordering::{Acquire, Relaxed, Release},
        },
    },
};

// AudioToolbox caches the provider's first answer for each scheduled
// event. Report a ramp's destination there, even when only its first
// sample has rendered. The session keeps the audible value for recall.
pub(super) struct Controls {
    pub(super) session: Session,
    active: AtomicU64,
    generation: AtomicU64,
    ramps: [AtomicU64; COUNT],
}

impl Controls {
    pub(super) fn new(session: Session) -> Self {
        Self {
            session,
            active: AtomicU64::new(0),
            generation: AtomicU64::new(0),
            ramps: [const { AtomicU64::new(0) }; COUNT],
        }
    }

    pub(super) fn publish(
        &self,
        block: &rs_consolidated::Block<'_>,
        targets: impl Iterator<Item = (usize, f32)>,
    ) {
        let mut active = 0;
        for (i, target) in targets {
            let word = u64::from(block.value(i).to_bits()) | (u64::from(target.to_bits()) << 32);
            self.ramps[i].store(word, Relaxed);
            active |= 1 << i;
        }
        self.generation.store(block.generation(), Relaxed);
        self.active.store(active, Release);
    }

    // Reset or deactivation cancels the interpolation. Keep the target
    // that AudioToolbox has cached, unless the control has since changed.
    pub(super) fn finish(&self) {
        let mut active = self.active.swap(0, Acquire);
        let generation = self.generation.load(Relaxed);
        while active != 0 {
            let i = active.trailing_zeros() as usize;
            active &= active - 1;
            let word = self.ramps[i].load(Relaxed);
            let rendered = f32::from_bits(word as u32);
            let target = f32::from_bits((word >> 32) as u32);
            self.session.finish_ramp(generation, i, rendered, target);
        }
    }

    fn value(&self, i: usize) -> f32 {
        let value = self.session.value(i);
        if i < COUNT
            && self.active.load(Acquire) & (1 << i) != 0
            && self.generation.load(Relaxed) == self.session.generation()
        {
            let word = self.ramps[i].load(Relaxed);
            if word as u32 == value.to_bits() {
                return f32::from_bits((word >> 32) as u32);
            }
        }
        value
    }

    fn edit(&self, selection: u64, i: usize, value: f32) -> bool {
        if !self.session.set_for_selection(selection, i, value) {
            return false;
        }
        self.active.fetch_and(!(1 << i), Relaxed);
        true
    }
}

fn can_ramp(entry: &Entry, index: usize) -> bool {
    !matches!(index, BYPASS | MONO) && entry.metadata.menu(index).is_none()
}

/// Apply the same control policy to the host tree and to scheduled changes.
pub(super) fn event(entry: &Entry, index: usize, value: f32) -> Option<(f32, bool)> {
    if entry.metadata.setup_parameter() == Some(index) {
        return None;
    }
    Some((entry.normalized(index, value)?, can_ramp(entry, index)))
}

// Use each individual effect's stable four-character subtype. A new catalog
// entry can change a row number without changing the saved preset number.
fn number(entry: &Entry) -> isize {
    u32::from_be_bytes(entry.metadata.au_subtype()) as isize
}

pub(super) fn preset(entry: &Entry) -> Retained<AUAudioUnitPreset> {
    airwindows_auv3_core::preset(number(entry), entry.metadata.name)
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
pub(super) fn tree(
    controls: &Arc<Controls>,
    unit: &super::unit::Unit,
) -> Retained<AUParameterTree> {
    let session = &controls.session;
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
        } else if can_ramp(entry, i) {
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
    let s = Arc::clone(controls);
    let observe = RcBlock::new(move |param: NonNull<AUParameter>, value: f32| {
        let i = index(param);
        let previous = (setup == Some(i)).then(|| s.session.latency());
        if s.edit(selection, i, value)
            && let Some(before) = previous
            && before != s.session.latency()
            && let Some(unit) = owner.load()
        {
            unit.timing_changed();
        }
    });
    let s = Arc::clone(controls);
    let provide = RcBlock::new(move |param: NonNull<AUParameter>| s.value(index(param)));
    let s = Arc::clone(controls);
    let string = RcBlock::new(move |param: NonNull<AUParameter>, x: *const f32| {
        let i = index(param);
        // SAFETY: A non-null optional pointer is the host's float for this call.
        let value = unsafe { x.as_ref() }.copied().unwrap_or_else(|| s.value(i));
        let text = NSString::from_str(&entry.display(i, value));
        // SAFETY: Return a non-null autoreleased NSString (+0) to the caller.
        unsafe { NonNull::new_unchecked(Retained::autorelease_return(text)) }
    });
    let s = Arc::clone(controls);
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

#[test]
fn scheduled_changes_respect_the_active_control_bank() {
    use rs_consolidated::{INPUT, OUTPUT};
    let mut saw_setup = false;
    let mut saw_menu = false;
    for entry in entries() {
        assert_eq!(event(entry, OUTPUT, 2.), Some((1., true)));
        assert_eq!(event(entry, INPUT, -1.), Some((0., true)));
        assert_eq!(event(entry, BYPASS, 0.5), Some((1., false)));
        assert_eq!(event(entry, MONO, 0.49), Some((0., false)));
        assert_eq!(event(entry, OUTPUT, f32::NAN), None);
        for i in 0..rs_consolidated::SLOTS {
            let expected = if entry.label(i).is_none() {
                None
            } else if entry.metadata.setup_parameter() == Some(i) {
                saw_setup = true;
                None
            } else {
                let menu = entry.metadata.menu(i).is_some();
                saw_menu |= menu;
                Some((0.375, !menu))
            };
            assert_eq!(
                event(entry, i, 0.375),
                expected,
                "{} slot {i}",
                entry.metadata.name
            );
        }
    }
    assert!(saw_menu);
    // Only Madoggy has a latency setting in this catalog.
    assert_eq!(saw_setup, cfg!(feature = "plus"));
}

#[test]
fn ramp_targets_apply_only_to_the_original_unedited_controls() {
    use rs_consolidated::{INPUT, OUTPUT};
    let controls = Controls::new(Session::default());
    let s = &controls.session;
    s.activate(48_000., rs_consolidated::Layout::Stereo)
        .expect("clock");
    let selection = s.selection();
    let start = |target| {
        let mut block = s.block().expect("prepared");
        block.set(OUTPUT, 0.375);
        controls.publish(&block, [(OUTPUT, target), (INPUT, 0.25)].into_iter());
    };
    start(1.);
    assert_eq!(controls.value(OUTPUT), 1.);
    assert_eq!(s.value(OUTPUT), 0.375);
    let state = s.state();
    assert!(controls.edit(selection, OUTPUT, 0.5));
    assert_eq!(controls.value(OUTPUT), 0.5);
    assert_eq!(controls.value(INPUT), 0.25);
    controls.finish();
    assert_eq!(s.value(OUTPUT), 0.5);
    assert_eq!(s.value(INPUT), 0.25);

    // A render may finish after the host restored the same effect with
    // the same value. Its target belongs to the old generation.
    assert!(s.set(OUTPUT, 0.375));
    let old = s.block().expect("prepared");
    assert!(s.restore(&state).is_some());
    controls.publish(&old, [(OUTPUT, 0.125)].into_iter());
    drop(old);
    assert_eq!(controls.value(OUTPUT), 0.375);
    controls.finish();
    assert_eq!(s.state(), state);

    start(0.75);
    assert!(!controls.edit(selection, OUTPUT, 0.5));
    assert_eq!(controls.value(OUTPUT), 0.75);
    assert!(s.set(OUTPUT, 0.125));
    controls.finish();
    assert_eq!(s.value(OUTPUT), 0.125);
    start(0.75);
    controls.finish();
    assert_eq!(s.value(OUTPUT), 0.75);
}
