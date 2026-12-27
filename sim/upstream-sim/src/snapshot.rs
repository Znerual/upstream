//! Saving and restoring the state of a running model beside its static data.
//!
//! A model holds two kinds of fields: state that changes while it runs, and static data read from
//! files (tables, series, terrain factors) that a restart reads again. A save must hold every
//! field of the first kind and should not hold the second. Forgetting a field gives a run that
//! continues slightly wrong without an error, so the split is checked by the compiler:
//!
//! - Plain state types derive `serde::Serialize` and `serde::Deserialize`. A new field is saved
//!   without further work, or fails to compile when its type cannot be saved.
//! - A type that also holds static data implements [`Snapshot`] with the macro
//!   [`snapshot!`](crate::snapshot!), which names every field once, in one of five groups. The
//!   macro takes the value apart without `..`, so a field in no group does not compile.
//!
//! | Group | Saved | Restored | Meaning |
//! |---|---|---|---|
//! | `saved` | whole value | replaced | state, and parameters that the run changes |
//! | `nested` | by its own [`Snapshot`] | in place | a part that itself holds static data |
//! | `optional` | the same, left out while `None` | in place | a part of a model that can be switched off: a save without it leaves the fresh part, a part that only the save has is dropped |
//! | `fixed` | no | kept | static data; must not change while the model runs ([`Snapshot::fixed`]) |
//! | `runtime` | no | kept | caches, handles of devices; the caller sets them after a restore |
//!
//! A restore therefore needs a model built from the same files ([`Snapshot::restore`] works in
//! place). [`Snapshot::fixed`] gives a hash of every `fixed` field, so that a test can compare a
//! fresh model with a played one and find a field put into the wrong group.
//!
//! The module knows no file format; the caller serialises [`Snapshot::capture`] with any serde
//! format that keeps the bits of `f64` and `f32`, NaN included.

use std::fmt::{Debug, Write};

use serde::{Serialize, de::DeserializeOwned};

/// A model whose state can be saved and put back into a model built from the same static data.
pub trait Snapshot {
    /// The state, borrowed, for writing.
    type Ref<'a>: Serialize
    where
        Self: 'a;
    /// The state, owned, as read back.
    type Owned: DeserializeOwned;

    /// The state of the model.
    fn capture(&self) -> Self::Ref<'_>;

    /// Replaces the state by a saved one; the static data stay. Errors when the saved state does
    /// not fit the model (another number of parts, a layer only one of them has); the model is
    /// then partly restored and must not be used.
    fn restore(&mut self, saved: Self::Owned) -> Result<(), String>;

    /// Adds the path and a hash of every field that counts as static data to `out`. They must be
    /// the same before and after a run.
    fn fixed(&self, path: &str, out: &mut Vec<(String, u64)>);
}

impl<T: Snapshot> Snapshot for Option<T> {
    type Ref<'a>
        = Option<T::Ref<'a>>
    where
        T: 'a;
    type Owned = Option<T::Owned>;

    fn capture(&self) -> Self::Ref<'_> {
        self.as_ref().map(T::capture)
    }

    fn restore(&mut self, saved: Self::Owned) -> Result<(), String> {
        match (self.as_mut(), saved) {
            (Some(x), Some(s)) => x.restore(s),
            (None, None) => Ok(()),
            (None, Some(_)) => Err("only in the save".into()),
            (Some(_), None) => Err("missing in the save".into()),
        }
    }

    fn fixed(&self, path: &str, out: &mut Vec<(String, u64)>) {
        if let Some(x) = self {
            x.fixed(path, out);
        }
    }
}

impl<T: Snapshot> Snapshot for Vec<T> {
    type Ref<'a>
        = Vec<T::Ref<'a>>
    where
        T: 'a;
    type Owned = Vec<T::Owned>;

    fn capture(&self) -> Self::Ref<'_> {
        self.iter().map(T::capture).collect()
    }

    fn restore(&mut self, saved: Self::Owned) -> Result<(), String> {
        if self.len() != saved.len() {
            return Err(format!("{} in the save, {} here", saved.len(), self.len()));
        }
        for (i, (x, s)) in self.iter_mut().zip(saved).enumerate() {
            x.restore(s).map_err(|e| format!("[{i}] {e}"))?;
        }
        Ok(())
    }

    fn fixed(&self, path: &str, out: &mut Vec<(String, u64)>) {
        for (i, x) in self.iter().enumerate() {
            x.fixed(&format!("{path}[{i}]"), out);
        }
    }
}

