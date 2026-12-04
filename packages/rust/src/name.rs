//! Names read back into the closed sets that write them. Every `FromStr` in
//! the crate is the exact inverse of its type's `as_str`: lowercase as written,
//! case-sensitive, nothing trimmed, and it fails with [`UnknownName`].

use std::error::Error;
use std::fmt;

/// A name outside the closed set a type reads, from that type's `FromStr`:
/// [`Kind`](crate::Kind), [`FieldType`](crate::FieldType),
/// [`TaskState`](crate::TaskState), [`Shape`](crate::Shape),
/// [`Better`](crate::Better), [`Live`](crate::Live) and
/// [`RefusalCode`](crate::RefusalCode).
///
/// ```
/// use anvil_md::{FieldType, Kind, UnknownName};
///
/// assert_eq!("longtext".parse::<FieldType>(), Ok(FieldType::LongText));
///
/// let kind = |name: &str| name.parse::<Kind>().map_err(|e: UnknownName| e.to_string());
/// assert_eq!(kind("scale"), Ok(Kind::Scale));
/// assert_eq!(kind("Scale"), Err("\"Scale\" is not a block kind".to_owned()));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct UnknownName {
    /// The name as given.
    pub name: String,
    /// What it was read as, in words: "block kind", "field type".
    expected: &'static str,
}

impl fmt::Display for UnknownName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\" is not a {}", self.name, self.expected)
    }
}

impl Error for UnknownName {}

/// The member of `all` that `as_str` writes as `name`; `expected` says what
/// the set is when none does.
pub(crate) fn read<T: Copy>(
    all: &[T],
    as_str: fn(T) -> &'static str,
    name: &str,
    expected: &'static str,
) -> Result<T, UnknownName> {
    all.iter()
        .copied()
        .find(|&member| as_str(member) == name)
        .ok_or_else(|| UnknownName {
            name: name.to_owned(),
            expected,
        })
}

#[cfg(test)]
mod tests {
    use std::fmt::Debug;
    use std::str::FromStr;

    use crate::{Better, FieldType, Kind, Live, RefusalCode, Shape, TaskState};

    /// Every member reads back from the name it writes, and from no other
    /// spelling of it.
    fn round_trips<T>(all: &[T], as_str: fn(T) -> &'static str)
    where
        T: Copy + Debug + PartialEq + FromStr,
    {
        for &member in all {
            let name = as_str(member);
            assert_eq!(name.parse::<T>().ok(), Some(member), "{name}");
            for other in [name.to_uppercase(), format!(" {name}"), format!("@{name}")] {
                assert!(other.parse::<T>().is_err(), "{other}");
            }
        }
        assert!("".parse::<T>().is_err());
    }

    #[test]
    fn every_closed_set_reads_back_what_it_writes() {
        round_trips(&Kind::ALL, Kind::as_str);
        round_trips(&FieldType::ALL, FieldType::as_str);
        round_trips(&TaskState::ALL, TaskState::as_str);
        round_trips(&Shape::ALL, Shape::as_str);
        round_trips(&Better::ALL, Better::as_str);
        round_trips(&Live::ALL, Live::as_str);
        round_trips(&RefusalCode::ALL, RefusalCode::as_str);
    }
}
