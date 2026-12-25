//! AUv3 resource lifecycle. The render block retains the Rust session and
//! preallocated storage independently of both the unit and the view.
mod block;
mod events;

use atomic_refcell::AtomicRefCell;
pub(super) use block::Internal;
use block2::{DynBlock, RcBlock};
use events::Automation;
use rs_consolidated::{BYPASS, Layout, MAX_FRAMES, Session};
use std::sync::Arc;

struct Storage {
    layout: Layout,
    planes: [Vec<f32>; 2],
    audio: [Vec<f64>; 2],
    automation: Automation,
}

struct Shared {
    session: Session,
    storage: AtomicRefCell<Option<Storage>>,
}

pub(super) struct Render {
    shared: Arc<Shared>,
    block: RcBlock<Internal>,
}

#[forbid(unsafe_code)]
impl Render {
    pub(super) fn new(session: Session) -> Self {
        let shared = Arc::new(Shared {
            session,
            storage: AtomicRefCell::new(None),
        });
        let block = block::make(Arc::clone(&shared));
        Self { shared, block }
    }
    pub(super) fn block(&self) -> *mut DynBlock<Internal> {
        RcBlock::as_ptr(&self.block)
    }
    pub(super) fn bypass(&self) -> bool {
        self.shared.session.value(BYPASS) != 0.
    }
    pub(super) fn set_bypass(&self, value: bool) {
        self.shared.session.set(BYPASS, f32::from(value));
    }
    pub(super) fn prepare(&self, rate: f64, layout: Layout, max: u32) -> bool {
        let Ok(mut slot) = self.shared.storage.try_borrow_mut() else {
            return false;
        };
        let n = max as usize;
        if !(1..=MAX_FRAMES).contains(&n) || self.shared.session.activate(rate, layout).is_none() {
            return false;
        }
        *slot = Some(Storage {
            layout,
            planes: std::array::from_fn(|_| vec![0.; n]),
            audio: std::array::from_fn(|_| vec![0.; n]),
            automation: Automation::new(),
        });
        true
    }
    pub(super) fn reset(&self) {
        if let Ok(mut slot) = self.shared.storage.try_borrow_mut()
            && let Some(storage) = slot.as_mut()
            && let Some(mut block) = self.shared.session.block()
        {
            storage.automation.reset();
            block.reset();
        }
    }
    pub(super) fn release(&self) {
        if let Ok(mut slot) = self.shared.storage.try_borrow_mut() {
            *slot = None;
        }
    }
}