/// FNV-1a (64 bit) of what is written to it.
struct Fnv(u64);

impl Write for Fnv {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        for b in s.bytes() {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
        Ok(())
    }
}

/// Hash of the `Debug` text of a value (the text of a float gives its value back exactly).
pub fn debug_hash(value: &impl Debug) -> u64 {
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    // Writing to `Fnv` cannot fail; a `Debug` that fails ends the text early.
    let _ = write!(h, "{value:?}");
    h.0
}

/// Implements [`Snapshot`](crate::snapshot::Snapshot) for a struct from the list of its fields
/// (see the [module](crate::snapshot)). Call it in the module of the struct when the fields are
/// private; the calling crate needs `serde` with `derive`. Empty groups may be left out, the
/// order of the groups is fixed. Attributes of a field go to the struct that is read back:
/// `#[serde(default)]` lets a new field load from a save made before the field existed.
///
/// ```
/// struct Tank { level_mm: f64, curve: Vec<(f64, f64)> }
/// upstream_sim::snapshot! { Tank {
///     saved { level_mm: f64 }
///     fixed { curve }
/// } }
/// ```
#[macro_export]
macro_rules! snapshot {
    ($t:ident {
        $(saved { $($(#[$sm:meta])* $s:ident : $st:ty),* $(,)? })?
        $(nested { $($(#[$nm:meta])* $n:ident : $nt:ty),* $(,)? })?
        $(optional { $($o:ident : $ot:ty),* $(,)? })?
        $(fixed { $($f:ident),* $(,)? })?
        $(runtime { $($r:ident),* $(,)? })?
    }) => {
        const _: () = {
            #[derive(::serde::Serialize)]
            pub struct Ref<'a> {
                $($($s: &'a $st,)*)?
                $($($n: <$nt as $crate::snapshot::Snapshot>::Ref<'a>,)*)?
                $($(
                    #[serde(skip_serializing_if = "Option::is_none")]
                    $o: Option<<$ot as $crate::snapshot::Snapshot>::Ref<'a>>,
                )*)?
            }

            #[derive(::serde::Deserialize)]
            pub struct Owned {
                $($($(#[$sm])* $s: $st,)*)?
                $($($(#[$nm])* $n: <$nt as $crate::snapshot::Snapshot>::Owned,)*)?
                $($(
                    #[serde(default = "Option::default")]
                    $o: Option<<$ot as $crate::snapshot::Snapshot>::Owned>,
                )*)?
            }

            impl $crate::snapshot::Snapshot for $t {
                type Ref<'a> = Ref<'a>;
                type Owned = Owned;

                fn capture(&self) -> Ref<'_> {
                    // Without `..`: a new field must be put into a group.
                    let Self {
                        $($($s,)*)?
                        $($($n,)*)?
                        $($($o,)*)?
                        $($($f: _,)*)?
                        $($($r: _,)*)?
                    } = self;
                    Ref {
                        $($($s,)*)?
                        $($($n: $crate::snapshot::Snapshot::capture($n),)*)?
                        $($($o: $crate::snapshot::Snapshot::capture($o),)*)?
                    }
                }

                fn restore(&mut self, saved: Owned) -> Result<(), String> {
                    $($(
                        $crate::snapshot::Snapshot::restore(&mut self.$n, saved.$n)
                            .map_err(|e| format!("{}: {e}", stringify!($n)))?;
                    )*)?
                    $($(
                        if let (Some(part), Some(s)) = (self.$o.as_mut(), saved.$o) {
                            $crate::snapshot::Snapshot::restore(part, s)
                                .map_err(|e| format!("{}: {e}", stringify!($o)))?;
                        }
                    )*)?
                    $($(self.$s = saved.$s;)*)?
                    Ok(())
                }

                #[allow(unused_variables)]
                fn fixed(&self, path: &str, out: &mut Vec<(String, u64)>) {
                    $($(
                        out.push((
                            format!("{path}.{}", stringify!($f)),
                            $crate::snapshot::debug_hash(&self.$f),
                        ));
                    )*)?
                    $($(
                        $crate::snapshot::Snapshot::fixed(
                            &self.$n,
                            &format!("{path}.{}", stringify!($n)),
                            out,
                        );
                    )*)?
                    $($(
                        $crate::snapshot::Snapshot::fixed(
                            &self.$o,
                            &format!("{path}.{}", stringify!($o)),
                            out,
                        );
                    )*)?
                }
            }
        };
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct Inner {
        level: f64,
        table: Vec<f64>,
    }
    crate::snapshot! { Inner { saved { level: f64 } fixed { table } } }

    struct Outer {
        day: u32,
        parts: Vec<Option<Inner>>,
        cache: Option<u8>,
    }
    crate::snapshot! { Outer {
        saved { day: u32 }
        nested { parts: Vec<Option<Inner>> }
        runtime { cache }
    } }

    fn outer(day: u32, level: f64, table: f64) -> Outer {
        Outer {
            day,
            parts: vec![
                None,
                Some(Inner {
                    level,
                    table: vec![table],
                }),
            ],
            cache: Some(1),
        }
    }

    fn pack(x: &impl Serialize) -> Vec<u8> {
        rmp_serde::to_vec_named(x).unwrap()
    }

    #[test]
    fn restores_the_state_and_keeps_the_static_data() {
        let bytes = pack(&outer(5, f64::NAN, 1.0).capture());
        let mut target = outer(0, 0.0, 2.0);
        target
            .restore(rmp_serde::from_slice(&bytes).unwrap())
            .unwrap();
        assert_eq!(target.day, 5);
        let inner = target.parts[1].as_ref().unwrap();
        assert_eq!(inner.level.to_bits(), f64::NAN.to_bits());
        assert_eq!(inner.table, vec![2.0]);
        assert_eq!(target.cache, Some(1));
    }

    #[test]
    fn a_new_field_with_a_default_loads_an_older_save() {
        struct Old {
            day: u32,
        }
        crate::snapshot! { Old { saved { day: u32 } } }
        struct New {
            day: u32,
            mode: Vec<u8>,
        }
        crate::snapshot! { New { saved { day: u32, #[serde(default)] mode: Vec<u8> } } }
        let bytes = pack(&Old { day: 7 }.capture());
        let mut new = New {
            day: 0,
            mode: vec![1],
        };
        new.restore(rmp_serde::from_slice(&bytes).unwrap()).unwrap();
        assert_eq!((new.day, new.mode), (7, vec![]));
    }

    #[test]
    fn an_optional_part_leaves_no_trace_while_it_is_off() {
        struct Plain {
            day: u32,
        }
        crate::snapshot! { Plain { saved { day: u32 } } }
        struct Switched {
            day: u32,
            part: Option<Inner>,
        }
        crate::snapshot! { Switched { saved { day: u32 } optional { part: Inner } } }
        let inner = |level: f64| {
            Some(Inner {
                level,
                table: vec![2.0],
            })
        };
        let off = Switched { day: 3, part: None };
        let on = Switched {
            day: 4,
            part: inner(1.5),
        };
        assert_eq!(pack(&off.capture()), pack(&Plain { day: 3 }.capture()));
        let read = |x: &Switched, to: &mut Switched| {
            to.restore(rmp_serde::from_slice(&pack(&x.capture())).unwrap())
                .unwrap();
        };
        let mut fresh = Switched {
            day: 0,
            part: inner(9.0),
        };
        read(&off, &mut fresh);
        assert_eq!((fresh.day, fresh.part.as_ref().unwrap().level), (3, 9.0));
        read(&on, &mut fresh);
        assert_eq!(fresh.part.as_ref().unwrap().level, 1.5);
        let mut without = Switched { day: 0, part: None };
        read(&on, &mut without);
        assert!(without.day == 4 && without.part.is_none());
    }

    #[test]
    fn a_save_of_another_structure_is_refused_with_its_path() {
        let mut other = outer(5, 1.0, 1.0);
        other.parts.swap(0, 1);
        let bytes = pack(&other.capture());
        let e = outer(0, 0.0, 2.0)
            .restore(rmp_serde::from_slice(&bytes).unwrap())
            .unwrap_err();
        assert_eq!(e, "parts: [0] only in the save");
    }

    #[test]
    fn the_hash_of_static_data_ignores_state() {
        let hash = |o: &Outer| {
            let mut v = Vec::new();
            o.fixed("o", &mut v);
            v
        };
        assert_eq!(hash(&outer(1, 1.0, 3.0)), hash(&outer(2, 5.0, 3.0)));
        assert_ne!(hash(&outer(1, 1.0, 3.0)), hash(&outer(1, 1.0, 4.0)));
        assert_eq!(hash(&outer(1, 1.0, 3.0))[0].0, "o.parts[1].table");
    }
}
