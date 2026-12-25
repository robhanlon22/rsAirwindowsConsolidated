//! Use the suite's interpolation rules for VST3. One lookahead point per
//! parameter resolves repeated offsets before starting a ramp.
use crate::component::{from_kernel, to_kernel};
use airwindows_dsp::Metadata;
use rs_consolidated::{BYPASS, Block, COUNT, MONO, Session};
use vst3::{
    ComRef,
    Steinberg::{
        Vst::{IParamValueQueueTrait, IParameterChanges, IParameterChangesTrait},
        kResultOk,
    },
};

/// Cache a future automation point by value. Never retain a host queue.
#[derive(Clone, Copy)]
enum Cursor {
    Start,
    Pending {
        id: u32,
        points: i32,
        index: i32,
        offset: usize,
        value: f64,
        // Previous point offset + 1, including zero for the implicit point.
        origin: usize,
        start: f64,
        continuous: bool,
        lookahead: Option<(usize, f64)>,
    },
    Done,
}

type Track = (Cursor, Option<(u32, f64)>);

struct Source {
    desc: &'static Metadata,
    values: [f64; COUNT],
}
pub(super) fn flush(session: &Session, changes: Option<ComRef<'_, IParameterChanges>>) {
    let desc = session.entry().metadata;
    let source = Source {
        desc,
        values: std::array::from_fn(|i| from_kernel(desc, i, f64::from(session.value(i)))),
    };
    for (_, i, v) in points(source, changes, 0) {
        session.set(i, v);
    }
}

pub(super) fn events<'a>(
    block: &Block<'_>,
    changes: Option<ComRef<'a, IParameterChanges>>,
    frames: usize,
) -> impl Iterator<Item = (usize, usize, f32)> + 'a {
    let desc = block.entry().metadata;
    let source = Source {
        desc,
        values: std::array::from_fn(|i| from_kernel(desc, i, f64::from(block.value(i)))),
    };
    points(source, changes, frames)
}

#[expect(
    unsafe_code,
    reason = "inspect borrowed parameter queues for the duration of process"
)]
fn points<'a>(
    source: Source,
    changes: Option<ComRef<'a, IParameterChanges>>,
    frames: usize,
) -> impl Iterator<Item = (usize, usize, f32)> + 'a {
    let count = changes.map_or(0, |p| {
        // SAFETY: A non-null host list remains live for this process call.
        unsafe { p.getParameterCount() }.clamp(0, COUNT as i32) as usize
    });
    let mut tracks = [(Cursor::Start, None); COUNT];
    let mut at = 0;
    let mut index = 0;
    let mut next = frames;
    std::iter::from_fn(move || {
        loop {
            if index >= count {
                if next >= frames {
                    return None;
                }
                at = next;
                next = frames;
                index = 0;
            }
            let i = index;
            index += 1;
            let track = &mut tracks[i];
            *track = read_queue(
                &source,
                track.0,
                at,
                frames,
                || {
                    // SAFETY: i is within the reported queue count.
                    unsafe { ComRef::from_raw(changes?.getParameterData(i as i32)) }
                },
                |q| {
                    // SAFETY: The host queue was borrowed for this call.
                    unsafe { (q.getParameterId(), q.getPointCount()) }
                },
                |q, k| {
                    let mut offset = 0;
                    let mut value = 0.;
                    // SAFETY: k is in the queue's point range, with valid output slots.
                    let status = unsafe { q.getPoint(k, &raw mut offset, &raw mut value) };
                    (status == kResultOk).then_some((offset, value))
                },
            );
            if let Cursor::Pending {
                offset,
                start,
                value,
                continuous,
                ..
            } = track.0
            {
                next = next.min(if continuous && start != value {
                    at + 1
                } else {
                    offset
                });
            }
            if let Some((id, value)) = track.1 {
                return Some((
                    at,
                    id as usize,
                    to_kernel(source.desc, id as usize, value) as f32,
                ));
            }
        }
    })
}
fn interpolate(cursor: Cursor, at: usize) -> Track {
    let Cursor::Pending {
        id,
        start,
        origin,
        value,
        offset,
        continuous: true,
        ..
    } = cursor
    else {
        return (cursor, None);
    };
    let fraction = (at + 1 - origin) as f64 / (offset + 1 - origin) as f64;
    (cursor, Some((id, start + (value - start) * fraction)))
}

// Consume every point at most once. Keep one extra continuous endpoint
// to resolve duplicate offsets *before* interpolating toward the winner.
// Discrete queues use sample-and-hold, including bypass. A setup change
// applies to the entire callback, even when sent as a last-sample point.
fn read_queue<Q>(
    state: &Source,
    cursor: Cursor,
    at: usize,
    n: usize,
    borrow: impl FnOnce() -> Option<Q>,
    metadata: impl FnOnce(&Q) -> (u32, i32),
    mut point: impl FnMut(&Q, i32) -> Option<(i32, f64)>,
) -> Track {
    let (queue, id, points, first, mut current, mut future) = match cursor {
        Cursor::Start => {
            let Some(queue) = borrow() else {
                return (Cursor::Done, None);
            };
            let (id, points) = metadata(&queue);
            if id as usize >= COUNT {
                return (Cursor::Done, None);
            }
            (Some(queue), id, points, 0, None, None)
        }
        Cursor::Pending { offset, .. } if at < offset => return interpolate(cursor, at),
        Cursor::Pending {
            id,
            points,
            index,
            offset,
            value,
            lookahead,
            ..
        } => {
            if index + 1 == points && lookahead.is_none() {
                return (Cursor::Done, Some((id, value)));
            }
            (
                borrow(),
                id,
                points,
                index + 1,
                Some((offset, value)),
                lookahead,
            )
        }
        Cursor::Done => return (Cursor::Done, None),
    };
    let setup = state.desc.setup_parameter() == Some(id as usize);
    let continuous =
        !matches!(id as usize, BYPASS | MONO) && state.desc.menu_steps(id as usize) == 0;
    let mut last = first - 1;
    let mut lookahead = None;
    if let Some(queue) = queue {
        for index in first..points {
            last = index;
            let Some((offset, value)) = point(&queue, index) else {
                continue;
            };
            let offset = offset as usize;
            if !value.is_finite() || (n > 0 && offset >= n) {
                continue;
            }
            let value = value.clamp(0., 1.);
            if setup || n == 0 || offset <= at {
                current = Some((offset, value));
            } else if future.is_some_and(|(end, _)| offset > end) {
                lookahead = Some((offset, value));
                break;
            } else {
                future = Some((offset, value));
                if !continuous {
                    break;
                }
            }
        }
    }
    let update = current.map(|(_, value)| (id, value));
    let Some((offset, value)) = future else {
        return (Cursor::Done, update);
    };
    let (origin, start) =
        current.map_or_else(|| (0, state.values[id as usize]), |(i, v)| (i + 1, v));
    let next = Cursor::Pending {
        id,
        points,
        index: last,
        offset,
        value,
        start,
        origin,
        continuous,
        lookahead,
    };
    if current.is_none() {
        interpolate(next, at)
    } else {
        (next, update)
    }
}
