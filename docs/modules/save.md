# Saved campaigns

A campaign runs from 1950 to 2100 in seasons, and a season of the country takes seconds, so a campaign is saved as a
snapshot of its state, not as a list of decisions to play again. A loaded campaign goes on bit for bit as the one that
was saved (section 5).

Code:

| Path | Content |
|---|---|
| `sim/upstream-sim/src/snapshot.rs` | Trait `Snapshot` and macro `snapshot!`: which fields of a model are state and which are static data. Knows no file format and no engine |
| `sim/upstream-godot/src/save.rs` | The file: header, state, checksum, atomic write, checks before a load |
| `sim/upstream-godot/src/save_api.rs` | GDScript face (`UpstreamActions.save_campaign`, `save_result`, `save_header`, `check_save`, `start_load_save`, `loaded_save`, `unload`) |
| `Campaign::resume_run` (`actions/run.rs`), `Campaign::load_from` (`actions.rs`), `Game::unspun` (`game.rs`) | Build the campaign of a save from the package without simulating, then put the state in |
| `sim/upstream-godot/src/bin/save_check.rs` | Compares a loaded campaign in a new process with the uninterrupted one; times and sizes |
| `frontend/scripts/save_store.gd`, `save_list.gd`, `saves.gd`, `start_screen.gd` | Files and kinds of saves, the list, the window with the keys and the automatic save, the start screen |

## 1. What is saved

Static data are read again from the package and the region tables when a save is loaded: units, links, terrain, the weather
record, demand, rules, the trained weather generator. The save holds what the game changes, and with the basin the parameters of its
land columns, because works and laws change them:

- the campaign: country state with its random generator, works, laws, research, the open plan, the last season's
  outcome, the histories behind the charts and windows;
- with the economic model (`docs/modules/economy.md`) its state in the country state: cycle, stocks, firms and random stream.
  `RunSetup::economy` in the header and in the run says whether the campaign has the model. It is written only when it has: a
  save without the entry, such as one made before the model became the default (2026-12-25), goes on without the model and
  has the same bytes as before. A save without the entry that holds a state of the model (made with the model switched on in the region
  table) goes on with it. When the package has no tables any more, the campaign goes on without the model, its factors leave the GDP and a notice
  says so; tables that cannot be read stop the load;
- the basin with all its layers (soil, rivers, lakes and reservoirs, aquifer, karst, snow, glaciers, quality, land cover,
  wetlands, sediment, recharge works, river leakage, hourly step), and the natural reference of the ecology model;
- the climate of the game (world emissions, the three FaIR runs, summits, pledges, the collapse of the Atlantic circulation with
  the days it has changed; a save without it loads with none) and the state of the weather generator.
  Of the weather generated after the record only the last two days are kept, because nothing reads older ones; they come
  back as gaps (NaN);
- mode, objectives, score history, decisions and end of the run (`docs/modules/modes.md`, section 5);
- the player's knowledge, stations and last observation;
- the water ledgers of the last four seasons and the memory of the advisors (`docs/modules/explain.md`);
- the state of the interface: the histories of the charts, the map view, the front pages and views already seen, the trail
  of the page Why, the choices of the water balance and the step of the guided tour.

Not saved: caches, handles of the GPU, and facts derived from the state (`Campaign::publish_facts` computes them again).
The seasons run on the CPU on every machine; a graphics adapter only runs previews (`docs/modules/gpu.md`), so no device
holds state of a campaign. Two things a season changes in the weather of the package come back from the climate after a load
(`Game::restore_weather`): the extra warming and the Atlantic collapse of the sandbox on the record days and, without a land-cover layer, the rise of
CO2. The first preview after a load therefore shows what it showed before the save.

A campaign is saved between two seasons only. The open plan before Next season is part of it.

## 2. No forgotten field

Plain state types derive `serde::Serialize` and `serde::Deserialize`. A type that also holds static data lists every
field once in `snapshot!`:

```rust
upstream_sim::snapshot! { Hydro {
    saved { fleet: Fleet, last: Option<HydroSeason>, ... }
    nested { ... }            // parts that have a snapshot! of their own
    optional { ... }          // Option of such a part behind a switch: while it is None, it is not in the save
    fixed { defaults, rules } // static data, kept from the package
    runtime { ... }           // caches and handles, kept as they are
} }
```

The macro takes the struct apart without `..`: **a new field does not compile until it stands in one of the groups.** A
field put into `fixed` although the game changes it is found by the tests: `Snapshot::fixed` gives a checksum of every
`fixed` field, which must be the same for a new, a played and a loaded campaign (this found the hazard record of the
units and the sinking surface of the glacier bands while the module was written).

