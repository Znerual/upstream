//! GDScript access to the licence key (`UpstreamLicence`, `frontend/scripts/licence.gd`).

use godot::prelude::*;

use crate::licence;

/// The licence key of the running game.
#[derive(GodotClass)]
#[class(base=RefCounted, init)]
struct UpstreamLicence {
    base: Base<RefCounted>,
}

fn granted(l: &upstream_licence::Licence, today: i64) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("ok", true);
    d.set("id", l.id.as_str());
    d.set("name", l.name.as_str());
    d.set("issued", l.issued.as_str());
    d.set("expires", l.expires.as_str());
    let last = upstream_licence::date_to_days(&l.expires).unwrap_or(today);
    d.set("days_left", last - today);
    d
}

#[godot_api]
impl UpstreamLicence {
    /// Whether this library loads a package only with a licence key (a release build).
    #[func]
    fn required(&self) -> bool {
        licence::required()
    }

    /// Checks the key `text` and keeps it when valid. Returns `ok`; with it `id`, `name`, `issued`
    /// and `expires` (YYYY-MM-DD) and `days_left` (0 on the last day); without it `problem`
    /// (`malformed`, `signature`, `revoked`, `expired`, `machine`) and for `expired` the day `expires`.
    #[func]
    fn activate(&self, text: GString) -> VarDictionary {
        let today = upstream_licence::today();
        match licence::activate(&text.to_string(), today) {
            Ok(l) => granted(&l, today),
            Err(problem) => {
                let mut d = VarDictionary::new();
                d.set("ok", false);
                d.set("problem", problem.code());
                if let upstream_licence::Problem::Expired { expires } = &problem {
                    d.set("expires", expires.as_str());
                }
                d
            }
        }
    }

    /// The accepted licence as `activate` returns it, or an empty dictionary.
    #[func]
    fn current(&self) -> VarDictionary {
        match licence::current() {
            Some(l) => granted(&l, upstream_licence::today()),
            None => VarDictionary::new(),
        }
    }
}
