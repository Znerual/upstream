//! Translation of the player's text (docs/modules/language.md).
//!
//! The English text is the key. The simulation, the tables and the scripts write finished English
//! sentences, saves keep them, and a translation happens once, at the moment of display
//! (`upstream-godot/src/language_api.rs`: a Godot `Translation` that every control asks for its text). A catalogue entry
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

#[cfg(any(test, feature = "testing"))]
pub mod german;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Deepest nesting of inserted parts.
const MAX_DEPTH: usize = 7;
/// Ways to lay a template over a text that are tried.
const MAX_FITS: usize = 10;
/// A text with at most this many separators of a kind is also cut at each of them alone.
const MAX_CUTS: usize = 5;
/// Texts and parts remembered with their translation; a store is emptied when full.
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

/// The pairs of neighbouring bytes of a text, each as one of 256 bits. A text that contains another has all its bits, so
/// most templates are ruled out without a search for their words.
#[derive(Debug, Clone, Copy, Default)]
struct Pairs([u64; 4]);

impl Pairs {
    fn add(&mut self, s: &str) {
        for pair in s.as_bytes().windows(2) {
            let bit = (u32::from(pair[0]) * 31 + u32::from(pair[1]) * 7) % 256;
            self.0[bit as usize / 64] |= 1 << (bit % 64);
        }
    }

    fn of<'a>(parts: impl IntoIterator<Item = &'a str>) -> Pairs {
        let mut out = Pairs::default();
        parts.into_iter().for_each(|p| out.add(p));
        out
    }

    fn within(&self, text: &Pairs) -> bool {
        self.0.iter().zip(&text.0).all(|(own, all)| own & !all == 0)
    }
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
    /// Sentences and brackets of the entries, for texts that show them alone.
    derived: Vec<(String, String)>,
    /// Templates by the first two bytes of their text, and those that begin with a placeholder, each with the pairs of its
    /// fixed parts: a text without one of them cannot match.
    begins: HashMap<[u8; 2], Vec<(Pairs, usize)>>,
    open: Vec<(Pairs, usize)>,
    sorted: bool,
    /// Proper names (places, rivers), in lower case: the same in every language.
    names: HashSet<String>,
    cache: RefCell<HashMap<String, String>>,
    /// Parts read before, with the depth they were read at: many ways lead to the same part.
    parts: RefCell<HashMap<String, (usize, Reading)>>,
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

/// `1,500` as `1500`: `Style.units` writes the thousands separators after the source was written.
fn ungrouped(s: &str) -> String {
    let b = s.as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    s.char_indices()
        .filter(|&(i, c)| {
            !(c == ',' && i > 0 && digit(i - 1) && (1..4).all(|k| digit(i + k)) && !digit(i + 4))
        })
        .map(|(_, c)| c)
        .collect()
}

/// The key of a text without placeholders.
fn key(s: &str) -> String {
    ungrouped(&lower(s))
}