`nested` lists are put back by position. Where the game reorders a list, its static data would end at the wrong part: the
bands of two glaciers in one unit change places when one sinks below the other. `Glacier` therefore has a hand-written
`Snapshot` that finds the terrain factor of a band by its content.

A part in `optional` leaves no trace while it is off, so the save has the same bytes as before the part existed. A save without it loads into a
game that has it (the fresh part stays), and a save with it loads into a game that has not (the part is dropped). First user: `docs/modules/avalanche.md`.

### How to add a field

1. **To a type that derives `Serialize` and `Deserialize`** (`CountryState`, the layers of the basin, ...): add the field. Its
   type needs the same two derives. Give it `#[serde(default)]` (or `#[serde(default = "function")]`) when saves made before
   the field existed shall still load; without it they are refused with the name of the missing field.
2. **To a type with a `snapshot!` list** (`Campaign`, `Game`, `Basin`, `Landscape`, `ClimateGame`, ...; the list stands at
   the end of the file of the type): add it to `saved` with its type when the game changes it, to `fixed` when it comes
   from the files, to `runtime` when it is a cache. In `saved`, `#[serde(default)] name: Type` works as above. A part that
   mixes both kinds gets a `snapshot!` of its own and goes into `nested`.
3. **State that is set when the campaign starts** (a goal, a scenario, a sandbox option): save it as in 1 or 2. The load builds
   the campaign with default options and the saved value replaces them, so nothing else is needed, unless the option
   changes `fixed` data or the structure of the basin (number of units, a layer switched on). Such an option has to be in
   `SaveHeader` and be passed to `Campaign::resume_run`, as region, seed and the setup of the run (start year, emissions
   path) are.
4. **To the save windows:** add the field to `SaveHeader` and to `header_dict` (`save_api.rs`). Older files give its default.
5. **State of the interface:** add it to `save_state` and `restore_state` of the script (plain data only, no objects) and, for a new
   script, to `interface_state` and `_restore_interface` in `main.gd`.
6. Run `cargo test -p upstream-godot --lib save_tests` and `save_check compare` (section 5).

Raise `save::FORMAT` only when an older save would load but mean something else (a unit changed, a list is
ordered in another way). Older formats are then refused with a clear message.

## 3. File

Ending `.upsave`, little endian: `UPSTRSAV`; format version (u32); length (u32) and header; length (u64) and state; SHA-256 of
everything before. Header and state are MessagePack with field names (crate `rmp-serde`, MIT), which keeps every bit
of a number, NaN included, and lets fields be added; the state is compressed with zstd (crate `zstd`, MIT bindings, library BSD).

The header names the save, the package, its units and links, the date and season, the score, the orders of the open plan,
the computing path, the version and source fingerprint of the library, and fingerprints of the package and of the region tables.
The package fingerprint covers names, sizes and contents of its files (of files over 4 MiB three blocks of 256 KiB), not
modification times, `manifest.json` or `cache/`.

The file is written completely under a temporary name beside the target, synchronised to the disk and then renamed.

## 4. Checks before a load

| Case | Result |
|---|---|
| Not a save, cut short, changed (checksum), another format version | Refused with the reason |
| State that lacks a field without a default (another version of the game) | Refused, names the field |
| Save of another package | The game loads it with that package when it lies beside the present one, else it says that the map is not installed |
| Package with other units, links, layers or a longer weather record | Refused |
| Package exported again, changed region tables, another build of the game | Warning; the player may load anyway |
| Save made before the flood form of 2026-12-29 (`docs/modules/country.md`, "Flood form") | As the row before: warning, and it loads. It goes on with the parameters it was made with, that is without height bands, on the rain and the flood records of the new package |
| Seasons computed on the GPU (possible until 2026-12-15) | Notice after the load; the seasons go on on the CPU |

A save of the package before the flood form was tested on 2026-12-29: written in summer 1952 by a build and with region tables of
2026-12-28, loaded by the new build with the new package. Its outflow over the next eight seasons lies 0.03 to 0.5 % under that of the
same save on the old package. Its flood peaks stay those of the old parameters, while the flood records they are measured
against are the new ones, so a flood is reported too rarely in such a game. The full effect of the form needs a new game.

## 5. Accuracy, size and time

With the economic model the save of Greimpersdorf after 560 seasons has 1.98 instead of 1.71 MB (2026-12-25).

