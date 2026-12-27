//! Licence keys of the game (`docs/modules/licence.md`).
//!
//! A licence key is a text that the owner of the game hands to one person:
//!
//! ```text
//! UPSTREAM1.<payload>.<signature>
//! ```
//!
//! `payload` is the JSON of a [`Licence`] (id, name of the holder, day of issue, last day) and
//! `signature` the Ed25519 signature (RFC 8032) over [`DOMAIN`] followed by the payload bytes;
//! both are written in base64 with the URL alphabet and without padding (RFC 4648, section 5).
//! The game holds only public keys (`src/public_keys.txt`), so it can check a key and cannot make
//! one. The check needs no network.
//!
//! What this does and does not do: it stops a copy of the game from running without a key, and
//! a key names its holder, so a key that is passed on can be traced and withdrawn in the next
//! build (`src/revoked.txt`). It does not stop a holder from passing the key on, a changed system
//! clock from stretching the last day, or a changed binary from skipping the check.
//!
//! The crate returns no sentences for the player: a refusal is a [`Problem`] with a short code,
//! and the front end writes the words.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};

/// First part of every key; the digit is the version of the format.
pub const PREFIX: &str = "UPSTREAM1";

/// Signed in front of the payload, so that a signature of this key pair over other data is never
/// a licence.
pub const DOMAIN: &[u8] = b"upstream-licence-v1\n";

/// What a licence key states.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Licence {
    /// Number of the key in the ledger of the issuer (`U-0001`); the handle to withdraw it.
    pub id: String,
    /// The person the key was made for, as shown in the game.
    pub name: String,
    /// Day of issue, `YYYY-MM-DD` (UTC).
    pub issued: String,
    /// Last day the key is accepted, `YYYY-MM-DD` (UTC).
    pub expires: String,
    /// Reserved for keys bound to one machine by a later activation server. This version issues
    /// none and refuses a key that carries one ([`Problem::Machine`]), so that an old build never
    /// accepts a bound key on any machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
}

/// Why a key is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Not a key: wrong prefix, parts missing, not base64, not the JSON of a licence, no valid dates.
    Malformed,
    /// No public key of this build made the signature (changed text, or a key of another issuer).
    Signature,
    /// The id is in `src/revoked.txt`.
    Revoked,
    /// The last day has passed.
    Expired {
        /// The last day of the key, `YYYY-MM-DD`.
        expires: String,
    },
    /// The key is bound to a machine, which this version cannot check.
    Machine,
}

impl Problem {
    /// Short code for the front end: `malformed`, `signature`, `revoked`, `expired`, `machine`.
    pub fn code(&self) -> &'static str {
        match self {
            Problem::Malformed => "malformed",
            Problem::Signature => "signature",
            Problem::Revoked => "revoked",
            Problem::Expired { .. } => "expired",
            Problem::Machine => "machine",
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::Expired { expires } => write!(f, "expired on {expires}"),
            other => f.write_str(other.code()),
        }
    }
}

/// Days since 1970-01-01 of the system clock (UTC).
pub fn today() -> i64 {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    (seconds / 86_400) as i64
}

/// Days since 1970-01-01 of a proleptic Gregorian date `YYYY-MM-DD`; `None` for anything else.
/// Algorithm: Howard Hinnant, "chrono-Compatible Low-Level Date Algorithms", `days_from_civil`.
pub fn date_to_days(date: &str) -> Option<i64> {
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let number = |range: std::ops::Range<usize>| -> Option<i64> {
        let part = &date[range];
        part.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    let (y, m, d) = (number(0..4)?, number(5..7)?, number(8..10)?);
    if !(1..=12).contains(&m) || d < 1 {
        return None;
    }
    let y0 = if m <= 2 { y - 1 } else { y };
    let era = y0.div_euclid(400);
    let yoe = y0.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    // A day that the month does not have (2026-02-30) does not come back as itself.
    (days_to_date(days) == date).then_some(days)
}

/// The date `YYYY-MM-DD` of a number of days since 1970-01-01 (Hinnant, `civil_from_days`).
pub fn days_to_date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64 with the URL alphabet, without padding (RFC 4648, section 5).
fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n =
            chunk.iter().fold(0u32, |acc, &b| (acc << 8) | u32::from(b)) << (8 * (3 - chunk.len()));
        for i in 0..=chunk.len() {
            out.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

/// Inverse of [`encode`]; `None` for a character outside the alphabet or an impossible length.
fn decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    for chunk in text.as_bytes().chunks(4) {
        if chunk.len() == 1 {
            return None;
        }
        let mut n = 0u32;
        for &c in chunk {
            n = (n << 6) | ALPHABET.iter().position(|&a| a == c)? as u32;
        }
        n <<= 6 * (4 - chunk.len());
        // Bits behind the last whole byte must be zero, so that one text has one encoding.
        if n & ((1u32 << (8 * (4 - chunk.len()))) - 1) != 0 {
            return None;
        }
        for i in 0..chunk.len() - 1 {
            out.push((n >> (16 - 8 * i)) as u8);
        }
    }
    Some(out)
}

fn signed_bytes(payload: &[u8]) -> Vec<u8> {
    [DOMAIN, payload].concat()
}

/// The licence key for `licence`, signed with the private key `secret` (32 bytes, Ed25519 seed).
pub fn sign(licence: &Licence, secret: &[u8; 32]) -> String {
    let payload = serde_json::to_vec(licence).expect("a licence is plain JSON");
    let signature = SigningKey::from_bytes(secret).sign(&signed_bytes(&payload));
    format!(
        "{PREFIX}.{}.{}",
        encode(&payload),
        encode(&signature.to_bytes())
    )
}

/// The public key of the private key `secret`.
pub fn public_key(secret: &[u8; 32]) -> [u8; 32] {
    SigningKey::from_bytes(secret).verifying_key().to_bytes()
}

/// Lower-case hexadecimal digits of `bytes`.
pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// 32 bytes from 64 hexadecimal digits; `None` for anything else.
pub fn from_hex(text: &str) -> Option<[u8; 32]> {
    let text = text.trim();
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// Lines of a list file without comments (`#`) and blank lines.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
}

/// The public keys compiled into this build (`src/public_keys.txt`).
pub fn embedded_keys() -> Vec<[u8; 32]> {
    lines(include_str!("public_keys.txt"))
        .filter_map(from_hex)
        .collect()
}

/// The withdrawn ids compiled into this build (`src/revoked.txt`).
pub fn embedded_revoked() -> Vec<&'static str> {
    lines(include_str!("revoked.txt")).collect()
}

