//! Translation of the player's text (docs/modules/language.md).
//!
//! The English text is the key. The simulation, the tables and the scripts write finished English
//! sentences, saves keep them, and a translation happens once, at the moment of display
//! (`language_api.rs`: a Godot `Translation` that every control asks for its text). A catalogue entry
//! is the English source text with its placeholders, as it stands in the code (`{}`, `{:.1}`, `{unit}`,
//! `%d`, `%.1f`, `%s`) or in a table (`{place}`), and the target text with `{1}`, `{2}`, ... for the
//! placeholders in the order of the source.
//!
//! [`Catalogue::translate`] looks a text up in this order: the exact text; the templates whose fixed
//! words occur in it, the inserted parts translated in turn; the parts of a list, of a paragraph or
//! of a bracket. Of several readings the one that leaves the fewest letters untranslated wins, so an
//! inserted part that contains the words of a template does no harm. Numbers take the decimal comma
//! and the point as thousands separator. What stays untranslated is recorded ([`Catalogue::misses`]),
//! which is how `frontend/scripts/language_checks.gd` finds text without an entry.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Deepest nesting of inserted parts.
const MAX_DEPTH: usize = 7;
/// Ways to lay a template over a text that are tried.
const MAX_FITS: usize = 10;
/// Texts remembered with their translation; the store is emptied when full.
const CACHE_SIZE: usize = 20_000;

/// What a placeholder accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Number,
    Text,
}

/// A piece of the target text.
#[derive(Debug, Clone, PartialEq)]
enum Piece {
    Literal(String),
    /// The translated insert (index from 0).
    Insert(usize),
    /// `{1|one|many}`: by whether the insert is the number one.
    Plural(usize, String, String),
    /// `{1|won=gewonnen|lost=verloren}`: by the English insert; an empty key is the default.
    Choice(usize, Vec<(String, String)>),
}

#[derive(Debug)]
struct Template {
    /// Fixed parts in lower case, one more than `kinds`.
    fixed: Vec<String>,
    kinds: Vec<Kind>,
    target: Vec<Piece>,
    /// The longest fixed part: a text without it cannot match.
    probe: String,
    letters: usize,
    /// The source begins with a small letter: the target begins with a capital where the text does.
    small_start: bool,
    /// The source has small letters: a text in capitals gets a target in capitals.
    has_small: bool,
}

/// A catalogue entry without placeholders.
#[derive(Debug)]
struct Entry {
    source: String,
    target: String,
}

/// A translation and the number of letters in it that have none.
type Reading = (String, usize);

/// A text under translation, with its lower case and the depth of nesting.
struct Text<'a> {
    source: &'a str,
    small: &'a str,
    depth: usize,
}

/// A template being laid over a text.
struct Lay<'a> {
    inserts: Vec<&'a str>,
    /// Complete ways found.
    fits: usize,
    best: Reading,
}

/// The messages of one language.
#[derive(Debug, Default)]
pub struct Catalogue {
    exact: HashMap<String, Vec<Entry>>,
    templates: Vec<Template>,
    sorted: bool,
    /// Proper names (places, rivers), in lower case: the same in every language.
    names: HashSet<String>,
    cache: RefCell<HashMap<String, String>>,
    misses: RefCell<BTreeMap<String, String>>,
}

/// Lower case with the same length in bytes, so that positions agree with the text.
fn lower(s: &str) -> String {
    s.chars()
        .map(|c| {
            let mut l = c.to_lowercase();
            match (l.next(), l.next()) {
                (Some(x), None) if x.len_utf8() == c.len_utf8() => x,
                _ => c,
            }
        })
        .collect()
}

/// One spelling for the units, which `Style.units` sets for display (m3 as m³).
pub fn plain(s: &str) -> String {
    let mut out = s.replace('\u{a0}', " ");
    for (from, to) in [
        ("m³", "m3"),
        ("M³", "M3"),
        ("m²", "m2"),
        ("M²", "M2"),
        ("degrees C", "°C"),
        ("deg C", "°C"),
        ("degC", "°C"),
        ("+/-", "±"),
        ("+-", "±"),
    ] {
        if out.contains(from) {
            out = out.replace(from, to);
        }
    }
    out
}

fn letters(s: &str) -> usize {
    s.chars().filter(|c| c.is_alphabetic()).count()
}

fn is_number(s: &str) -> bool {
    let body = s.trim_start_matches(['+', '-', '−', '±']);
    body.chars().next().is_some_and(|c| c.is_ascii_digit())
        && body
            .chars()
            .all(|c| c.is_ascii_digit() || c == ',' || c == '.')
        && !body.ends_with([',', '.'])
}

