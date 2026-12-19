//! `uuids()`, behind the `uuid` feature: the `uuid` crate's `Uuid`s of version 4 and 7, their
//! version and variant set by construction, so no draw is invalid (decision 82, E24). Drawn by
//! type too, `any::<Uuid>()`, and written in a pin line as the text it parses from.

use uuid::Uuid;

use crate::arbitrary::{Arbitrary, ByType};
use crate::form::Form;
use crate::source_form::SourceForm;
use crate::source_form::by_domain::writes_by_type;
use crate::{Domain, Source, Writes};

/// How often a draw is an edge, the nil UUID or the max: the contract's `calendar.edgeShare`.
const EDGE_SHARE: f64 = 0.2;

/// The drawn bits of the high half: all but the version's 4.
const HIGH_BITS: u64 = (1 << 60) - 1;

/// The drawn bits of the low half: all but the variant's 2.
const LOW_BITS: u64 = (1 << 62) - 1;

/// The variant's bits, `10`, at the top of the low half: RFC 9562's.
const VARIANT: u64 = 1 << 63;

/// UUIDs of version 4 and 7, version 4 first, the `uuid` crate's [`Uuid`]: their version and
/// variant set by construction, so no draw is invalid; about one try in five, the nil UUID or the
/// max. A counterexample shrinks toward the UUID whose drawn bits are all zero,
/// `00000000-0000-4000-8000-000000000000`, still a version 4. Version 7's first 48 bits are a
/// time in milliseconds; both versions draw them as bits.
///
/// # Examples
///
/// ```
/// use proptastic::{for_all, uuids};
///
/// for_all(uuids())
///     .id("a_uuid_reads_back_from_its_text")
///     .check(|id| assert_eq!(id.to_string().parse::<uuid::Uuid>(), Ok(id)));
/// ```
#[cfg_attr(docsrs, doc(cfg(feature = "uuid")))]
pub fn uuids() -> Uuids {
    Uuids
}

/// UUIDs, the `uuid` crate's [`Uuid`]: made by [`uuids`].
#[cfg_attr(docsrs, doc(cfg(feature = "uuid")))]
#[derive(Debug, Clone, Copy)]
pub struct Uuids;

impl Domain<Uuid> for Uuids {
    /// The version, then the bits, then whether an edge takes their place: so the nil UUID's
    /// choices are the anchor's and more, and a counterexample shrinks to the anchor, not to it.
    fn draw(&self, source: &mut Source) -> Uuid {
        let version: u64 = if source.even(1) == 0 { 4 } else { 7 };
        let high = source.even(HIGH_BITS);
        let low = source.even(LOW_BITS);
        if source.edge(EDGE_SHARE) {
            return if source.even(1) == 0 {
                Uuid::nil()
            } else {
                Uuid::max()
            };
        }
        let most = ((high >> 12) << 16) | (version << 12) | (high & 0xFFF);
        Uuid::from_u64_pair(most, VARIANT | low)
    }
}

impl Writes<Uuid> for Uuids {
    writes_by_type!(self, Uuid);
}

/// As [`uuids`] draws them.
impl Arbitrary for Uuid {
    fn arbitrary(source: &mut Source, _by_type: &ByType<'_>) -> Self {
        uuids().draw(source)
    }
}

/// `"67e55044-10b1-426f-9247-bb680e5fe0c8".parse::<Uuid>().unwrap()`, shown as written: a UUID has
/// no literal, and its text reads as the failure shows it.
impl SourceForm for Uuid {
    fn source_form(&self) -> Option<Form> {
        Some(Form::text(format!("\"{self}\".parse::<Uuid>().unwrap()")))
    }

    fn shown(&self) -> Form {
        Form::text(self.to_string())
    }
}

#[cfg(test)]
mod tests;
