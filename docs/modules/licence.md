# Licence keys

A release of the game opens only with a licence key: a text that the owner hands to one person. The key names its holder
and its last day and is signed by the owner; the game checks the signature without a network. This note is about these keys,
not about the legal licence of the game, which `CREDITS.md` treats.

Decided on 2026-12-25: keys are personal (not bound to a machine), checked offline, and last 90 days by default. An activation
server that binds a key to a machine comes later (section 7).

Code:

| Path | Content |
|---|---|
| `sim/upstream-licence/src/lib.rs` | The key: format, signing, checking, dates. Plain Rust, no engine, no sentences for the player |
| `sim/upstream-licence/src/public_keys.txt` | Public keys whose signatures a build accepts |
| `sim/upstream-licence/src/revoked.txt` | Ids of withdrawn keys |
| `sim/upstream-cli/src/licence_cmd.rs` | `upstream-cli licence keygen`, `pubkey`, `issue`, `show` |
| `sim/upstream-godot/src/licence.rs` | The accepted licence of the process and the gate in front of every load |
| `sim/upstream-godot/src/licence_api.rs` | GDScript face `UpstreamLicence` (`required`, `activate`, `current`) |
| `frontend/scripts/licence.gd` | Where the key is stored and looked for; the sentences for a refused key |
| `frontend/scripts/licence_screen.gd` | The screen that asks for the key |
| `frontend/scripts/licence_checks.gd` | Check of the front end (step `licence` of `frontend/check.sh`) |
| `scripts/release.sh`, `scripts/release_test.sh`, `scripts/licence_required.gd` | A release asks for a key; the test starts it without and with one |

## 1. The key

```text
UPSTREAM1.<payload>.<signature>
```

`payload` is the JSON of the licence, `signature` the Ed25519 signature (RFC 8032) over the bytes `upstream-licence-v1\n`
followed by the payload; both are base64 with the URL alphabet and without padding (RFC 4648, section 5). A key is about
240 characters long. White space inside it is ignored, so a key that an e-mail wrapped still works.

| Field | Content |
|---|---|
| `id` | Number of the key in the ledger (`U-0001`); the handle to withdraw it |
| `name` | The holder, shown in the game |
| `issued` | Day of issue, `YYYY-MM-DD` (UTC) |
| `expires` | Last day the key is accepted (UTC) |
| `machine` | Reserved for the activation server (section 7); absent in the keys of today |

The game holds only public keys, so it can check a key and cannot make one. The signature is checked first, and only a
signed payload is read. A key is refused as `malformed` (not a key), `signature` (changed, or of another issuer),
`revoked` (its id is in `revoked.txt`), `expired` (the last day has passed by the system clock) or `machine` (bound to a
machine, which this version cannot check). The sentences for the player are in `licence.gd`.

## 2. To make keys

The private key and the ledger live outside the repository, in `~/.config/upstream/` (`$XDG_CONFIG_HOME/upstream/`):

| File | Content |
|---|---|
| `licence-signing.key` | The private key, 64 hexadecimal digits, readable by the owner only. Keep a backup in the password safe. Whoever has it can make keys; never commit or send it |
| `licences.tsv` | The ledger: id, name, day of issue, last day of every key made, one line each |

```sh
cargo run --release -p upstream-cli -- licence issue --name "Anna Example"            # 90 days, prints the key
cargo run --release -p upstream-cli -- licence issue --name "Anna Example" --days 30 --out anna.key
cargo run --release -p upstream-cli -- licence show anna.key                          # checks a key
```

`issue` writes the ledger line before it prints the key, counts the id on from the highest in the ledger, and counts the
day of issue as the first of the days. Send the key as text or as a file.

The key pair was made once with `licence keygen`, which never replaces an existing private key: a new pair would lock out
every key issued so far in the next build. `licence pubkey` prints the public key of the private one; it is the line in
`public_keys.txt`. To change the pair, add the new public key as a second line; keys of both are then accepted, and the
old line can go when the last of its keys has expired.

## 3. To withdraw a key

Add its id to `sim/upstream-licence/src/revoked.txt` and build the next release. Copies of older releases still accept the
key until its last day: without a server nothing reaches them (section 6).

## 4. In the game

A library built with the Cargo feature `licence-required` of `upstream-godot` needs a key; `scripts/release.sh` sets it
for every release and refuses to pack a library without it. A checkout builds without the feature, so development, the
checks and the agents need no key. `release.sh` puts the checkout's own library back into `frontend/bin/` when it ends.

At the start `main.gd` asks `Licence.required()`. If so, it tries the stored keys in this order and takes the first valid one:

1. the file named by `UPSTREAM_LICENCE_FILE`,
2. `user://licence.key` (on Linux `~/.local/share/godot/app_userdata/Upstream/licence.key`),
3. `licence.key` next to the executable.

Without a valid one the licence screen asks for the key, says why a key is refused, and writes an accepted key to
`user://licence.key`. The start screen and the About window then show "Licensed to NAME until DAY".

The check that counts is in Rust, not in the scripts: every load of a package (`load_thread::load`) and of the map
(`UpstreamTerrain.load`) first passes `licence::gate`, which wants an accepted licence whose last day has not passed. A
changed script that skips the licence screen therefore loads nothing. With `UPSTREAM_SCREENSHOT` and no valid key the game
prints `upstream: no valid licence key`, saves the picture of the licence screen and quits.

## 5. Checks

- `cargo test -p upstream-licence`: the public key of RFC 8032 test 1, base64 against RFC 4648, dates, a key accepted
  until its last day, a changed payload, another issuer, a build without public keys, withdrawn and machine-bound keys,
  and that every line of the two list files parses.
- `cargo test -p upstream-cli licence`: ids, names, and that `issue` writes a key its public key accepts and a ledger line.
- `cargo test -p upstream-godot licence` (also with `--features licence-required`): the gate.
- `frontend/check.sh`, step `licence` (not in its fast tier): every refusal has a sentence, a text that is no key is refused
  and not stored, the screen says why and stays. The step has a `user://` folder of its own, as every step, so a key of the
  player is neither read nor changed. `language.py check` (step `language_files`) covers the German text of the screen.
- `scripts/release_test.sh ARCHIVE`: the release stops at the licence screen without a key and plays two seasons with
  one (a key for one day made with the signing key of the machine, not written to the ledger).

`scripts/gate.sh` builds without the feature `licence-required` in every tier, so no gate, check or campaign asks for a key, and
the save identity compares the game without the licence with main. The two release scripts are not part of the gate.

## 6. Limits

- A holder can pass the key on, and it then works on any machine. The key carries the holder's name, the game shows it,
  and the ledger says who got which id; a key that turns up elsewhere is withdrawn in the next release.
- The last day is read from the system clock. A clock set back stretches a key.
- The check is in the shipped library. Someone who changes the binary can remove it; no check on the player's machine
  prevents that. The aim is to stop casual copying and to make a leak traceable.
- A withdrawn key keeps working in releases made before it was withdrawn.

## 7. Later: an activation server

The format is ready for a server that hands out keys bound to one machine: the server gets a key pair of its own (a second
line in `public_keys.txt`), the game sends the personal key and a machine code once, and the server answers with a key of
the same format whose `machine` field holds that code and whose last day is near, to be renewed while the personal key is
valid and not withdrawn. The game then compares `machine` with its own code. The version of today issues no such key and
refuses one, so that a build without the comparison never accepts a bound key on a foreign machine. Open for that step:
the machine code (what it is made of on Linux and Windows), how many machines a key may have, and the personal data the
server stores.