/// Every bracket of `s` is closed in `s`.
fn balanced(s: &str) -> bool {
    let mut open = 0;
    for c in s.chars() {
        match c {
            '(' => open += 1,
            ')' => open -= 1,
            _ => {}
        }
        if open < 0 {
            return false;
        }
    }
    open == 0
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
                | "d"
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

/// "1.3.1950" from "1950-03-01".
fn german_date(s: &str) -> Option<String> {
    let parts: Vec<&str> = s.split('-').collect();
    let [year, month, day] = parts[..] else {
        return None;
    };
    let digits = |p: &str, n: usize| {
        (p.len() == n && p.bytes().all(|b| b.is_ascii_digit()))
            .then(|| p.trim_start_matches('0').to_string())
    };
    Some(format!(
        "{}.{}.{}",
        digits(day, 2)?,
        digits(month, 2)?,
        digits(year, 4)?
    ))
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
        let core = head.trim_end_matches(|c: char| !c.is_alphanumeric());
        if let Some(date) = german_date(core) {
            out.push_str(&w[..w.len() - head.len()]);
            out.push_str(&date);
            out.push_str(&head[core.len()..]);
            return;
        }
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

/// The target text: `{1}`, `{1#}` (a number), `{1|one|many}`, `{1|key=text|=default}`.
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
            .and_then(|n| n.trim_end_matches('#').parse().ok())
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

/// `target` with the placeholders `before + 1 ..= before + count` as 1 to `count`; none when it has
/// others.
fn renumbered(target: &str, before: usize, count: usize) -> Option<String> {
    let mut out = String::new();
    let mut rest = target;
    while let Some(at) = rest.find('{') {
        let digits = rest[at + 1..]
            .chars()
            .take_while(char::is_ascii_digit)
            .count();
        let n: usize = rest[at + 1..at + 1 + digits].parse().ok()?;
        if n <= before || n > before + count {
            return None;
        }
        out.push_str(&rest[..=at]);
        out.push_str(&(n - before).to_string());
        rest = &rest[at + 1 + digits..];
    }
    out.push_str(rest);
    Some(out)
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
    /// Adds a message; an error names a fault of the entry. A text of several sentences is added
    /// sentence by sentence too: the reports show the first one as a headline.
    pub fn add(&mut self, source: &str, target: &str) -> Result<(), String> {
        // White space around a text stays as it is in `read`.
        let (source, target) = (source.trim(), target.trim());
        if source.is_empty() || target.is_empty() {
            return Ok(());
        }
        self.add_entry(source, target)?;
        let sentences = |s: &str| -> Vec<String> {
            s.replace('\n', " ")
                .split_inclusive(". ")
                .map(|p| p.trim().to_string())
                .collect()
        };
        // "1,200 people in 1961 (census)": the figure in large type, the bracket in small type.
        let bracket = |s: &str| -> Vec<String> {
            match s.split_once(" (") {
                Some((head, rest)) if !rest.contains(" (") => {
                    vec![head.to_string(), format!("({rest}")]
                }
                _ => Vec::new(),
            }
        };
        for (sources, targets) in [
            (sentences(source), sentences(target)),
            (bracket(source), bracket(target)),
        ] {
            if sources.len() < 2 || sources.len() != targets.len() {
                continue;
            }
            let mut before = 0;
            for (source, target) in sources.into_iter().zip(&targets) {
                let (fixed, kinds) = parse_source(&plain(&source));
                let count = kinds.len();
                // "{} ({}": a part without words of its own would fit anything.
                let words: usize = fixed.iter().map(|f| letters(f)).sum();
                let apart = count < 2 || fixed[1..count].iter().all(|f| !f.is_empty());
                if words >= 3
                    && apart
                    && let Some(target) = renumbered(target, before, count)
                {
                    self.derived.push((source, target));
                }
                before += count;
            }
        }
        Ok(())
    }

    fn add_entry(&mut self, source: &str, target: &str) -> Result<(), String> {
        let source = plain(source);
        let (fixed, mut kinds) = parse_source(&source);
        if kinds.is_empty() {
            let text = fixed.concat();
            self.exact.entry(key(&text)).or_default().push(Entry {
                source: text,
                target: target.to_string(),
            });
            return Ok(());
        }
        // `{1#}`: the insert is a number, where the source does not tell ("in {}").
        for (i, kind) in kinds.iter_mut().enumerate() {
            if target.contains(&format!("{{{}#", i + 1)) {
                *kind = Kind::Number;
            }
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
        // Parts of entries come last: an entry of its own goes before them.
        for (source, target) in std::mem::take(&mut self.derived) {
            if !self.exact.contains_key(&key(&plain(&source))) {
                // The whole entry was accepted, so a fault here only means that it cannot be cut.
                let _ = self.add_entry(&source, &target);
            }
        }
        self.templates.sort_by(|a, b| {
            b.letters
                .cmp(&a.letters)
                .then(a.kinds.len().cmp(&b.kinds.len()))
        });
        self.begins.clear();
        self.open.clear();
        for (i, t) in self.templates.iter().enumerate() {
            let entry = (Pairs::of(t.fixed.iter().map(String::as_str)), i);
            match t.fixed[0].as_bytes() {
                [a, b, ..] => self.begins.entry([*a, *b]).or_default().push(entry),
                _ => self.open.push(entry),
            }
        }
        self.sorted = true;
        self.cache.borrow_mut().clear();
        self.parts.borrow_mut().clear();
    }

    /// Proper names that need no translation.
    pub fn add_names<'a>(&mut self, names: impl IntoIterator<Item = &'a str>) {
        self.names
            .extend(names.into_iter().map(|n| key(&plain(n.trim()))));
        self.cache.borrow_mut().clear();
        self.parts.borrow_mut().clear();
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
            // Only the sentences at fault; the whole text where every sentence is read alone but not together.
            let mut found = false;
            for part in source.split('\n').filter(|l| self.read(l, 0).1 > 0) {
                for part in part.split_inclusive(". ") {
                    let (out, cost) = self.read(part.trim(), 0);
                    if cost > 0 {
                        found = true;
                        self.misses
                            .borrow_mut()
                            .insert(part.trim().to_string(), out);
                    }
                }
            }
            if !found {
                self.misses.borrow_mut().insert(source.clone(), out.clone());
            }
        }
        let out = display_units(&out);
        let mut cache = self.cache.borrow_mut();
        if cache.len() >= CACHE_SIZE {
            cache.clear();
        }
        cache.insert(text.to_string(), out.clone());
        out
    }

    /// The entry `context:text`, for a word with another meaning in that place ("High" as a class of
    /// the ecological status and as a price).
    pub fn in_context(&self, context: &str, text: &str) -> Option<String> {
        let key = format!("{context}:{text}");
        let entries = self.exact.get(&self::key(&key))?;
        Some(entries.iter().find(|e| e.source == key)?.target.clone())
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
        // Only texts that none of the rules below knows are kept, so the order makes no difference.
        let known = self.parts.borrow().get(text).cloned();
        if let Some((_, reading)) = known.filter(|(d, r)| *d <= depth || r.1 == 0) {
            return reading;
        }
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
        if self.names.contains(&ungrouped(&small)) {
            return (text.to_string(), 0);
        }
        // References stay as they were published.
        if ["://", "doi 10.", "CC BY", "public domain"]
            .iter()
            .any(|mark| text.contains(mark))
        {
            if let Some((head, rest)) = text.split_once(": ")
                && let Some(hit) =
                    self.exact_entry(&format!("{head}:"), &lower(&format!("{head}:")))
            {
                // A source with an entry of its own is translated, with or without the full stop of the line.
                let body = rest.strip_suffix('.').unwrap_or(rest);
                let own = self
                    .exact_entry(body, &lower(body))
                    .map(|own| format!("{own}{}", &rest[body.len()..]));
                return (format!("{hit} {}", own.as_deref().unwrap_or(rest)), 0);
            }
            return (text.to_string(), 0);
        }
        // "Sources" of the entry "Sources:", when the text was cut at the sign.
        for sign in [":", "."] {
            if !text.ends_with(sign)
                && let Some(hit) =
                    self.exact_entry(&format!("{text}{sign}"), &format!("{small}{sign}"))
            {
                return (hit.trim_end_matches(sign).to_string(), 0);
            }
        }
        let reading = self.read_new(text, &small, depth);
        let mut parts = self.parts.borrow_mut();
        if parts.len() >= CACHE_SIZE {
            parts.clear();
        }
        parts.insert(text.to_string(), (depth, reading.clone()));
        reading
    }

    /// Tries the templates, then the parts of the text.
    fn read_new(&self, text: &str, small: &str, depth: usize) -> Reading {
        let mut best = (german_numbers(text), letters(text));
        if depth >= MAX_DEPTH {
            return best;
        }
        // A sign before the text is no part of the sentence ("•  Station type: ...").
        if let Some((sign, rest)) = text.split_once(' ')
            && !sign.contains(|c: char| c.is_alphanumeric() || "\"“(%".contains(c))
        {
            let (out, cost) = self.read(rest, depth + 1);
            if cost < best.1 {
                best = (format!("{sign} {out}"), cost);
            }
            if cost == 0 {
                return best;
            }
        }
        // Lines are read one by one, unless an entry has them too.
        let lines = text.contains('\n');
        if lines {
            let read: Vec<Reading> = text.split('\n').map(|l| self.read(l, depth + 1)).collect();
            let cost = read.iter().map(|r| r.1).sum();
            if cost < best.1 {
                let out: Vec<String> = read.into_iter().map(|r| r.0).collect();
                best = (out.join("\n"), cost);
            }
            if cost == 0 {
                return best;
            }
        }
        // "{} trusts you" over "good relations, Germany trusts you": it would take the list for a name.
        // Such a reading counts only when the parts of the list are not better.
        let mut loose: Option<Reading> = None;
        let marks = [", ", " | ", "; ", " · ", ". "];
        let comma = marks.iter().filter_map(|s| text.find(s)).min();
        let last_comma = marks.iter().filter_map(|s| text.rfind(s)).max();
        let begins = match small.as_bytes() {
            [a, b, ..] => self.begins.get(&[*a, *b]).map_or(&[][..], Vec::as_slice),
            _ => &[],
        };
        let pairs = Pairs::of([small]);
        let fitting = begins.iter().chain(&self.open);
        for (_, i) in fitting.filter(|(own, _)| own.within(&pairs)) {
            let t = &self.templates[*i];
            if !small.ends_with(t.fixed[t.kinds.len()].as_str()) {
                continue;
            }
            if lines && !t.fixed.iter().any(|f| f.contains('\n')) {
                continue;
            }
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
                small,
                depth,
            };
            let n = t.kinds.len();
            let swallows = t.fixed[0].is_empty()
                && t.kinds[0] == Kind::Text
                && comma.is_some_and(|c| small.find(&t.fixed[1]).is_some_and(|f| c < f))
                || t.fixed[n].is_empty()
                    && t.kinds[n - 1] == Kind::Text
                    && last_comma
                        .is_some_and(|c| small.rfind(&t.fixed[n - 1]).is_some_and(|f| c > f));
            let before = swallows.then(|| lay.best.clone());
            self.fit(t, &whole, t.fixed[0].len(), &mut lay);
            if let Some(before) = before {
                if lay.best.1 < before.1 && loose.as_ref().is_none_or(|l| lay.best.1 < l.1) {
                    loose = Some(lay.best);
                }
                best = before;
                continue;
            }
            best = lay.best;
            if best.1 == 0 {
                return best;
            }
        }
        self.split(text, depth, &mut best);
        if let Some(loose) = loose.filter(|l| l.1 < best.1) {
            best = loose;
        }
        // A headline or a list item has lost the full stop of its entry.
        if best.1 > 0
            && depth <= 3
            && text.contains(' ')
            && text.ends_with(|c: char| c.is_alphanumeric() || ")\"'”%".contains(c))
        {
            // Two levels are left: the sentence and an insert with a number of its own ("about a 61-year flood").
            let (out, cost) =
                self.read_new(&format!("{text}."), &format!("{small}."), MAX_DEPTH - 2);
            if cost < best.1 {
                best = (out.trim_end_matches('.').to_string(), cost);
            }
        }
        best
    }

    /// The entry of a text without placeholders: the same letters first, then another case.
    fn exact_entry(&self, text: &str, small: &str) -> Option<String> {
        let entries = self.exact.get(&ungrouped(small))?;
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
            // "%s%s": a sign before a number, or two parts that meet between words.
            let joined = next.is_empty() && !last;
            let inside = |c: char| c.is_alphanumeric() || c == '.' || c == ',';
            let fits = match t.kinds[k] {
                _ if joined
                    && insert.ends_with(inside)
                    && text.source[end..].starts_with(inside) =>
                {
                    false
                }
                Kind::Text if joined && insert.chars().count() == 1 => true,
                Kind::Number => is_number(insert),
                // A sign alone ("•") is no part of a sentence.
                Kind::Text => {
                    insert.trim().is_empty()
                        || insert.contains(|c: char| c.is_alphanumeric()) && balanced(insert)
                }
            };
            if fits {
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
        for (i, insert) in lay.inserts.iter().enumerate() {
            let shown = t
                .target
                .iter()
                .any(|p| matches!(p, Piece::Insert(k) if *k == i));
            let chosen = t.target.iter().any(|p| match p {
                Piece::Plural(k, ..) => *k == i,
                Piece::Choice(k, options) => {
                    let key = lower(insert.trim());
                    *k == i && options.iter().any(|(o, _)| o.is_empty() || *o == key)
                }
                _ => false,
            });
            // The ending of a plural ("season{}") is left out of the German sentence, and an option
            // needs no translation.
            if !shown && (chosen || insert.len() <= 4 && !insert.contains(' ')) {
                words.push(String::new());
                continue;
            }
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
        // A sign after the text.
        if let Some((rest, sign)) = text.rsplit_once(' ')
            && !sign.contains(|c: char| c.is_alphanumeric() || "\"”)%".contains(c))
        {
            let (out, cost) = self.read(rest, depth + 1);
            if cost < best.1 {
                *best = (format!("{out} {sign}"), cost);
            }
        }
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
            // Places outside brackets where the text can be cut: `(end of the part, start of the next)`.
            let cuts: Vec<(usize, usize)> = text
                .match_indices(separator)
                .map(|(i, m)| match separator {
                    // A sentence keeps its full stop: the entries have it too.
                    ". " | "! " | "? " | ") " => (i + 1, i + m.len()),
                    " (" => (i, i + 1),
                    _ => (i, i + m.len()),
                })
                .filter(|&(end, _)| balanced(&text[..end]))
                .collect();
            if cuts.is_empty() {
                continue;
            }
            let mut ways = vec![cuts.clone()];
            if cuts.len() > 1 && cuts.len() <= MAX_CUTS {
                ways.extend(cuts.iter().map(|c| vec![*c]));
            }
            for way in ways {
                let mut cost = 0;
                let mut out = String::new();
                let mut begin = 0;
                for (end, next) in way.iter().copied().chain([(text.len(), text.len())]) {
                    let part = &text[begin..end];
                    // "; simulated weather" may be an entry with its sign.
                    let lead = separator.trim_start();
                    let signed = format!("{lead}{part}");
                    let (mut read, mut c) = self.read(part, depth + 1);
                    if c > 0 && begin > 0 && [", ", "; "].contains(&separator) {
                        let (whole, less) = self.read(&signed, depth + 1);
                        if less < c
                            && let Some(rest) = whole.strip_prefix(lead)
                        {
                            (read, c) = (rest.to_string(), less);
                        }
                    }
                    cost += c;
                    out.push_str(&read);
                    out.push_str(&text[end..next]);
                    begin = next;
                    if cost >= best.1 {
                        break;
                    }
                }
                if cost < best.1 {
                    *best = (out, cost);
                }
            }
        }
        for (open, close) in [("(", ")"), ("\"", "\""), ("“", "”")] {
            if best.1 == 0 {
                return;
            }
            if let Some(inner) = text
                .strip_prefix(open)
                .and_then(|t| t.strip_suffix(close))
                .filter(|i| balanced(i) && (open == "(" || !i.contains(open)))
            {
                let (out, cost) = self.read(inner, depth + 1);
                let (open, close) = if open == "(" {
                    (open, close)
                } else {
                    ("„", "“")
                };
                if cost <= best.1 {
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
mod tests;
