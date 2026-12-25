# 2026-12-25: German screens without English gaps

The translation is in `docs/modules/language.md`. Only display changed: no rule, no number and no save.

**How the gaps were found.** (1) The Austrian package with the economic model, the share market and the news on, played in German for 120 seasons each: the scenario dev-late from 2012 (seed 1) and the campaign from 1950 (seed 2). Every season report and front page was read, and every view, window, tool and Why page every 30 seasons. (2) A test that writes the message of every event with every branch and name. (3) A search of the sources for single words in small letters.

| Class of gap | Example on the screen | Cause | What keeps it closed |
|---|---|---|---|
| An insert with a number in a message without its full stop | "Hochwasser in Teilgebiet 713: about a 61-year flood" | One level of nesting too few | `language/tests.rs`, `actions/language_tests.rs` |
| A message that ends with a quotation mark, before "; and 3 more in All messages below." | "Germany signed the treaty ..." | The missing full stop was not tried | the same |
| A text that is read in parts but not as a whole | any of the two above | It stayed English and was not reported as a miss, so no check failed | the miss is recorded (`language.rs`) |
| One of two words in small letters | "Jetzt 89,2 %: behind", "3 orders geplant", "Einwohner (thousands)", "hostile (-60)" | `language.py` took it for a name of the code | `language.py check` |
| A sentence joined from parts | "Now a reserve of ...", "Motion adopted, ...", "blackout" | No entry | `actions/language_tests.rs` |
| Names on the map | "Munich", and "SLOVENIA" after a change of the language in the running game | The town counted as a name; the names were written once at the start | `language_checks.gd` |

**Result.** After the changes both campaigns report no English text; what is listed are proper names of the drawing around the map, already in German. With the old depth of nesting the two new tests fail with 186 and 55 texts.

**Limits.** See "Limits" in `docs/modules/language.md`: single small words from a `match` or a list, and rare messages that are no events. The German text was not proofread by a person.
