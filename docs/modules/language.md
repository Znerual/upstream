# Language

The game is played in English or German. English is the language of the sources; German comes from catalogues that a
translator edits without touching code.

| Path | Content |
|---|---|
| `frontend/lang/de/scripts.po` | Text of the scripts (`frontend/scripts`) and the news captions |
| `frontend/lang/de/rules.po` | Text of the region tables (`regions/`) |
| `frontend/lang/de/simulation.po` | Text that the Rust code puts together |
| `frontend/lang/de/patterns.po` | Written by hand: texts that the code joins from parts, and words with another meaning in one place |
| `frontend/lang/not-text.txt` | Strings that the search of `language.py` finds and no player reads |
| `frontend/lang/english.txt` | Texts on the screen that stay English (names, paths), as patterns |
| `docs/glossary-de.md` | One German term per thing. Change it first |
| `sim/upstream-godot/src/language.rs` | The catalogue and the matching, with tests |
| `sim/upstream-godot/src/language_api.rs` | `UpstreamLanguage`, a Godot `Translation` |
| `frontend/scripts/language.gd` | Which language, loading of the catalogues, the choice on the start screen and in About |
| `frontend/tools/language.py` | Finds the text in the sources and compares it with the catalogues |
| `frontend/scripts/language_checks.gd` | Walks the running game in German |

## 1. How it works

Scripts, tables and the simulation write finished English sentences. Godot asks the translation for every text a
control shows, and `UpstreamLanguage` reads the finished sentence back against the entries: `"{} of {} units measured"`
fits "3 of 23 units measured", and the inserts 3 and 23 go into the German sentence. An insert that is text ("Rain gauge")
is translated in turn. Of several readings the one that leaves the fewest letters untranslated is taken. Lists, paragraphs,
sentences and brackets are also read part by part.

This has four consequences:

- A label needs no change. Write English; the entry does the rest.
- The state of the game never contains German. A save is the same file in both languages, and old messages in a save
  appear in the language that is chosen now.
- The language changes at once in a running game: controls ask again when the locale changes.
- Checks that compare texts (`smoke.gd`, `theme_checks.gd`) see the English text in either language.

Only text that no control shows goes through `Language.text(...)`: `draw_string`, text that is measured, and the
start value of a text field.

Numbers get the decimal comma and the point between thousands, dates such as 1950-03-01 become 1.3.1950, quotation
marks become „ “. Units stay. Places and rivers are registered as names (`Language.add_names`).

## 2. Which language

In this order: `UPSTREAM_LANG=de|en`; English in an automated run; the choice of the player (`user://settings.cfg`,
section `interface`, key `language`); the language of the system if it has a catalogue; English.

## 3. To add a text

1. Write it in English in the script, the table or the Rust code. Prefer one whole sentence with placeholders over parts
   that are joined: a translation needs another order of words.
2. `uv run -q --no-project python frontend/tools/language.py update` adds the missing entries with an empty `msgstr`;
   `... todo` lists them.
3. Fill in the German text after `docs/glossary-de.md`.
4. `frontend/check.sh` (steps `language_files` and `language`) fails while an entry is missing or a text on the screen
   stays English.

The source text keeps its own placeholders (`%d`, `%.1f`, `{}`, `{:.1}`, `{name}`). The German text names them by position:

| In `msgstr` | Meaning |
|---|---|
| `{1}`, `{2}` | The first, second placeholder of the source, in any order |
| `{1#}` | As `{1}`, and the entry fits only if it is a number |
| `{1\|Ort\|Orte}` | The first text if placeholder 1 is the number 1, else the second |
| `{1\|won=gewonnen\|lost=verloren\|=offen}` | By the English insert; the last is for all others. Without it, all others show the translated insert: `{1\|Switzerland=der Schweiz}` gives "der Schweiz", "Italien" |

A source that puts an "s" behind a word with `%s` keeps that placeholder; leave it out of the German text.

A text that the code joins from parts has no source of its own. Add what appears on the screen to `patterns.po`
(`"%s and %d more units"`). A word with another meaning in one place gets a context: the entry `ecology:High` ("Sehr gut")
is used by labels with `translation_context = "ecology"` and leaves "High" ("Hoch") alone.

To see the game in German: `UPSTREAM_LANG=de frontend/tools/design_shots.sh OUT_DIR`. It writes the texts without an entry
to `NAME.misses` beside each picture; `UPSTREAM_LANG_MISSES=FILE` does this for any run.

## 4. To add a language

Add it to `LANGUAGES` in `language.gd`, copy the folder `frontend/lang/de`, translate. The form of numbers, dates and quotation marks is
German in `language.rs` (`german_numbers`) and needs a switch for a language with other rules.

## 5. Checks

- `language.py check` (step `language_files`): every text in the sources has an entry, no entry is empty, its
  placeholders exist. A word in small letters counts as text when it is one of two answers (`"met" if done else "missed"`,
  `if done { "met" } else { "missed" }`) or the value of a variable called `word`, `text`, `line` or `label`; names of the
  code among such words stand in `not-text.txt`.
- `actions/language_tests.rs` (Rust): the message of every event, with every branch of its sentence and every law, camp, group,
  neighbour and treaty, in the three forms of the season report: whole, without its full stop, and before "; and 12 more in
  All messages below.". A new event does not compile there until it has a sample. Also every objective of a scenario with every
  word for its state, and the motions in the record of a run.
- `language/tests.rs` (Rust): every sentence of the catalogues with inserts, in the same three forms.
- `language_checks.gd` (step `language`): opens every view, window and report in German. It fails on a text that was not
  translated in full, on a cut-off text, on a text wider than its panel and on a scroll bar from side to side.
  At the end it changes the running game to English and back, the names on the map too.
- The smoke test runs once more in German (step `smoke_de`).

## 6. Limits

- English stays: faults of files and tables (for whoever makes a package), the sources and references of news and
  figures, the names of graphics cards, and names that a player gave to a save.
- The walk covers the states it opens. A rare message that is no event (works, plants, sites) is covered by `language.py` and by
  the test of the sentences, which know its sentence but not every word that the code puts into it.
- A single word in small letters that a `match` or a list of the code gives to a sentence is not found by `language.py`: there it
  looks like a name of the code. Write such a word as a whole sentence, or add its entry by hand.
- An order that the rules refuse only when the season is resolved names the law by its id, in English too
  ("Not done: enact tariff: ..."). The windows refuse such an order before.
- German nouns in an insert keep the nominative and take no article; only countries with an article have a choice. An entry must
  be worded so that this is right ("Versprechen an {1}").
- The German text was written by a language model. No person has proofread it yet.
