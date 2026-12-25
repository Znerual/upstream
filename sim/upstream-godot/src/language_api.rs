//! GDScript face of the translation ([`upstream_language`]): a Godot `Translation`, so that every control
//! asks it for its text. `frontend/scripts/language.gd` fills it from the catalogues and registers it.

use std::cell::RefCell;

use godot::{
    classes::{ITranslation, Translation},
    prelude::*,
};

use upstream_language::Catalogue;

#[derive(GodotClass)]
#[class(base=Translation, init)]
struct UpstreamLanguage {
    catalogue: RefCell<Catalogue>,
    base: Base<Translation>,
}

#[godot_api]
impl ITranslation for UpstreamLanguage {
    fn get_message(&self, src_message: StringName, context: StringName) -> StringName {
        let catalogue = self.catalogue.borrow();
        let text = src_message.to_string();
        let special = if context.is_empty() {
            None
        } else {
            catalogue.in_context(&context.to_string(), &text)
        };
        StringName::from(&special.unwrap_or_else(|| catalogue.translate(&text)))
    }
}

impl Drop for UpstreamLanguage {
    /// A tool for translators: the texts of the run without an entry go to the file UPSTREAM_LANG_MISSES.
    fn drop(&mut self) {
        let Some(path) = std::env::var_os("UPSTREAM_LANG_MISSES") else {
            return;
        };
        let lines: String = self
            .catalogue
            .borrow()
            .take_misses()
            .iter()
            .map(|(source, out)| format!("{source}  =>  {out}\n"))
            .collect();
        if let Err(e) = std::fs::write(&path, lines) {
            eprintln!("UPSTREAM_LANG_MISSES: {e}");
        }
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