/// Words that are the same in both languages: units and signs.
fn is_unit(word: &str) -> bool {
    word.split(['/', '·']).all(|w| {
        matches!(
            w,
            "m" | "m2"
                | "m3"
                | "km"
                | "km2"
                | "km3"
                | "cm"
                | "hm3"
                | "Mm3"
                | "mm"
                | "ha"
                | "t"
                | "kt"
                | "Mt"
                | "Gt"
                | "kg"
                | "g"
                | "mg"
                | "µg"
                | "L"
                | "l"
                | "ml"
                | "mL"
                | "s"
                | "h"
                | "MW"
                | "kW"
                | "GW"
                | "GWh"
                | "MWh"
                | "kWh"
                | "TWh"
                | "PJ"
                | "EUR"
                | "K"
                | "°C"
                | "ppm"
                | "x"
                | "CO2"
                | "N"
                | "P"
                | "NO3"
                | "pH"
                | "W"
                | "GB"
                | "MB"
                | "CPU"
                | "GPU"
                | "SSP1-2.6"
                | "SSP2-4.5"
                | "SSP3-7.0"
        ) || w.chars().all(|c| !c.is_alphabetic())
    })
}

/// Numbers in the German form: decimal comma, point between thousands. A word that begins with a
/// letter (SSP1-2.6), a version or an identifier stays as it is.
pub fn german_numbers(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut start = 0;
    let word = |w: &str, out: &mut String| {
        let head = w.trim_start_matches(|c: char| !c.is_alphanumeric());
        let is_name = head.chars().next().is_some_and(char::is_alphabetic);
        let digits_dots = w.matches('.').count();
        if is_name
            || !w.contains(['.', ','])
            || (digits_dots > 1 && !w.contains(',') && !w.contains('-'))
        {
            out.push_str(w);
            return;
        }
        let c: Vec<char> = w.chars().collect();
        for (i, &x) in c.iter().enumerate() {
            let inside = i > 0
                && c[i - 1].is_ascii_digit()
                && c.get(i + 1).is_some_and(char::is_ascii_digit);
            out.push(match x {
                '.' if inside => ',',
                ',' if inside => '.',
                _ => x,
            });
        }
    };
    for (i, c) in s.char_indices() {
        if c.is_whitespace() {
            word(&s[start..i], &mut out);
            out.push(c);
            start = i + c.len_utf8();
        }
    }
    word(&s[start..], &mut out);
    out
}

/// Units for display, as `Style.units` writes them.
fn display_units(s: &str) -> String {
    if !s.contains("m3") && !s.contains("m2") {
        return s.to_string();
    }
    let c: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, &x) in c.iter().enumerate() {
        if (x == '2' || x == '3')
            && i > 0
            && c[i - 1] == 'm'
            && c.get(i + 1).is_none_or(|n| !n.is_alphanumeric())
        {
            let before = c[..i - 1].iter().rev().take_while(|b| b.is_alphabetic());
            if before.count() <= 1 {
                out.push(if x == '2' { '²' } else { '³' });
                continue;
            }
        }
        out.push(x);
    }
    out
}

/// The placeholder at the start of `s`: its length and what it accepts. `{{`, `}}` and `%%` are
/// handled by the caller.
fn placeholder(s: &str) -> Option<(usize, Kind)> {
    if let Some(rest) = s.strip_prefix('{') {
        let end = rest.find('}')?;
        let inner = &rest[..end];
        let (name, spec) = inner.split_once(':').unwrap_or((inner, ""));
        if !name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
        {
            return None;
        }
        let number = spec.contains('.') || spec.contains('+');
        return Some((end + 2, if number { Kind::Number } else { Kind::Text }));
    }
    let rest = s.strip_prefix('%')?;
    let len = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | '*'))
        .count();
    match rest[len..].chars().next()? {
        'd' | 'f' => Some((len + 2, Kind::Number)),
        's' => Some((len + 2, Kind::Text)),
        _ => None,
    }
}

/// The fixed parts and the placeholders of a source text.
fn parse_source(source: &str) -> (Vec<String>, Vec<Kind>) {
    let mut fixed = vec![String::new()];
    let mut kinds = Vec::new();
    let mut at = 0;
    while at < source.len() {
        let rest = &source[at..];
        if rest.starts_with("%%") || rest.starts_with("{{") || rest.starts_with("}}") {
            fixed.last_mut().expect("one part").push_str(&rest[..1]);
            at += 2;
        } else if let Some((len, kind)) = placeholder(rest) {
            kinds.push(kind);
            fixed.push(String::new());
            at += len;
        } else {
            let c = rest.chars().next().expect("not empty");
            fixed.last_mut().expect("one part").push(c);
            at += c.len_utf8();
        }
    }
    (fixed, kinds)
}

