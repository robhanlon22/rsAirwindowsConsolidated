//! AUv3 project and preset state use the same RSC1 envelope as the other formats.
#![forbid(unsafe_code)]
use objc2::{rc::Retained, runtime::AnyObject};
use objc2_foundation::{NSData, NSDictionary, NSNumber, NSString};
use rs_consolidated::{STATE_SIZE, Session};
use rs_consolidated_catalog::{AU_MANUFACTURER, AUV3_SUBTYPE};

type Dictionary = NSDictionary<NSString, AnyObject>;

fn code(s: &str) -> i32 {
    i32::from_be_bytes(s.as_bytes().try_into().expect("four character code"))
}

pub(super) fn save(session: &Session) -> Retained<Dictionary> {
    Dictionary::from_slices(
        &[
            &*NSString::from_str("version"),
            &*NSString::from_str("type"),
            &*NSString::from_str("subtype"),
            &*NSString::from_str("manufacturer"),
            &*NSString::from_str("name"),
            &*NSString::from_str("data"),
        ],
        &[
            &NSNumber::new_i32(0),
            &NSNumber::new_i32(code("aufx")),
            &NSNumber::new_i32(code(AUV3_SUBTYPE)),
            &NSNumber::new_i32(code(AU_MANUFACTURER)),
            &NSString::from_str(session.entry().metadata.name),
            &NSData::with_bytes(&session.state()),
        ],
    )
}
pub(super) fn load(session: &Session, dict: &Dictionary) -> bool {
    let get = |k: &str| dict.objectForKey(&NSString::from_str(k));
    let number = |k: &str| {
        get(k)?
            .downcast::<NSNumber>()
            .ok()
            .map(|n| n.longLongValue())
    };
    if number("version") != Some(0)
        || number("type") != Some(code("aufx").into())
        || number("subtype") != Some(code(AUV3_SUBTYPE).into())
        || number("manufacturer") != Some(code(AU_MANUFACTURER).into())
    {
        return false;
    }
    get("data")
        .and_then(|obj| obj.downcast::<NSData>().ok())
        .is_some_and(|bytes| {
            bytes.len() == STATE_SIZE && session.restore(&bytes.to_vec()).is_some()
        })
}
