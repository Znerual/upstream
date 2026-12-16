//! GDScript face of the translation ([`crate::language`]): a Godot `Translation`, so that every control
//! asks it for its text. `frontend/scripts/language.gd` fills it from the catalogues and registers it.

use std::cell::RefCell;

use godot::{
    classes::{ITranslation, Translation},
    prelude::*,
};

use crate::language::Catalogue;

#[derive(GodotClass)]
#[class(base=Translation, init)]
struct UpstreamLanguage {
    catalogue: RefCell<Catalogue>,
    base: Base<Translation>,
}

#[godot_api]
impl ITranslation for UpstreamLanguage {
    fn get_message(&self, src_message: StringName, _context: StringName) -> StringName {
        StringName::from(&self.catalogue.borrow().translate(&src_message.to_string()))
    }
}

#[godot_api]
impl UpstreamLanguage {
    /// Adds the messages `sources` with their translations; returns the faults of the entries.
    #[func]
    fn add_messages(
        &mut self,
        sources: PackedStringArray,
        targets: PackedStringArray,
    ) -> PackedStringArray {
        let catalogue = self.catalogue.get_mut();
        let mut faults = PackedStringArray::new();
        for (source, target) in sources.as_slice().iter().zip(targets.as_slice()) {
            if let Err(fault) = catalogue.add(&source.to_string(), &target.to_string()) {
                faults.push(&GString::from(&fault));
            }
        }
        catalogue.finish();
        faults
    }

    /// Proper names (towns, rivers), which are the same in every language.
    #[func]
    fn add_names(&mut self, names: PackedStringArray) {
        let names: Vec<String> = names.as_slice().iter().map(GString::to_string).collect();
        self.catalogue
            .get_mut()
            .add_names(names.iter().map(String::as_str));
    }

    /// `text` in the language, for text that no control shows (drawn charts, maps).
    #[func]
    fn text(&self, text: GString) -> GString {
        GString::from(&self.catalogue.borrow().translate(&text.to_string()))
    }

    /// Texts asked for since the last call that were not translated in full, each with what came out.
    #[func]
    fn take_misses(&self) -> PackedStringArray {
        self.catalogue
            .borrow()
            .take_misses()
            .iter()
            .map(|(source, out)| GString::from(&format!("{source}  =>  {out}")))
            .collect()
    }

    #[func]
    fn message_count(&self) -> i64 {
        self.catalogue.borrow().len() as i64
    }
}