/// The target text: `{1}`, `{1|one|many}`, `{1|key=text|=default}`.
fn parse_target(target: &str, inserts: usize) -> Result<Vec<Piece>, String> {
    let mut out = Vec::new();
    let mut literal = String::new();
    let mut rest = target;
    while let Some(at) = rest.find('{') {
        literal.push_str(&rest[..at]);
        let end = rest[at..]
            .find('}')
            .ok_or_else(|| format!("a bracket is open in \"{target}\""))?
            + at;
        let mut parts = rest[at + 1..end].split('|');
        let index: usize = parts
            .next()
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| format!("\"{}\" is no placeholder in \"{target}\"", &rest[at..=end]))?;
        if index == 0 || index > inserts {
            return Err(format!("placeholder {index} of {inserts} in \"{target}\""));
        }
        if !literal.is_empty() {
            out.push(Piece::Literal(std::mem::take(&mut literal)));
        }
        let options: Vec<&str> = parts.collect();
        out.push(match options.as_slice() {
            [] => Piece::Insert(index - 1),
            [one, many] if !one.contains('=') => {
                Piece::Plural(index - 1, (*one).into(), (*many).into())
            }
            all => Piece::Choice(
                index - 1,
                all.iter()
                    .map(|o| {
                        o.split_once('=')
                            .map(|(k, v)| (lower(k), v.to_string()))
                            .ok_or_else(|| format!("option \"{o}\" without = in \"{target}\""))
                    })
                    .collect::<Result<_, _>>()?,
            ),
        });
        rest = &rest[end + 1..];
    }
    literal.push_str(rest);
    if !literal.is_empty() {
        out.push(Piece::Literal(literal));
    }
    Ok(out)
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

fn starts_small(s: &str) -> bool {
    s.chars().next().is_some_and(char::is_lowercase)
}

fn starts_capital(s: &str) -> bool {
    s.chars().next().is_some_and(char::is_uppercase)
}

/// Two letters and more, all of them capitals.
fn in_capitals(s: &str) -> bool {
    letters(s) >= 2 && !s.chars().any(char::is_lowercase)
}

impl Catalogue {
    /// Adds a message; an error names a fault of the entry.
    pub fn add(&mut self, source: &str, target: &str) -> Result<(), String> {
        // White space around a text stays as it is in `read`.
        let (source, target) = (source.trim(), target.trim());
        if source.is_empty() || target.is_empty() {
            return Ok(());
        }
        let source = plain(source);
        let (fixed, kinds) = parse_source(&source);
        if kinds.is_empty() {
            let text = fixed.concat();
            self.exact.entry(lower(&text)).or_default().push(Entry {
                source: text,
                target: target.to_string(),
            });
            return Ok(());
        }
        let target = parse_target(target, kinds.len())?;
        let count: usize = fixed.iter().map(|f| letters(f)).sum();
        self.templates.push(Template {
            probe: fixed
                .iter()
                .max_by_key(|f| f.len())
                .map(|f| lower(f))
                .unwrap_or_default(),
            small_start: starts_small(&fixed[0]),
            has_small: fixed.iter().any(|f| f.chars().any(char::is_lowercase)),
            fixed: fixed.iter().map(|f| lower(f)).collect(),
            kinds,
            target,
            letters: count,
        });
        self.sorted = false;
        Ok(())
    }

    /// Sorts the templates after the last [`Catalogue::add`]: the most words first.
    pub fn finish(&mut self) {
        self.templates.sort_by(|a, b| {
            b.letters
                .cmp(&a.letters)
                .then(a.kinds.len().cmp(&b.kinds.len()))
        });
        self.sorted = true;
        self.cache.borrow_mut().clear();
    }