/// Checks the key `text` on day `today` (days since 1970-01-01) against the public keys and the
/// withdrawn ids of this build. White space anywhere in the text is ignored (a key copied from a
/// wrapped e-mail).
pub fn verify(text: &str, today: i64) -> Result<Licence, Problem> {
    verify_with(text, &embedded_keys(), &embedded_revoked(), today)
}

/// As [`verify`], with the public keys and withdrawn ids given.
pub fn verify_with(
    text: &str,
    keys: &[[u8; 32]],
    revoked: &[&str],
    today: i64,
) -> Result<Licence, Problem> {
    let clean: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let mut parts = clean.split('.');
    let (Some(prefix), Some(payload), Some(signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(Problem::Malformed);
    };
    if prefix != PREFIX {
        return Err(Problem::Malformed);
    }
    let payload = decode(payload).ok_or(Problem::Malformed)?;
    let signature: [u8; 64] = decode(signature)
        .and_then(|s| s.try_into().ok())
        .ok_or(Problem::Malformed)?;
    let signature = Signature::from_bytes(&signature);
    let message = signed_bytes(&payload);
    let signed = keys.iter().any(|key| {
        VerifyingKey::from_bytes(key).is_ok_and(|k| k.verify_strict(&message, &signature).is_ok())
    });
    if !signed {
        return Err(Problem::Signature);
    }
    // Only a signed payload is read.
    let licence: Licence = serde_json::from_slice(&payload).map_err(|_| Problem::Malformed)?;
    let last = date_to_days(&licence.expires).ok_or(Problem::Malformed)?;
    date_to_days(&licence.issued).ok_or(Problem::Malformed)?;
    if revoked.contains(&licence.id.as_str()) {
        return Err(Problem::Revoked);
    }
    if licence.machine.is_some() {
        return Err(Problem::Machine);
    }
    if today > last {
        return Err(Problem::Expired {
            expires: licence.expires,
        });
    }
    Ok(licence)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: [u8; 32] = [7; 32];

    fn sample() -> Licence {
        Licence {
            id: "U-0001".into(),
            name: "Änne Example".into(),
            issued: "2026-12-25".into(),
            expires: "2027-03-25".into(),
            machine: None,
        }
    }

    fn check(text: &str, day: &str) -> Result<Licence, Problem> {
        verify_with(
            text,
            &[public_key(&SECRET)],
            &["U-0666"],
            date_to_days(day).unwrap(),
        )
    }

    /// RFC 8032, section 7.1, test 1: the public key of the first test vector.
    #[test]
    fn public_key_matches_rfc_8032_test_1() {
        let secret =
            from_hex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60").unwrap();
        assert_eq!(
            to_hex(&public_key(&secret)),
            "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"
        );
    }

    /// RFC 4648, section 10 (test vectors, without the padding).
    #[test]
    fn base64_matches_rfc_4648() {
        for (plain, coded) in [
            ("", ""),
            ("f", "Zg"),
            ("fo", "Zm8"),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg"),
            ("fooba", "Zm9vYmE"),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(encode(plain.as_bytes()), coded);
            assert_eq!(decode(coded).unwrap(), plain.as_bytes());
        }
        assert_eq!(encode(&[0xfb, 0xff]), "-_8");
        assert_eq!(decode("Zh"), None, "bits behind the last byte");
        assert_eq!(decode("Z"), None);
        assert_eq!(
            decode("Zm+v"),
            None,
            "the standard alphabet is not accepted"
        );
    }

    #[test]
    fn dates_round_trip_and_reject_impossible_days() {
        assert_eq!(date_to_days("1970-01-01"), Some(0));
        assert_eq!(date_to_days("2000-03-01"), Some(11_017));
        assert_eq!(days_to_date(11_016), "2000-02-29");
        for day in [-700_000, -1, 0, 59, 19_000, 20_812, 60_000] {
            assert_eq!(date_to_days(&days_to_date(day)), Some(day));
        }
        for bad in [
            "2026-02-30",
            "2026-13-01",
            "2026-00-10",
            "2026-1-01",
            "20261225",
            "2026-12-2x",
            "",
        ] {
            assert_eq!(date_to_days(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_signed_key_is_accepted_until_its_last_day() {
        let key = sign(&sample(), &SECRET);
        assert!(key.starts_with("UPSTREAM1."));
        assert_eq!(check(&key, "2026-12-25"), Ok(sample()));
        assert_eq!(check(&key, "2027-03-25"), Ok(sample()));
        assert_eq!(
            check(&key, "2027-03-26"),
            Err(Problem::Expired {
                expires: "2027-03-25".into()
            })
        );
    }

    #[test]
    fn white_space_in_a_key_is_ignored() {
        let key = sign(&sample(), &SECRET);
        let wrapped = format!("  {}\r\n{} \n", &key[..40], &key[40..]);
        assert_eq!(check(&wrapped, "2027-01-01"), Ok(sample()));
    }

    #[test]
    fn a_changed_payload_or_another_issuer_fails_the_signature() {
        let key = sign(&sample(), &SECRET);
        let mut longer = sample();
        longer.expires = "2099-01-01".into();
        let forged_payload = encode(&serde_json::to_vec(&longer).unwrap());
        let signature = key.rsplit('.').next().unwrap();
        let forged = format!("{PREFIX}.{forged_payload}.{signature}");
        assert_eq!(check(&forged, "2027-01-01"), Err(Problem::Signature));
        let other = sign(&sample(), &[8; 32]);
        assert_eq!(check(&other, "2027-01-01"), Err(Problem::Signature));
        assert_eq!(
            verify_with(&key, &[], &[], 0),
            Err(Problem::Signature),
            "a build without public keys accepts nothing"
        );
    }

    #[test]
    fn text_that_is_no_key_is_malformed() {
        let key = sign(&sample(), &SECRET);
        for bad in [
            "",
            "hello",
            "UPSTREAM1",
            "UPSTREAM1.a.b",
            &key.replace("UPSTREAM1", "UPSTREAM2"),
            &format!("{key}.x"),
            &key[..key.len() - 3],
        ] {
            assert_eq!(check(bad, "2027-01-01"), Err(Problem::Malformed), "{bad}");
        }
        // Signed, but no licence inside.
        let payload = b"{\"id\":1}";
        let signature = SigningKey::from_bytes(&SECRET).sign(&signed_bytes(payload));
        let odd = format!(
            "{PREFIX}.{}.{}",
            encode(payload),
            encode(&signature.to_bytes())
        );
        assert_eq!(check(&odd, "2027-01-01"), Err(Problem::Malformed));
        let mut no_date = sample();
        no_date.expires = "soon".into();
        assert_eq!(
            check(&sign(&no_date, &SECRET), "2027-01-01"),
            Err(Problem::Malformed)
        );
    }

    #[test]
    fn a_withdrawn_or_machine_bound_key_is_refused() {
        let mut withdrawn = sample();
        withdrawn.id = "U-0666".into();
        assert_eq!(
            check(&sign(&withdrawn, &SECRET), "2027-01-01"),
            Err(Problem::Revoked)
        );
        let mut bound = sample();
        bound.machine = Some("abc".into());
        assert_eq!(
            check(&sign(&bound, &SECRET), "2027-01-01"),
            Err(Problem::Machine)
        );
    }

    #[test]
    fn a_payload_without_machine_has_no_such_field() {
        let json = serde_json::to_string(&sample()).unwrap();
        assert!(!json.contains("machine"), "{json}");
    }

    /// Every line of the list files that is not a comment must be a key or an id.
    #[test]
    fn the_embedded_lists_parse() {
        let keys = lines(include_str!("public_keys.txt")).count();
        assert_eq!(
            embedded_keys().len(),
            keys,
            "a line of public_keys.txt is no key"
        );
        for id in embedded_revoked() {
            assert!(!id.contains(char::is_whitespace), "{id}");
        }
    }
}
