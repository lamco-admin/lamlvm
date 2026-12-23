//! The public enums that can gain variants are `#[non_exhaustive]`, so adding
//! one isn't a breaking change.
//!
//! This is an external crate, so for an exhaustive enum the wildcard arm below
//! would be unreachable, and `deny(unreachable_patterns)` would fail the build.

#![deny(unreachable_patterns)]

use embedded_io::ErrorKind;
use lamlvm::metadata::deserialize::{MetadataElement, MetadataValue};
use lamlvm::{Error, OpenLvError, Refusal};

#[test]
fn a_downstream_match_needs_a_wildcard_arm() {
    let error = match Error::WrongMagic {
        Error::Io { .. }
        | Error::UnexpectedEof
        | Error::WrongMagic
        | Error::Parse { .. }
        | Error::MultipleVGs
        | Error::PVDoesntContainItself
        | Error::Serde { .. }
        | Error::MissingMetadata
        | Error::MetadataNotUtf8 => "known",
        _ => "future",
    };
    let open: OpenLvError<ErrorKind> = OpenLvError::NoSegment;
    let open = match open {
        OpenLvError::Pv(_)
        | OpenLvError::NoSegment
        | OpenLvError::Unsupported(_)
        | OpenLvError::Refused(_)
        | OpenLvError::SeekOverflow => "known",
        _ => "future",
    };
    let refusal = match Refusal::SnapshotStore {
        Refusal::SnapshotStore
        | Refusal::MergePending
        | Refusal::CachedOrigin
        | Refusal::SegmentCountMismatch
        | Refusal::SegmentsNotContiguous => "known",
        _ => "future",
    };
    let value = match MetadataValue::Number(1) {
        MetadataValue::String(_) | MetadataValue::Number(_) | MetadataValue::Array(_) => "known",
        _ => "future",
    };
    let element = match (MetadataElement::Value {
        name: "a",
        value: MetadataValue::Number(1),
    }) {
        MetadataElement::Group { .. } | MetadataElement::Value { .. } => "known",
        _ => "future",
    };
    assert_eq!(
        (error, open, refusal, value, element),
        ("known", "known", "known", "known", "known")
    );
}