    /// Proper names that need no translation.
    pub fn add_names<'a>(&mut self, names: impl IntoIterator<Item = &'a str>) {
        self.names
            .extend(names.into_iter().map(|n| lower(&plain(n.trim()))));
        self.cache.borrow_mut().clear();
    }

    pub fn len(&self) -> usize {
        self.exact.values().map(Vec::len).sum::<usize>() + self.templates.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Texts shown since the last call that were not translated in full: the untranslated part, and
    /// the text it stood in.
    pub fn take_misses(&self) -> Vec<(String, String)> {
        std::mem::take(&mut *self.misses.borrow_mut())
            .into_iter()
            .collect()
    }

    /// `text` in the language of the catalogue; parts without an entry stay English.
    pub fn translate(&self, text: &str) -> String {
        debug_assert!(self.sorted || self.templates.is_empty());
        if let Some(hit) = self.cache.borrow().get(text) {
            return hit.clone();
        }
        let source = plain(text);
        let (out, cost) = self.read(&source, 0);
        if cost > 0 {
            self.misses
                .borrow_mut()
                .insert(text.to_string(), out.clone());
        }
        let out = display_units(&out);
        let mut cache = self.cache.borrow_mut();
        if cache.len() >= CACHE_SIZE {
            cache.clear();
        }
        cache.insert(text.to_string(), out.clone());
        out
    }

    /// Translates a text with white space around it.
    fn read(&self, text: &str, depth: usize) -> Reading {
        let body = text.trim();
        if body.is_empty() {
            return (text.to_string(), 0);
        }
        let start = text.len() - text.trim_start().len();
        let (out, cost) = self.read_body(body, depth);
        (
            format!("{}{out}{}", &text[..start], &text[start + body.len()..]),
            cost,
        )
    }

    fn read_body(&self, text: &str, depth: usize) -> Reading {
        let small = lower(text);
        if let Some(hit) = self.exact_entry(text, &small) {
            return (hit, 0);
        }
        if letters(text) == 0
            || text
                .split(' ')
                .all(|w| is_unit(w.trim_matches(['(', ')', ',', ';'])))
        {
            return (german_numbers(text), 0);
        }
        if self.names.contains(&small) {
            return (text.to_string(), 0);
        }
        let mut best = (german_numbers(text), letters(text));
        if depth >= MAX_DEPTH {
            return best;
        }
        for t in &self.templates {
            if !small.contains(&t.probe) {
                continue;
            }
            if !small.starts_with(&t.fixed[0]) {
                continue;
            }
            let mut lay = Lay {
                inserts: Vec::with_capacity(t.kinds.len()),
                fits: 0,
                best,
            };
            let whole = Text {
                source: text,
                small: &small,
                depth,
            };
            self.fit(t, &whole, t.fixed[0].len(), &mut lay);
            best = lay.best;
            if best.1 == 0 {
                return best;
            }
        }
        self.split(text, depth, &mut best);
        best
    }

    /// The entry of a text without placeholders: the same letters first, then another case.
    fn exact_entry(&self, text: &str, small: &str) -> Option<String> {
        let entries = self.exact.get(small)?;
        if let Some(e) = entries.iter().find(|e| e.source == text) {
            return Some(e.target.clone());
        }
        let e = entries.first()?;
        Some(if in_capitals(text) && !in_capitals(&e.source) {
            e.target.to_uppercase()
        } else if starts_capital(text) && starts_small(&e.source) {
            capital(&e.target)
        } else {
            e.target.clone()
        })
    }

    /// Lays the fixed parts of `t` over the text: insert number `inserts.len()` begins at `begin`.
    fn fit<'a>(&self, t: &Template, text: &Text<'a>, begin: usize, lay: &mut Lay<'a>) {
        let k = lay.inserts.len();
        if k == t.kinds.len() {
            if begin == text.small.len() {
                lay.fits += 1;
                self.compose(t, text, lay);
            }
            return;
        }
        let next = t.fixed[k + 1].as_str();
        let last = k + 1 == t.kinds.len();
        let mut from = begin;
        while lay.fits < MAX_FITS && lay.best.1 > 0 {
            let end = if last {
                // The last insert reaches to the last fixed part.
                if text.small.len() < begin + next.len() || !text.small.ends_with(next) {
                    return;
                }
                text.small.len() - next.len()
            } else {
                match text.small.get(from..).and_then(|s| s.find(next)) {
                    Some(p) => from + p,
                    None => return,
                }
            };
            let Some(insert) = text.source.get(begin..end) else {
                return;
            };
            if t.kinds[k] == Kind::Text || is_number(insert) {
                lay.inserts.push(insert);
                self.fit(t, text, end + next.len(), lay);
                lay.inserts.pop();
            }
            let Some(step) = text.small[end..].chars().next().filter(|_| !last) else {
                return;
            };
            from = end + step.len_utf8();
        }
    }

    /// The target text of a template that fits; kept when it is better than the best so far.
    fn compose(&self, t: &Template, text: &Text, lay: &mut Lay) {
        let mut cost = 0;
        let mut words = Vec::with_capacity(lay.inserts.len());
        for insert in &lay.inserts {
            let (word, c) = self.read(insert, text.depth + 1);
            cost += c;
            if cost >= lay.best.1 {
                return;
            }
            words.push(word);
        }
        let mut out = String::new();
        for piece in &t.target {
            match piece {
                Piece::Literal(l) => out.push_str(l),
                Piece::Insert(i) => out.push_str(&words[*i]),
                Piece::Plural(i, one, many) => {
                    out.push_str(if lay.inserts[*i].trim() == "1" {
                        one
                    } else {
                        many
                    });
                }
                Piece::Choice(i, options) => {
                    let key = lower(lay.inserts[*i].trim());
                    let hit = options
                        .iter()
                        .find(|(k, _)| *k == key)
                        .or_else(|| options.iter().find(|(k, _)| k.is_empty()));
                    out.push_str(hit.map_or(words[*i].as_str(), |(_, v)| v));
                }
            }
        }
        if t.has_small && in_capitals(text.source) {
            out = out.to_uppercase();
        } else if t.small_start && starts_capital(text.source) {
            out = capital(&out);
        }
        lay.best = (out, cost);
    }

    /// Lists, paragraphs, brackets and a number before words: every part on its own.
    fn split(&self, text: &str, depth: usize, best: &mut Reading) {
        // A full stop or another sign at the end.
        if let Some(sign) = text.chars().last().filter(|c| ".:!?…,;".contains(*c)) {
            let body = &text[..text.len() - sign.len_utf8()];
            let (out, cost) = self.read(body, depth + 1);
            if cost < best.1 {
                *best = (format!("{out}{sign}"), cost);
            }
        }
        for separator in [
            "\n", ". ", "! ", "? ", "; ", ": ", " · ", " | ", " → ", " – ", " — ", ", ", " (",
            ") ", " / ", " + ", " ± ",
        ] {
            if best.1 == 0 {
                return;
            }
            if !text.contains(separator) {
                continue;
            }
            let mut cost = 0;
            let mut parts = Vec::new();
            // A sentence keeps its full stop: the entries have it too.
            let sentences = [". ", "! ", "? "].contains(&separator);
            for part in text.split_inclusive(separator) {
                let cut = if sentences {
                    part.trim_end_matches(' ')
                } else {
                    part.strip_suffix(separator).unwrap_or(part)
                };
                let (out, c) = self.read(cut, depth + 1);
                cost += c;
                parts.push(out + &part[cut.len()..]);
            }
            if cost < best.1 {
                *best = (parts.concat(), cost);
            }
        }
        for (open, close) in [("(", ")"), ("\"", "\""), ("“", "”")] {
            if best.1 == 0 {
                return;
            }
            if let Some(inner) = text
                .strip_prefix(open)
                .and_then(|t| t.strip_suffix(close))
                .filter(|i| !i.contains(open))
            {
                let (out, cost) = self.read(inner, depth + 1);
                let (open, close) = if open == "(" {
                    (open, close)
                } else {
                    ("„", "“")
                };
                if cost < best.1 {
                    *best = (format!("{open}{out}{close}"), cost);
                }
            } else if open == "("
                && let Some(body) = text.strip_suffix(')')
                && !body.contains(')')
                && !body.contains('(')
            {
                // The end of a bracket that another part opened.
                let (out, cost) = self.read(body, depth + 1);
                if cost < best.1 {
                    *best = (format!("{out})"), cost);
                }
            }
        }
        // "12.5 wells", "+3 points".
        if best.1 > 0
            && let Some((number, rest)) = text.split_once(' ')
            && is_number(number.trim_end_matches('%'))
        {
            let (out, cost) = self.read(rest, depth + 1);
            if cost < best.1 {
                *best = (format!("{} {out}", german_numbers(number)), cost);
            }
        }
        // "Göstling 3", "Reservoir 12.5 m3".
        if best.1 > 0
            && let Some(at) = text.find(" ")
            && let Some(cut) = text[at..]
                .char_indices()
                .find(|(_, c)| c.is_ascii_digit())
                .map(|(i, _)| at + i)
        {
            let cut = text[..cut].rfind(' ').unwrap_or(cut);
            let (a, ca) = self.read(&text[..cut], depth + 1);
            let (b, cb) = self.read(&text[cut..], depth + 1);
            if ca + cb < best.1 {
                *best = (format!("{a}{b}"), ca + cb);
            }
        }
    }
}

#[cfg(test)]
#[path = "language/tests.rs"]
mod tests;
