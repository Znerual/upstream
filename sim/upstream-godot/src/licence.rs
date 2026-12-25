//! The licence key of the running game (`docs/modules/licence.md`, crate `upstream-licence`).
//!
//! A library built with the feature `licence-required` (every release, `scripts/release.sh`) loads
//! a package only after a valid key was given to [`activate`]: [`gate`] stands in front of every
//! load (`load_thread.rs`). A library built without the feature (the checkout, the checks) needs
//! no key. The accepted licence is the one global state of this crate: it belongs to the process,
//! not to a game.

use std::sync::Mutex;

use upstream_licence::{Licence, Problem};

static GRANT: Mutex<Option<Licence>> = Mutex::new(None);

/// Whether this library loads a package only with a licence key.
pub fn required() -> bool {
    cfg!(feature = "licence-required")
}

/// Checks the key `text` on the day `today` (days since 1970-01-01) and keeps the licence when it
/// is valid; a refused key leaves an earlier licence in place.
pub fn activate(text: &str, today: i64) -> Result<Licence, Problem> {
    let licence = upstream_licence::verify(text, today)?;
    *GRANT.lock().unwrap_or_else(|e| e.into_inner()) = Some(licence.clone());
    Ok(licence)
}

/// The licence accepted by [`activate`].
pub fn current() -> Option<Licence> {
    GRANT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// `Ok` when a package may be loaded: always without the feature, else with a licence whose last
/// day has not passed on `today`.
pub fn gate(today: i64) -> Result<(), String> {
    gate_for(required(), current().as_ref(), today)
}

fn gate_for(required: bool, licence: Option<&Licence>, today: i64) -> Result<(), String> {
    if !required {
        return Ok(());
    }
    let licence = licence.ok_or("no licence key was accepted")?;
    match upstream_licence::date_to_days(&licence.expires) {
        Some(last) if today <= last => Ok(()),
        _ => Err(format!("the licence key expired on {}", licence.expires)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn licence(expires: &str) -> Licence {
        Licence {
            id: "U-0001".into(),
            name: "Anna Example".into(),
            issued: "2026-12-25".into(),
            expires: expires.into(),
            machine: None,
        }
    }

    #[test]
    fn the_gate_is_open_without_the_feature_and_needs_a_running_licence_with_it() {
        let day = |d| upstream_licence::date_to_days(d).unwrap();
        assert!(gate_for(false, None, day("2027-01-01")).is_ok());
        assert!(gate_for(true, None, day("2027-01-01")).is_err());
        let l = licence("2027-03-25");
        assert!(gate_for(true, Some(&l), day("2027-03-25")).is_ok());
        assert!(gate_for(true, Some(&l), day("2027-03-26")).is_err());
        assert!(gate_for(true, Some(&licence("never")), 0).is_err());
    }

    #[test]
    fn a_refused_key_grants_nothing() {
        assert!(activate("UPSTREAM1.a.b", 0).is_err());
        assert_eq!(current(), None);
    }
}
