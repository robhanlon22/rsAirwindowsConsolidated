//! Listen for an actual host-visible delay change through Foundation KVO.
#![expect(
    unsafe_code,
    reason = "Register a short-lived Objective-C test observer"
)]

use anyhow::{Context, ensure};
use objc2::{ClassType, define_class, msg_send, rc::Retained, runtime::AnyObject};
use objc2_audio_toolbox::AUAudioUnit;
use objc2_foundation::{NSDictionary, NSObject, NSString};
use std::{
    ffi::c_void,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

static NOTIFICATIONS: AtomicUsize = AtomicUsize::new(0);

define_class!(
    // SAFETY: A plain NSObject with no instance state or custom initializer.
    #[unsafe(super = NSObject)]
    #[name = "RSConsolidatedTestLatencyObserver"]
    struct Observer;

    impl Observer {
        // SAFETY: The observed key is latency and the KVO arguments are borrowed.
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observed(
            &self,
            _key: &NSString,
            _object: &AnyObject,
            _change: &NSDictionary,
            _context: *mut c_void,
        ) {
            NOTIFICATIONS.fetch_add(1, Relaxed);
        }
    }
);

pub(super) fn check(unit: &AUAudioUnit) -> anyhow::Result<()> {
    let key = NSString::from_str("latency");
    // SAFETY: All objects are retained until after the matching removal.
    // No early returns or assertions while the observer is registered.
    unsafe {
        let tree = unit.parameterTree().context("Madoggy parameters")?;
        let quality = tree.parameterWithAddress(2).context("Oversampling")?;
        let trim = tree.parameterWithAddress(0).context("Input trim")?;
        let observer: Retained<Observer> = msg_send![Observer::class(), new];
        let before = unit.latency();
        NOTIFICATIONS.store(0, Relaxed);
        let () = msg_send![unit, addObserver: &*observer, forKeyPath: &*key,
            options: 0usize, context: std::ptr::null_mut::<c_void>()];
        quality.setValue(0.);
        let after = unit.latency();
        let changed = NOTIFICATIONS.load(Relaxed);
        quality.setValue(0.);
        trim.setValue(0.9);
        let () = msg_send![unit, removeObserver: &*observer, forKeyPath: &*key];
        ensure!(before > after, "oversampling did not change the delay");
        ensure!(changed == 1, "received {changed} latency notifications");
        ensure!(
            NOTIFICATIONS.load(Relaxed) == changed,
            "spurious latency change"
        );
    }
    Ok(())
}