```
cargo run --release -p upstream-godot --bin save_check -- compare data/export/ybbs-opponitz 300 20
```

(a fifth argument `campaign:YEAR`, `scenario:ID` or `sandbox` picks the run)

plays 300 seasons with orders, laws, research and stations, saves with an open plan, plays 20 more, lets a new process load the
file and play the same 20, and compares checksums per season: the daily outflow of every unit, the country state, the
score, the derived facts and the whole state of campaign, game and basin. `UPSTREAM_COMPUTE=cpu|gpu` sets the
path of the previews (until 2026-12-15 also of the seasons), `UPSTREAM_DEV_KEEP_OFFICE=1` keeps a campaign with odd orders in office, `UPSTREAM_SAVE_DUMP=DIR` writes both final states
for a comparison by hand.

Results of 2026-12-15 (`docs/validation.md`; machine under heavy load, `UPSTREAM_DEV_KEEP_OFFICE=1`):

| Package | Path | Seasons before + after the save | Result | File (before compression) | State taken | Written | Loaded |
|---|---|---|---|---|---|---|---|
| Opponitz, 23 units | CPU | 12 + 8 | identical | 0.26 MB (1.1 MB) | 0.001 s | 0.013 s | 0.29 s |
| Opponitz | CPU | 301 + 20, generated weather | identical | 0.60 MB (2.6 MB) | 0.014 s | 0.05 s | 0.05 s |
| Opponitz | GPU | 12 + 8 | identical | 0.25 MB (1.1 MB) | 0.001 s | 0.025 s | 1.9 s |
| Opponitz | GPU | 302 + 20, generated weather | identical | 0.61 MB (2.6 MB) | 0.002 s | 0.026 s | 0.88 s |
| Greimpersdorf, 38 units | CPU | 40 + 12 | identical | 0.46 MB (2.0 MB) | 0.002 s | 0.039 s | 0.12 s |
| Greimpersdorf | CPU | 303 + 12, generated weather | identical | 0.96 MB (3.8 MB) | 0.015 s | 0.086 s | 0.33 s |
| Greimpersdorf | GPU | 300 + 12, generated weather | identical | 0.95 MB (3.8 MB) | 0.011 s | 0.084 s | 1.8 s |
| Austria, 1,216 units | CPU | 8 + 4 | identical | 17.5 MB (63 MB) | 0.61 s | 2.1 s | 4.8 s |
| Austria | GPU | 20 + 4 | identical | 18.0 MB (65 MB) | 0.08 s | 0.47 s | 14.8 s |

"Identical" covers every bit of the checksums above, on the GPU path too: the tolerance is zero. The time to load
includes reading the package. Neither the spin-up nor the flood record is computed again, because the save holds the
results of both. The rows "GPU" are from the time when the seasons could run on the GPU; since then a campaign has the
same bits with and without an adapter, and a save goes on identically on another machine.

## 6. In the game

- **Start screen** (interactive games): Continue (the newest save that can be loaded and has not ended), New game (campaign,
  scenario or sandbox), Load a campaign.
- **Save and load** (top bar, Menu): save under a name, overwrite or delete after a question, load. A name that is taken asks first.
- **F5** quick save (one per map and mode), **F9** quick load (asks, because the running campaign is dropped), **Esc** closes the window.
- **Automatic save** when a new year begins, three files per map and mode in rotation, so that a
  scenario or the sandbox does not replace the saves of the campaign. Automated runs do not write any
  (`UPSTREAM_AUTOSAVE=1` switches it on).
- The files lie in `user://saves` (Linux: `~/.local/share/godot/app_userdata/<project>/saves`).

Saving takes the state on the main thread and compresses and writes it on another. Loading drops the running campaign,
starts the scene again and builds the game behind the loading screen.

Environment for automated runs: `UPSTREAM_LOAD=PATH|latest`, `UPSTREAM_SAVES=DIR`, `UPSTREAM_START=1|0`,
`UPSTREAM_PANEL=save|load|quick_load`.

## 7. Limits

- A save holds its messages in English and shows them in the language of the interface (`docs/modules/language.md`). The
  name of a save stays as it was typed.
- A landscape package without water demand has no campaign and no saves.
- Development settings of the environment (`UPSTREAM_DEV_*`, `UPSTREAM_CLIMATE_WEIGHT`, `UPSTREAM_BASELINE`) are not read again
  for a loaded campaign where they only set the start; `UPSTREAM_DEV_KEEP_OFFICE` acts while it is set.
- A save made before the rule tables changed goes on with the new rules; the warning says so.
