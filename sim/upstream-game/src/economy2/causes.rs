//! How the causes of a loss (`shock.rs`) are written to a save.
//!
//! A save holds the causes as a list in their order. New causes go to the end, so an older save has a shorter list: what is missing is zero.
//! A list ends after the last cause that is not zero, but not before the eighth, which is the layout of the saves before the closed transport
//! links. A game without them therefore writes the same bytes as before. A longer list than today's comes from a newer version
//! and is refused.

use std::fmt;

use serde::de::{Error, SeqAccess, Visitor};
use serde::ser::SerializeSeq;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::shock::CAUSES;

/// Causes that are always written.
const LEAST: usize = 8;

type List = [f64; CAUSES];

struct Parts(List);

pub fn serialize<S: Serializer>(list: &List, s: S) -> Result<S::Ok, S::Error> {
    let len = list
        .iter()
        .rposition(|x| *x != 0.0)
        .map_or(LEAST, |last| LEAST.max(last + 1));
    let mut seq = s.serialize_seq(Some(len))?;
    for x in &list[..len] {
        seq.serialize_element(x)?;
    }
    seq.end()
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<List, D::Error> {
    struct Causes;
    impl<'de> Visitor<'de> for Causes {
        type Value = List;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            write!(f, "a list of at most {CAUSES} causes")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<List, A::Error> {
            let mut out = [0.0; CAUSES];
            let mut len = 0;
            while let Some(x) = seq.next_element()? {
                *out.get_mut(len)
                    .ok_or_else(|| A::Error::invalid_length(len + 1, &self))? = x;
                len += 1;
            }
            Ok(out)
        }
    }
    d.deserialize_seq(Causes)
}

impl Serialize for Parts {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        serialize(&self.0, s)
    }
}

impl<'de> Deserialize<'de> for Parts {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        deserialize(d).map(Self)
    }
}

/// The same for the causes of a list of cells.
pub mod cells {
    use super::{Deserialize, Deserializer, List, Parts, Serializer};

    pub fn serialize<S: Serializer>(cells: &[(usize, List)], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(cells.iter().map(|(c, p)| (c, Parts(*p))))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<(usize, List)>, D::Error> {
        let list = Vec::<(usize, Parts)>::deserialize(d)?;
        Ok(list.into_iter().map(|(c, p)| (c, p.0)).collect())
    }
}
