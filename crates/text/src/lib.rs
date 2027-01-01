//! The text module: every sentence the game says, built from Fluent files
//! compiled into the bundle.
//!
//! It is pure: a language and some values in, a string out. Gender and
//! article agreement live in the message files, so a language is added with a
//! message file, not with code.

use std::borrow::Cow;

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use unic_langid::LanguageIdentifier;
use zebra_core::clue::Clue;
use zebra_core::grid::Tile;
use zebra_core::language::Language;
use zebra_core::tiles::{Gender, Name};
use zebra_core::tutorial::{DeadEnd, Reason};

const ENGLISH: &str = include_str!("../locales/en.ftl");
const SPANISH: &str = include_str!("../locales/es.ftl");
const FRENCH: &str = include_str!("../locales/fr.ftl");
const GERMAN: &str = include_str!("../locales/de.ftl");
const PORTUGUESE: &str = include_str!("../locales/pt.ftl");
const RUSSIAN: &str = include_str!("../locales/ru.ftl");

/// The message file for each built-in language. Add a language by adding a
/// file and a line here.
fn source(language: Language) -> &'static str {
    match language {
        Language::English => ENGLISH,
        Language::Spanish => SPANISH,
        Language::French => FRENCH,
        Language::German => GERMAN,
        Language::Portuguese => PORTUGUESE,
        Language::Russian => RUSSIAN,
    }
}

/// Why a sentence could not be built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextError {
    /// The message file could not be read.
    BadSource(String),
    /// The file has no message with this id.
    MissingMessage(String),
    /// A message could not be filled in.
    Format(String),
    /// A clue mentions a tile that has no name.
    UnnamedTile(Tile),
}

const CASE_DEF: u8 = 1 << 0;
const CASE_OF: u8 = 1 << 1;
const CASE_DAT: u8 = 1 << 2;
const CASE_INS: u8 = 1 << 3;
const CASE_SO: u8 = 1 << 4;

const A_KEYS: [&str; 5] = ["a", "a_of", "a_dat", "a_ins", "a_so"];
const B_KEYS: [&str; 5] = ["b", "b_of", "b_dat", "b_ins", "b_so"];
const C_KEYS: [&str; 5] = ["c", "c_of", "c_dat", "c_ins", "c_so"];

/// Which grammatical cases each clue message references, precomputed once from
/// the FTL source so `Text::clue` only formats the cases a sentence uses.
#[derive(Clone, Copy, Debug, Default)]
struct ClueCases {
    near: u8,
    directional: u8,
    directional_turned: u8,
    vertical: u8,
    either_b: u8,
    either_c: u8,
    between_b: u8,
    between_c: u8,
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn has_var(body: &str, var: &str) -> bool {
    let bytes = body.as_bytes();
    let needle = var.as_bytes();
    if bytes.len() < needle.len() + 1 {
        return false;
    }
    let mut i = 0;
    while i + 1 + needle.len() <= bytes.len() {
        if bytes.get(i) == Some(&b'$') && bytes.get(i + 1..i + 1 + needle.len()) == Some(needle) {
            let after = bytes.get(i + 1 + needle.len()).copied();
            if !after.is_some_and(is_ident_byte) {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn cases_in_body(body: &str, keys: [&str; 5]) -> u8 {
    let [def, of, dat, ins, so] = keys;
    let mut mask = 0u8;
    if has_var(body, def) {
        mask |= CASE_DEF;
    }
    if has_var(body, of) {
        mask |= CASE_OF;
    }
    if has_var(body, dat) {
        mask |= CASE_DAT;
    }
    if has_var(body, ins) {
        mask |= CASE_INS;
    }
    if has_var(body, so) {
        mask |= CASE_SO;
    }
    mask
}

fn scan_clue_cases(ftl: &str) -> ClueCases {
    let mut out = ClueCases::default();
    let mut current: Option<&str> = None;
    for line in ftl.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            continue;
        }
        let body = if !line.starts_with([' ', '\t']) && !trimmed.is_empty() {
            current = None;
            if let Some((id, rest)) = line.split_once('=') {
                let id = id.trim();
                if matches!(
                    id,
                    "clue-near"
                        | "clue-directional"
                        | "clue-directional-turned"
                        | "clue-vertical"
                        | "clue-either"
                        | "clue-between"
                ) {
                    current = Some(id);
                    Some(rest)
                } else {
                    None
                }
            } else {
                None
            }
        } else if current.is_some() {
            Some(line)
        } else {
            None
        };
        if let (Some(id), Some(body)) = (current, body) {
            match id {
                "clue-near" => out.near |= cases_in_body(body, B_KEYS),
                "clue-directional" => out.directional |= cases_in_body(body, B_KEYS),
                "clue-directional-turned" => {
                    out.directional_turned |= cases_in_body(body, B_KEYS);
                }
                "clue-vertical" => out.vertical |= cases_in_body(body, B_KEYS),
                "clue-either" => {
                    out.either_b |= cases_in_body(body, B_KEYS);
                    out.either_c |= cases_in_body(body, C_KEYS);
                }
                "clue-between" => {
                    out.between_b |= cases_in_body(body, B_KEYS);
                    out.between_c |= cases_in_body(body, C_KEYS);
                }
                _ => {}
            }
        }
    }
    out
}

/// A value passed to a message: text or a whole number.
///
/// Whole numbers reach Fluent as numeric values so CLDR plural rules
/// (`one`, `few`, `many`, `other`) select the right grammatical form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arg<'a> {
    /// Text.
    Text(Cow<'a, str>),
    /// A whole number, such as a count or position.
    Number(u64),
}

impl<'a> From<&'a str> for Arg<'a> {
    fn from(value: &'a str) -> Self {
        Self::Text(Cow::Borrowed(value))
    }
}

impl From<String> for Arg<'static> {
    fn from(value: String) -> Self {
        Self::Text(Cow::Owned(value))
    }
}

impl<'a> From<&'a String> for Arg<'a> {
    fn from(value: &'a String) -> Self {
        Self::Text(Cow::Borrowed(value.as_str()))
    }
}

impl From<u8> for Arg<'_> {
    fn from(value: u8) -> Self {
        Self::Number(u64::from(value))
    }
}

impl From<u16> for Arg<'_> {
    fn from(value: u16) -> Self {
        Self::Number(u64::from(value))
    }
}

impl From<u32> for Arg<'_> {
    fn from(value: u32) -> Self {
        Self::Number(u64::from(value))
    }
}

impl From<u64> for Arg<'_> {
    fn from(value: u64) -> Self {
        Self::Number(value)
    }
}

impl From<usize> for Arg<'_> {
    fn from(value: usize) -> Self {
        Self::Number(u64::try_from(value).unwrap_or(u64::MAX))
    }
}

/// The sentences of one language.
pub struct Text {
    bundle: FluentBundle<FluentResource>,
    cases: ClueCases,
}

impl Text {
    /// The text for a built-in language.
    ///
    /// # Errors
    /// Returns a [`TextError`] if the compiled-in message file is unusable.
    pub fn new(language: Language) -> Result<Self, TextError> {
        Self::from_source(language.tag(), source(language))
    }

    /// The text for any language, from its language tag and message file.
    ///
    /// # Errors
    /// Returns [`TextError::BadSource`] for a bad tag or a file that does not parse.
    pub fn from_source(tag: &str, ftl: &str) -> Result<Self, TextError> {
        let id: LanguageIdentifier = tag
            .parse()
            .map_err(|e| TextError::BadSource(format!("{tag:?}: {e:?}")))?;
        let resource = FluentResource::try_new(ftl.to_string())
            .map_err(|(_, errors)| TextError::BadSource(format!("{errors:?}")))?;
        let mut bundle = FluentBundle::new(vec![id]);
        // No invisible direction marks around values: the text is read by
        // screen readers and compared in tests.
        bundle.set_use_isolating(false);
        bundle
            .add_resource(resource)
            .map_err(|errors| TextError::BadSource(format!("{errors:?}")))?;
        let cases = scan_clue_cases(ftl);
        Ok(Self { bundle, cases })
    }

    fn format_args(&self, id: &str, args: Option<&FluentArgs<'_>>) -> Result<String, TextError> {
        let message = self
            .bundle
            .get_message(id)
            .ok_or_else(|| TextError::MissingMessage(id.to_string()))?;
        let pattern = message
            .value()
            .ok_or_else(|| TextError::MissingMessage(id.to_string()))?;
        let mut errors = Vec::new();
        let text = self.bundle.format_pattern(pattern, args, &mut errors);
        if errors.is_empty() {
            Ok(text.into_owned())
        } else {
            Err(TextError::Format(format!("{id}: {errors:?}")))
        }
    }

    /// A message with the given arguments.
    ///
    /// # Errors
    /// Returns a [`TextError`] if the message is missing or cannot be filled in.
    pub fn format(&self, id: &str, args: &[(&str, Arg<'_>)]) -> Result<String, TextError> {
        if args.is_empty() {
            return self.format_args(id, None);
        }
        let mut fluent_args = FluentArgs::with_capacity(args.len());
        for (key, value) in args {
            match value {
                Arg::Text(text) => fluent_args.set(*key, text.as_ref()),
                Arg::Number(number) => fluent_args.set(*key, *number),
            }
        }
        self.format_args(id, Some(&fluent_args))
    }

    /// True if the file defines a message with this id.
    #[must_use]
    pub fn has_message(&self, id: &str) -> bool {
        self.bundle.has_message(id)
    }

    /// The name of a tile family, for example `animals` or `red`.
    ///
    /// # Errors
    /// As [`Text::format`].
    pub fn family_name(&self, id: &str) -> Result<String, TextError> {
        self.message(&format!("family-{id}"))
    }

    /// A message with no arguments.
    ///
    /// # Errors
    /// As [`Text::format`].
    pub fn message(&self, id: &str) -> Result<String, TextError> {
        self.format(id, &[])
    }

    /// The sentence for a clue. `name` says what each tile is called.
    ///
    /// # Errors
    /// Returns a [`TextError`] if a tile has no name or a message is unusable.
    pub fn clue(
        &self,
        clue: &Clue,
        name: impl Fn(Tile) -> Option<Name>,
    ) -> Result<String, TextError> {
        self.clue_turned(clue, false, name)
    }

    /// The sentence for a clue on a board that may be turned. Positions run
    /// left to right on a wide screen and top to bottom once the board is
    /// turned (portrait), so a "left of" clue reads "above" there.
    ///
    /// # Errors
    /// As [`Text::clue`].
    pub fn clue_turned(
        &self,
        clue: &Clue,
        turned: bool,
        name: impl Fn(Tile) -> Option<Name>,
    ) -> Result<String, TextError> {
        self.clue_turned_dyn(*clue, turned, &name)
    }

    #[inline(never)]
    fn clue_turned_dyn(
        &self,
        clue: Clue,
        turned: bool,
        name: &dyn Fn(Tile) -> Option<Name>,
    ) -> Result<String, TextError> {
        let named = |t: Tile| name(t).ok_or(TextError::UnnamedTile(t));
        match clue {
            Clue::Near(a, b) => {
                let mut args = FluentArgs::with_capacity(2);
                args.set("a", self.tile_phrase("tile-subject", &named(a)?)?);
                self.add_object_phrases(&mut args, B_KEYS, self.cases.near, &named(b)?)?;
                self.format_args("clue-near", Some(&args)).map(capitalized)
            }
            Clue::Directional { left, right } => {
                let (id, cases) = if turned {
                    ("clue-directional-turned", self.cases.directional_turned)
                } else {
                    ("clue-directional", self.cases.directional)
                };
                let mut args = FluentArgs::with_capacity(2);
                args.set("a", self.tile_phrase("tile-subject", &named(left)?)?);
                self.add_object_phrases(&mut args, B_KEYS, cases, &named(right)?)?;
                self.format_args(id, Some(&args)).map(capitalized)
            }
            Clue::Vertical(a, b) => {
                let mut args = FluentArgs::with_capacity(2);
                args.set("a", self.tile_phrase("tile-subject", &named(a)?)?);
                self.add_object_phrases(&mut args, B_KEYS, self.cases.vertical, &named(b)?)?;
                self.format_args("clue-vertical", Some(&args))
                    .map(capitalized)
            }
            Clue::Either {
                tile,
                first,
                second,
            } => {
                let mut args = FluentArgs::with_capacity(3);
                args.set("a", self.tile_phrase("tile-subject", &named(tile)?)?);
                self.add_object_phrases(&mut args, B_KEYS, self.cases.either_b, &named(first)?)?;
                self.add_object_phrases(&mut args, C_KEYS, self.cases.either_c, &named(second)?)?;
                self.format_args("clue-either", Some(&args))
                    .map(capitalized)
            }
            Clue::Between { middle, a, b } => {
                let mut args = FluentArgs::with_capacity(3);
                args.set("a", self.tile_phrase("tile-subject", &named(middle)?)?);
                self.add_object_phrases(&mut args, B_KEYS, self.cases.between_b, &named(a)?)?;
                self.add_object_phrases(&mut args, C_KEYS, self.cases.between_c, &named(b)?)?;
                self.format_args("clue-between", Some(&args))
                    .map(capitalized)
            }
            Clue::Open { tile, position } => {
                let mut args = FluentArgs::with_capacity(2);
                args.set("a", self.tile_phrase("tile-subject", &named(tile)?)?);
                args.set("position", u64::from(position) + 1);
                self.format_args("clue-open", Some(&args)).map(capitalized)
            }
        }
    }

    /// Formats a list of 0-based board positions as 1-based numbers joined by
    /// the locale's disjunction (e.g. `"1"`, `"1 or 2"`, `"1, 2 or 3"`).
    ///
    /// # Errors
    /// Returns a [`TextError`] if the list message is missing or fails to format.
    pub fn position_list(&self, positions: &[u8]) -> Result<String, TextError> {
        let numbers: Vec<String> = positions.iter().map(|&p| (p + 1).to_string()).collect();
        match numbers.split_last() {
            Some((last, rest)) if !rest.is_empty() => {
                let first = rest.join(", ");
                self.format(
                    "tutorial-list-or",
                    &[("first", Arg::from(&first)), ("last", Arg::from(last))],
                )
            }
            Some((only, _)) => Ok(only.clone()),
            None => Ok(String::new()),
        }
    }

    /// Formats a structured tutorial [`Reason`] into a localized, capitalized
    /// sentence using grammatical forms for every tile name.
    ///
    /// # Errors
    /// Returns a [`TextError`] if a tile has no name or a message fails to format.
    pub fn tutorial_reason(
        &self,
        reason: Reason,
        positions: &[u8],
        turned: bool,
        name: &dyn Fn(Tile) -> Option<Name>,
    ) -> Result<String, TextError> {
        let positions_text = self.position_list(positions)?;
        let extra = [("positions", Arg::from(&positions_text))];
        match reason {
            Reason::DirectionalAfter { tile, other } => {
                let id = if turned {
                    "tutorial-reason-directional-after-turned"
                } else {
                    "tutorial-reason-directional-after"
                };
                self.tutorial_tile_message(id, tile, Some(other), None, &extra, name)
            }
            Reason::DirectionalBefore { tile, other } => {
                let id = if turned {
                    "tutorial-reason-directional-before-turned"
                } else {
                    "tutorial-reason-directional-before"
                };
                self.tutorial_tile_message(id, tile, Some(other), None, &extra, name)
            }
            Reason::Vertical { tile, other } => self.tutorial_tile_message(
                "tutorial-reason-vertical",
                tile,
                Some(other),
                None,
                &extra,
                name,
            ),
            Reason::EitherSubject {
                tile,
                first,
                second,
            } => self.tutorial_tile_message(
                "tutorial-reason-either-subject",
                tile,
                Some(first),
                Some(second),
                &extra,
                name,
            ),
            Reason::EitherBranch {
                subject,
                tile,
                other,
            } => self.tutorial_tile_message(
                "tutorial-reason-either-branch",
                tile,
                Some(subject),
                Some(other),
                &extra,
                name,
            ),
            Reason::EitherOther {
                tile,
                first,
                second,
            } => self.tutorial_tile_message(
                "tutorial-reason-either-other",
                tile,
                Some(first),
                Some(second),
                &extra,
                name,
            ),
            Reason::Near { tile, other } => self.tutorial_tile_message(
                "tutorial-reason-near",
                tile,
                Some(other),
                None,
                &extra,
                name,
            ),
            Reason::BetweenMiddle { tile, a, b } => self.tutorial_tile_message(
                "tutorial-reason-between-middle",
                tile,
                Some(a),
                Some(b),
                &extra,
                name,
            ),
            Reason::BetweenOuter { tile, middle, far } => self.tutorial_tile_message(
                "tutorial-reason-between-outer",
                tile,
                Some(middle),
                Some(far),
                &extra,
                name,
            ),
        }
    }

    /// Formats a tutorial [`DeadEnd`] into a localized, capitalized sentence.
    ///
    /// # Errors
    /// Returns a [`TextError`] if a tile has no name or a message fails to format.
    pub fn tutorial_dead_end(
        &self,
        end: DeadEnd,
        turned: bool,
        name: &dyn Fn(Tile) -> Option<Name>,
    ) -> Result<String, TextError> {
        match end {
            DeadEnd::Clue(Clue::Vertical(a, b)) => {
                self.tutorial_tile_message("tutorial-dead-vertical", a, Some(b), None, &[], name)
            }
            DeadEnd::Clue(clue) => {
                let sentence = self.clue_turned(&clue, turned, name)?;
                self.format("tutorial-dead-clue", &[("clue", Arg::from(&sentence))])
                    .map(capitalized)
            }
            DeadEnd::NoPlace(tile) => {
                self.tutorial_tile_message("tutorial-dead-no-place", tile, None, None, &[], name)
            }
        }
    }

    /// Formats why `tile` still fits at `position`, either with witness
    /// placements of the clue's other tiles or noting that the clue does not
    /// rule it out.
    ///
    /// # Errors
    /// Returns a [`TextError`] if a tile has no name or a message fails to format.
    pub fn tutorial_still_fits(
        &self,
        tile: Tile,
        position: u8,
        witness: Option<&[(Tile, u8)]>,
        name: &dyn Fn(Tile) -> Option<Name>,
    ) -> Result<String, TextError> {
        let Some(others) = witness.filter(|w| !w.is_empty()) else {
            return self.tutorial_tile_message(
                "tutorial-not-ruled-out-by-clue",
                tile,
                None,
                None,
                &[],
                name,
            );
        };
        let mut parts = Vec::with_capacity(others.len());
        for &(other, pos) in others {
            let other_name = name(other).ok_or(TextError::UnnamedTile(other))?;
            let phrase = self.tile_phrase("tile-def", &other_name)?;
            parts.push(self.format(
                "tutorial-at-position",
                &[("a", Arg::from(&phrase)), ("position", Arg::from(pos + 1))],
            )?);
        }
        let joined = match parts.as_slice() {
            [only] => only.clone(),
            [first, second] => self.format(
                "tutorial-list-and",
                &[("first", Arg::from(first)), ("second", Arg::from(second))],
            )?,
            many => {
                let (last, rest) = many
                    .split_last()
                    .map_or((String::new(), &[][..]), |(l, r)| (l.clone(), r));
                let first = rest.join(", ");
                self.format(
                    "tutorial-list-and",
                    &[("first", Arg::from(&first)), ("second", Arg::from(&last))],
                )?
            }
        };
        let extra = [
            ("position", Arg::from(position + 1)),
            ("others", Arg::from(&joined)),
        ];
        self.tutorial_tile_message("tutorial-still-fits", tile, None, None, &extra, name)
    }

    /// Formats a tutorial message naming 1, 2, or 3 tiles (`a`, optional `b`
    /// and `c`) with full grammatical case forms and optional extra arguments,
    /// capitalizing the resulting sentence.
    ///
    /// # Errors
    /// Returns a [`TextError`] if a tile has no name or the message fails to format.
    pub fn tutorial_tile_message(
        &self,
        id: &str,
        a: Tile,
        b: Option<Tile>,
        c: Option<Tile>,
        extra: &[(&str, Arg<'_>)],
        name: &dyn Fn(Tile) -> Option<Name>,
    ) -> Result<String, TextError> {
        let mut args = FluentArgs::with_capacity(12 + extra.len());
        let na = name(a).ok_or(TextError::UnnamedTile(a))?;
        args.set("tile", na.text.clone());
        self.add_all_tile_phrases(&mut args, A_KEYS, &na)?;
        if let Some(tb) = b {
            let nb = name(tb).ok_or(TextError::UnnamedTile(tb))?;
            self.add_all_tile_phrases(&mut args, B_KEYS, &nb)?;
        }
        if let Some(tc) = c {
            let nc = name(tc).ok_or(TextError::UnnamedTile(tc))?;
            self.add_all_tile_phrases(&mut args, C_KEYS, &nc)?;
        }
        for (key, value) in extra {
            match value {
                Arg::Text(text) => args.set(*key, text.as_ref()),
                Arg::Number(number) => args.set(*key, *number),
            }
        }
        self.format_args(id, Some(&args)).map(capitalized)
    }

    /// Populates every grammatical case supported by the current locale for
    /// `name` under `keys`.
    fn add_all_tile_phrases(
        &self,
        args: &mut FluentArgs<'_>,
        keys: [&'static str; 5],
        name: &Name,
    ) -> Result<(), TextError> {
        let mut mask = CASE_DEF | CASE_OF | CASE_SO;
        if self.has_message("tile-dat") {
            mask |= CASE_DAT;
        }
        if self.has_message("tile-ins") {
            mask |= CASE_INS;
        }
        self.add_object_phrases(args, keys, mask, name)
    }

    /// One tile in a sentence, by the message `kind` names. The message sees
    /// the name in every form it has, and the gender as `m`, `f` or `n`, or
    /// `e` where an article elides.
    fn tile_phrase(&self, kind: &str, name: &Name) -> Result<String, TextError> {
        let g = match (name.elides, name.gender) {
            (true, _) => "e",
            (false, Gender::Masculine) => "m",
            (false, Gender::Feminine) => "f",
            (false, Gender::Neuter) => "n",
        };
        self.format(
            kind,
            &[
                ("name", Arg::from(name.text.as_str())),
                ("nom", Arg::from(name.forms.nominative.as_str())),
                ("gen", Arg::from(name.forms.genitive.as_str())),
                ("dat", Arg::from(name.forms.dative.as_str())),
                ("ins", Arg::from(name.forms.instrumental.as_str())),
                ("g", Arg::from(g)),
            ],
        )
    }

    /// Formats only the grammatical cases (`{key}`, `{key}_of`, `{key}_dat`,
    /// `{key}_ins`, `{key}_so`) that the target clue message actually references.
    fn add_object_phrases(
        &self,
        args: &mut FluentArgs<'_>,
        keys: [&'static str; 5],
        cases: u8,
        name: &Name,
    ) -> Result<(), TextError> {
        const TABLE: [(u8, usize, &str); 4] = [
            (CASE_DEF, 0, "tile-def"),
            (CASE_OF, 1, "tile-of"),
            (CASE_DAT, 2, "tile-dat"),
            (CASE_INS, 3, "tile-ins"),
        ];
        for (bit, idx, message) in TABLE {
            if cases & bit != 0 {
                if let Some(&key) = keys.get(idx) {
                    args.set(key, self.tile_phrase(message, name)?);
                }
            }
        }
        if cases & CASE_SO != 0 {
            if let Some(&key) = keys.get(4) {
                let so = if russian_takes_so(&name.forms.instrumental) {
                    "yes"
                } else {
                    "no"
                };
                args.set(key, so);
            }
        }
        Ok(())
    }
}

/// True if Russian preposition «с» becomes «со» before `word`: before a
/// sibilant consonant cluster (`с`/`з`/`ш`/`ж`/`щ` + consonant or hard/soft
/// sign, as in «со снежинкой», «со звездой», «со шляпой») or a fleeting-vowel
/// initial cluster (`ль`, `лб`, `лж`, `лг`, `мх`, `мш`, `мн`, `мг`, `мз`,
/// `рт`, `рв`, `рж`, as in «со львом», «со льдом»).
fn russian_takes_so(word: &str) -> bool {
    let mut chars = word.chars().flat_map(char::to_lowercase);
    let (Some(first), Some(second)) = (chars.next(), chars.next()) else {
        return false;
    };
    let is_consonant_or_sign = matches!(
        second,
        'б' | 'в'
            | 'г'
            | 'д'
            | 'ж'
            | 'з'
            | 'й'
            | 'к'
            | 'л'
            | 'м'
            | 'н'
            | 'п'
            | 'р'
            | 'с'
            | 'т'
            | 'ф'
            | 'х'
            | 'ц'
            | 'ч'
            | 'ш'
            | 'щ'
            | 'ъ'
            | 'ь'
    );
    let sibilant_cluster = matches!(first, 'с' | 'з' | 'ш' | 'ж' | 'щ') && is_consonant_or_sign;
    let fleeting_cluster = matches!(
        (first, second),
        ('л', 'ь' | 'б' | 'ж' | 'г') | ('м', 'х' | 'ш' | 'н' | 'г' | 'з') | ('р', 'т' | 'в' | 'ж')
    );
    sibilant_cluster || fleeting_cluster
}

/// The text with its first letter in capitals, for a language whose sentences
/// begin with a name that has no article (Russian "собака" is "Собака").
fn capitalized(text: String) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::{Arg, Text, TextError};
    use zebra_core::clue::Clue;
    use zebra_core::grid::Tile;
    use zebra_core::language::Language;
    use zebra_core::tiles::{builtin, Name};

    const EMOJI_FAMILIES: [&str; 3] = ["animals", "fruit", "food"];

    /// Category 0 is animals, 1 fruit, 2 food.
    fn name_in(language: Language) -> impl Fn(Tile) -> Option<Name> {
        let sets = builtin();
        move |t: Tile| {
            let id = EMOJI_FAMILIES.get(usize::from(t.category))?;
            let family = sets
                .iter()
                .flat_map(|s| s.families.iter())
                .find(|f| f.id == *id)?;
            Some(
                family
                    .tiles
                    .get(usize::from(t.index))?
                    .names
                    .get(language)
                    .clone(),
            )
        }
    }

    fn tile(category: u8, index: u8) -> Tile {
        Tile { category, index }
    }

    fn say(language: Language, clue: Clue) -> String {
        Text::new(language)
            .expect("text")
            .clue(&clue, name_in(language))
            .expect("sentence")
    }

    // Animals: dog 0, cat 1, frog 7. Fruit: apple 0. Food: pizza 0.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn golden_english_sentences() {
        let l = Language::English;
        assert_eq!(
            say(l, Clue::Near(tile(0, 0), tile(0, 1))),
            "The dog is next to the cat."
        );
        assert_eq!(
            say(
                l,
                Clue::Directional {
                    left: tile(0, 0),
                    right: tile(0, 1)
                }
            ),
            "The dog is somewhere to the left of the cat."
        );
        assert_eq!(
            say(l, Clue::Vertical(tile(0, 0), tile(1, 0))),
            "The dog is in the same position as the apple."
        );
        assert_eq!(
            say(
                l,
                Clue::Either {
                    tile: tile(0, 0),
                    first: tile(1, 0),
                    second: tile(1, 1)
                }
            ),
            "The dog is in the same position as either the apple or the banana."
        );
        assert_eq!(
            say(
                l,
                Clue::Between {
                    middle: tile(0, 0),
                    a: tile(1, 0),
                    b: tile(2, 0)
                }
            ),
            "The dog is directly between the apple and the pizza."
        );
        assert_eq!(
            say(
                l,
                Clue::Open {
                    tile: tile(0, 0),
                    position: 2
                }
            ),
            "The dog is in position 3."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_turned_board_reads_above_where_a_wide_one_reads_left() {
        let directional = Clue::Directional {
            left: tile(0, 0),
            right: tile(0, 1),
        };
        for (language, expected) in [
            (Language::English, "The dog is somewhere above the cat."),
            (
                Language::Spanish,
                "El perro está en algún lugar por encima del gato.",
            ),
        ] {
            let text = Text::new(language).expect("text");
            assert_eq!(
                text.clue_turned(&directional, true, name_in(language))
                    .expect("sentence"),
                expected
            );
            // Orientation does not change the other kinds.
            let near = Clue::Near(tile(0, 0), tile(0, 1));
            assert_eq!(
                text.clue_turned(&near, true, name_in(language)),
                text.clue(&near, name_in(language))
            );
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn golden_spanish_sentences() {
        let l = Language::Spanish;
        assert_eq!(
            say(l, Clue::Near(tile(0, 0), tile(0, 1))),
            "El perro está al lado del gato."
        );
        assert_eq!(
            say(
                l,
                Clue::Directional {
                    left: tile(0, 0),
                    right: tile(0, 1)
                }
            ),
            "El perro está en algún lugar a la izquierda del gato."
        );
        assert_eq!(
            say(l, Clue::Vertical(tile(0, 0), tile(1, 0))),
            "El perro está en la misma posición que la manzana."
        );
        assert_eq!(
            say(
                l,
                Clue::Either {
                    tile: tile(0, 0),
                    first: tile(1, 0),
                    second: tile(1, 1)
                }
            ),
            "El perro está en la misma posición que la manzana o el plátano."
        );
        assert_eq!(
            say(
                l,
                Clue::Between {
                    middle: tile(0, 0),
                    a: tile(1, 0),
                    b: tile(2, 0)
                }
            ),
            "El perro está justo entre la manzana y la pizza."
        );
        assert_eq!(
            say(
                l,
                Clue::Open {
                    tile: tile(0, 0),
                    position: 2
                }
            ),
            "El perro está en la posición 3."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn spanish_articles_agree_with_every_gender_pairing() {
        let l = Language::Spanish;
        // masculine -> feminine, feminine -> masculine, feminine -> feminine
        assert_eq!(
            say(l, Clue::Near(tile(0, 0), tile(1, 0))),
            "El perro está al lado de la manzana."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 7), tile(0, 0))),
            "La rana está al lado del perro."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 7), tile(1, 0))),
            "La rana está al lado de la manzana."
        );
    }

    /// The six kinds of clue over the same tiles, and the turned wording.
    /// Animals: dog 0, cat 1, rabbit 3, bear 5, frog 7. Fruit: apple 0,
    /// banana 1, orange 4. Food: pizza 0.
    fn six_sentences(language: Language) -> [String; 7] {
        let text = Text::new(language).expect("text");
        let names = name_in(language);
        let say =
            |clue: &Clue, turned: bool| text.clue_turned(clue, turned, &names).expect("sentence");
        let directional = Clue::Directional {
            left: tile(0, 0),
            right: tile(0, 1),
        };
        [
            say(&Clue::Near(tile(0, 0), tile(0, 1)), false),
            say(&directional, false),
            say(&directional, true),
            say(&Clue::Vertical(tile(0, 0), tile(1, 0)), false),
            say(
                &Clue::Either {
                    tile: tile(0, 0),
                    first: tile(1, 0),
                    second: tile(1, 1),
                },
                false,
            ),
            say(
                &Clue::Between {
                    middle: tile(0, 0),
                    a: tile(1, 0),
                    b: tile(2, 0),
                },
                false,
            ),
            say(
                &Clue::Open {
                    tile: tile(0, 0),
                    position: 2,
                },
                false,
            ),
        ]
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn golden_sentences_in_the_other_languages() {
        for (language, expected) in [
            (
                Language::French,
                [
                    "Le chien est à côté du chat.",
                    "Le chien est quelque part à gauche du chat.",
                    "Le chien est quelque part au-dessus du chat.",
                    "Le chien est dans la même position que la pomme.",
                    "Le chien est dans la même position que la pomme ou la banane.",
                    "Le chien est juste entre la pomme et la pizza.",
                    "Le chien est en position 3.",
                ],
            ),
            (
                Language::German,
                [
                    "Der Hund ist neben der Katze.",
                    "Der Hund ist irgendwo links von der Katze.",
                    "Der Hund ist irgendwo oberhalb von der Katze.",
                    "Der Hund ist in derselben Position wie der Apfel.",
                    "Der Hund ist in derselben Position wie der Apfel oder die Banane.",
                    "Der Hund ist direkt zwischen dem Apfel und der Pizza.",
                    "Der Hund ist in Position 3.",
                ],
            ),
            (
                Language::Portuguese,
                [
                    "O cão está ao lado do gato.",
                    "O cão está em algum lugar à esquerda do gato.",
                    "O cão está em algum lugar acima do gato.",
                    "O cão está na mesma posição que a maçã.",
                    "O cão está na mesma posição que a maçã ou a banana.",
                    "O cão está exatamente entre a maçã e a pizza.",
                    "O cão está na posição 3.",
                ],
            ),
            (
                Language::Russian,
                [
                    "Собака рядом с кошкой.",
                    "Собака где-то слева от кошки.",
                    "Собака где-то выше кошки.",
                    "Собака в той же позиции, что и яблоко.",
                    "Собака в той же позиции, что и яблоко или банан.",
                    "Собака точно между яблоком и пиццей.",
                    "Собака в позиции 3.",
                ],
            ),
        ] {
            assert_eq!(six_sentences(language), expected, "{language:?}");
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn french_articles_elide_and_agree() {
        let l = Language::French;
        // Elision before a vowel, whatever the gender: l'ours, de l'ours, l'orange.
        assert_eq!(
            say(l, Clue::Near(tile(0, 5), tile(0, 0))),
            "L'ours est à côté du chien."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 0), tile(0, 5))),
            "Le chien est à côté de l'ours."
        );
        assert_eq!(
            say(l, Clue::Vertical(tile(0, 0), tile(1, 4))),
            "Le chien est dans la même position que l'orange."
        );
        // Feminine before a consonant and before a vowel.
        assert_eq!(
            say(l, Clue::Near(tile(0, 7), tile(1, 4))),
            "La grenouille est à côté de l'orange."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 7), tile(1, 0))),
            "La grenouille est à côté de la pomme."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn german_names_take_the_case_the_clue_needs() {
        let l = Language::German;
        assert_eq!(
            say(l, Clue::Near(tile(0, 1), tile(0, 0))),
            "Die Katze ist neben dem Hund."
        );
        // A neuter noun, as subject and after "neben".
        assert_eq!(
            say(l, Clue::Near(tile(0, 3), tile(0, 1))),
            "Das Kaninchen ist neben der Katze."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 0), tile(0, 3))),
            "Der Hund ist neben dem Kaninchen."
        );
        // A weak noun takes -n in the dative, but not as the subject.
        assert_eq!(
            say(l, Clue::Near(tile(0, 0), tile(0, 5))),
            "Der Hund ist neben dem Bären."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 5), tile(0, 0))),
            "Der Bär ist neben dem Hund."
        );
        // Weak nouns and adjective-noun tiles across other built-in families.
        let sets = builtin();
        let text = Text::new(l).expect("text");
        let tile_in = |family_id: &str, index: usize| -> Name {
            sets.iter()
                .flat_map(|s| s.families.iter())
                .find(|f| f.id == family_id)
                .expect("family")
                .tiles[index]
                .names
                .german
                .clone()
        };
        let say_pair = |a: Name, b: Name| -> String {
            text.clue(&Clue::Near(tile(0, 0), tile(0, 1)), |t| {
                Some(if t.index == 0 { a.clone() } else { b.clone() })
            })
            .expect("sentence")
        };
        // Occupations: doctor (3), farmer (4).
        assert_eq!(
            say_pair(tile_in("occupations", 3), tile_in("occupations", 4)),
            "Der Arzt ist neben dem Bauern."
        );
        assert_eq!(
            say_pair(tile_in("occupations", 4), tile_in("occupations", 3)),
            "Der Bauer ist neben dem Arzt."
        );
        // Christmas: gift (4), glowing star (7).
        assert_eq!(
            say_pair(tile_in("christmas", 7), tile_in("christmas", 4)),
            "Der leuchtende Stern ist neben dem Geschenk."
        );
        // Moon phases: first quarter (2), waxing gibbous (3), waning gibbous (5), last quarter (6).
        assert_eq!(
            say_pair(tile_in("moon-phases", 2), tile_in("moon-phases", 3)),
            "Das erste Viertel ist neben dem zunehmenden Mond."
        );
        assert_eq!(
            say_pair(tile_in("moon-phases", 3), tile_in("moon-phases", 5)),
            "Der zunehmende Mond ist neben dem abnehmenden Mond."
        );
        assert_eq!(
            say_pair(tile_in("moon-phases", 5), tile_in("moon-phases", 6)),
            "Der abnehmende Mond ist neben dem letzten Viertel."
        );
        assert_eq!(
            say_pair(tile_in("moon-phases", 6), tile_in("moon-phases", 2)),
            "Das letzte Viertel ist neben dem ersten Viertel."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn portuguese_articles_agree_with_every_gender_pairing() {
        let l = Language::Portuguese;
        assert_eq!(
            say(l, Clue::Near(tile(0, 7), tile(0, 0))),
            "A rã está ao lado do cão."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 0), tile(1, 0))),
            "O cão está ao lado da maçã."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 7), tile(1, 0))),
            "A rã está ao lado da maçã."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn russian_names_take_the_case_the_clue_needs() {
        let l = Language::Russian;
        // The first letter is a capital, though the name is not.
        assert_eq!(
            say(l, Clue::Near(tile(0, 5), tile(0, 3))),
            "Медведь рядом с кроликом."
        );
        // Genitive after "слева от", instrumental after "рядом с" and "между".
        assert_eq!(
            say(
                l,
                Clue::Directional {
                    left: tile(0, 5),
                    right: tile(0, 3)
                }
            ),
            "Медведь где-то слева от кролика."
        );
        assert_eq!(
            say(
                l,
                Clue::Between {
                    middle: tile(0, 7),
                    a: tile(0, 5),
                    b: tile(0, 3)
                }
            ),
            "Лягушка точно между медведем и кроликом."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn russian_near_preposition_uses_so_before_clusters() {
        let sets = builtin();
        let text = Text::new(Language::Russian).expect("text");
        let find_russian = |english: &str| -> Name {
            sets.iter()
                .flat_map(|s| s.families.iter())
                .flat_map(|f| f.tiles.iter())
                .find(|t| t.names.english.text == english)
                .unwrap_or_else(|| panic!("missing tile {english}"))
                .names
                .russian
                .clone()
        };
        let near = |a: &str, b: &str| -> String {
            let (na, nb) = (find_russian(a), find_russian(b));
            text.clue(&Clue::Near(tile(0, 0), tile(0, 1)), |t| {
                Some(if t.index == 0 { na.clone() } else { nb.clone() })
            })
            .expect("sentence")
        };
        // Sibilant and fleeting-vowel clusters take «со».
        for (target, expected_tail) in [
            ("snowflake", "рядом со снежинкой."),
            ("elephant", "рядом со слоном."),
            ("star", "рядом со звездой."),
            ("pig", "рядом со свиньёй."),
            ("hat", "рядом со шляпой."),
            ("scorpion", "рядом со скорпионом."),
            ("lion", "рядом со львом."),
            ("peace sign", "рядом со знаком победы."),
            ("syringe", "рядом со шприцем."),
            ("violin", "рядом со скрипкой."),
            ("satellite", "рядом со спутником."),
            ("scooter", "рядом со скутером."),
        ] {
            let sentence = near("dog", target);
            assert!(
                sentence.ends_with(expected_tail),
                "expected {expected_tail:?}, got {sentence:?}"
            );
        }
        // Single sibilant + vowel or non-triggering clusters keep «с».
        for (target, expected_tail) in [
            ("cat", "рядом с кошкой."),
            ("owl", "рядом с совой."),
            ("cheese", "рядом с сыром."),
            ("glowing star", "рядом с сияющей звездой."),
            ("Earth", "рядом с Землёй."),
            ("scarf", "рядом с шарфом."),
            ("doctor", "рядом с врачом."),
            ("onion", "рядом с луковицей."),
            ("bow", "рядом с луком."),
            ("red circle", "рядом с красным кругом."),
            ("blue circle", "рядом с синим кругом."),
        ] {
            let sentence = near("dog", target);
            assert!(
                sentence.ends_with(expected_tail),
                "expected {expected_tail:?}, got {sentence:?}"
            );
        }
        // Between clues do not use «с» / «со».
        let (dog, elephant, lion) = (
            find_russian("dog"),
            find_russian("elephant"),
            find_russian("lion"),
        );
        let between = text
            .clue(
                &Clue::Between {
                    middle: tile(0, 0),
                    a: tile(0, 1),
                    b: tile(0, 2),
                },
                |t| {
                    Some(match t.index {
                        0 => dog.clone(),
                        1 => elephant.clone(),
                        _ => lion.clone(),
                    })
                },
            )
            .expect("sentence");
        assert_eq!(between, "Собака точно между слоном и львом.");
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn interface_strings_exist_in_every_language() {
        for l in Language::ALL {
            let text = Text::new(l).expect("text");
            for id in [
                "title",
                "warning-unknown",
                "won",
                "lost",
                "failure-warning-only",
                "failure-loss-on-fail",
                "failure-quiet",
            ] {
                assert!(!text.message(id).expect(id).is_empty());
            }
        }
    }

    /// Optional grammatical-case tile phrases defined only by languages that use them.
    const OPTIONAL_CASE_MESSAGES: &[&str] = &["tile-dat", "tile-ins"];

    fn message_ids(ftl: &str) -> Vec<&str> {
        ftl.lines()
            .filter(|l| l.starts_with(|c: char| c.is_ascii_lowercase()))
            .filter_map(|l| l.split_once(" =").map(|(id, _)| id))
            .collect()
    }

    // A message that names an argument nobody passes, or a message with a typo
    // in a variable, only fails when it is used. Format every message with
    // every argument the game ever passes, in every language, across plural
    // categories.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_message_formats_in_every_language() {
        let text_names = [
            "name",
            "nom",
            "gen",
            "dat",
            "ins",
            "g",
            "a",
            "a_of",
            "a_dat",
            "a_ins",
            "a_so",
            "b",
            "c",
            "b_of",
            "c_of",
            "b_dat",
            "c_dat",
            "b_ins",
            "c_ins",
            "b_so",
            "c_so",
            "family",
            "tile",
            "tiles",
            "clues",
            "clue",
            "kind",
            "cell",
            "detail",
            "section",
            "topic",
            "what",
            "time",
            "total",
            "first",
            "second",
            "last",
            "label",
            "positions",
            "others",
            "reason",
            "finish",
            "discard",
            "keep",
        ];
        let number_names = [
            "position",
            "positions",
            "categories",
            "percent",
            "count",
            "max",
            "min",
            "wins",
            "losses",
            "sets",
            "tips",
            "needed",
            "available",
            "timed",
            "current",
            "remaining",
            "on",
            "number",
        ];
        for l in Language::ALL {
            let text = Text::new(l).expect("text");
            let ids = message_ids(super::source(l));
            for n in [0_u64, 1, 2, 5] {
                let mut args: Vec<(&str, Arg<'_>)> = text_names
                    .iter()
                    .map(|&name| (name, Arg::from("x")))
                    .collect();
                args.extend(number_names.iter().map(|&name| (name, Arg::from(n))));
                for id in &ids {
                    text.format(id, &args)
                        .unwrap_or_else(|e| panic!("{l:?} {id} ({n}): {e:?}"));
                }
            }
        }
    }

    // Every clue over every pair of tiles of a family reads as a sentence, in
    // every language, both upright and turned: no tile lacks a form, and no
    // sentence is empty.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_clue_over_every_built_in_tile_makes_a_sentence() {
        let sets = builtin();
        for l in Language::ALL {
            let text = Text::new(l).expect("text");
            for set in &sets {
                for family in &set.families {
                    let name = |t: Tile| {
                        family
                            .tiles
                            .get(usize::from(t.index))
                            .map(|d| d.names.get(l).clone())
                    };
                    let count = u8::try_from(family.tiles.len()).expect("small");
                    for a in 0..count {
                        let b = (a + 1) % count;
                        let c = (a + 2) % count;
                        for clue in [
                            Clue::Near(tile(0, a), tile(0, b)),
                            Clue::Directional {
                                left: tile(0, a),
                                right: tile(0, b),
                            },
                            Clue::Vertical(tile(0, a), tile(0, b)),
                            Clue::Either {
                                tile: tile(0, a),
                                first: tile(0, b),
                                second: tile(0, c),
                            },
                            Clue::Between {
                                middle: tile(0, a),
                                a: tile(0, b),
                                b: tile(0, c),
                            },
                            Clue::Open {
                                tile: tile(0, a),
                                position: 0,
                            },
                        ] {
                            for turned in [false, true] {
                                let sentence =
                                    text.clue_turned(&clue, turned, name).expect("sentence");
                                assert!(sentence.ends_with('.'), "{l:?} {sentence}");
                                assert!(
                                    sentence.chars().next().is_some_and(char::is_uppercase),
                                    "{l:?} {sentence}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    // Every message English defines must exist in every other language, and no
    // language may carry orphan keys absent from English (aside from optional
    // grammatical-case tile phrases).
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_language_defines_every_message() {
        let english_ids = message_ids(super::ENGLISH);
        assert!(english_ids.len() > 40);
        for l in Language::ALL {
            let text = Text::new(l).expect("text");
            for id in &english_ids {
                assert!(text.has_message(id), "{l:?} lacks {id}");
            }
            for id in message_ids(super::source(l)) {
                assert!(
                    english_ids.contains(&id) || OPTIONAL_CASE_MESSAGES.contains(&id),
                    "{l:?} defines orphan message {id}"
                );
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn candidate_counts_pluralize_in_every_language() {
        let cell_open = |l: Language, count: usize| {
            Text::new(l)
                .expect("text")
                .format(
                    "cell-open",
                    &[
                        ("family", Arg::from("F")),
                        ("position", Arg::from(1_u8)),
                        ("count", Arg::from(count)),
                    ],
                )
                .expect("cell-open")
        };
        for (l, count, expected) in [
            (Language::English, 0, "F, position 1: 0 candidates."),
            (Language::English, 1, "F, position 1: 1 candidate."),
            (Language::English, 2, "F, position 1: 2 candidates."),
            (Language::Spanish, 0, "F, posición 1: 0 candidatos."),
            (Language::Spanish, 1, "F, posición 1: 1 candidato."),
            (Language::Spanish, 2, "F, posición 1: 2 candidatos."),
            (Language::French, 0, "F, position 1 : 0 candidat."),
            (Language::French, 1, "F, position 1 : 1 candidat."),
            (Language::French, 2, "F, position 1 : 2 candidats."),
            (Language::German, 0, "F, Position 1: 0 Kandidaten."),
            (Language::German, 1, "F, Position 1: 1 Kandidat."),
            (Language::German, 2, "F, Position 1: 2 Kandidaten."),
            (Language::Portuguese, 0, "F, posição 1: 0 candidatos."),
            (Language::Portuguese, 1, "F, posição 1: 1 candidato."),
            (Language::Portuguese, 2, "F, posição 1: 2 candidatos."),
            (Language::Russian, 0, "F, позиция 1: 0 кандидатов."),
            (Language::Russian, 1, "F, позиция 1: 1 кандидат."),
            (Language::Russian, 2, "F, позиция 1: 2 кандидата."),
            (Language::Russian, 5, "F, позиция 1: 5 кандидатов."),
            (Language::Russian, 21, "F, позиция 1: 21 кандидат."),
        ] {
            assert_eq!(cell_open(l, count), expected, "{l:?} ({count})");
        }
        let too_many_open = |l: Language, max: u8| {
            Text::new(l)
                .expect("text")
                .format("setup-error-too-many-open", &[("max", Arg::from(max))])
                .expect("setup-error-too-many-open")
        };
        assert_eq!(
            too_many_open(Language::English, 1),
            "At most 1 open clue fits this board size."
        );
        assert_eq!(
            too_many_open(Language::English, 4),
            "At most 4 open clues fit this board size."
        );
        assert_eq!(
            too_many_open(Language::Russian, 1),
            "Для такого размера поля подходит не более 1 открытой подсказки."
        );
        assert_eq!(
            too_many_open(Language::Russian, 4),
            "Для такого размера поля подходит не более 4 открытых подсказок."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn data_counts_pluralize_in_every_language() {
        let summary = |l: Language, n: u64| {
            Text::new(l)
                .expect("text")
                .format(
                    "data-import-summary",
                    &[
                        ("wins", Arg::from(n)),
                        ("losses", Arg::from(n)),
                        ("sets", Arg::from(n)),
                        ("tips", Arg::from(n)),
                        ("timed", Arg::from(n)),
                    ],
                )
                .expect("summary")
        };
        assert_eq!(
            summary(Language::English, 1),
            "This file holds 1 win, 1 loss, 1 tile set and 1 dismissed tip. Timed puzzles: 1. Applying it replaces your current data."
        );
        assert_eq!(
            summary(Language::English, 2),
            "This file holds 2 wins, 2 losses, 2 tile sets and 2 dismissed tips. Timed puzzles: 2. Applying it replaces your current data."
        );
        assert_eq!(
            summary(Language::German, 1),
            "Diese Datei enthält 1 Sieg, 1 Niederlage, 1 Kachelsatz und 1 ausgeblendeten Tipp. Rätsel mit gemessener Zeit: 1. Wenn du sie anwendest, werden deine aktuellen Daten ersetzt."
        );
        assert_eq!(
            summary(Language::Portuguese, 0),
            "Este arquivo contém 0 vitórias, 0 derrotas, 0 conjuntos de peças e 0 dicas dispensadas. Quebra-cabeças cronometrados: 0. Aplicá-lo substitui seus dados atuais."
        );
        assert_eq!(
            summary(Language::Portuguese, 1),
            "Este arquivo contém 1 vitória, 1 derrota, 1 conjunto de peças e 1 dica dispensada. Quebra-cabeças cronometrados: 1. Aplicá-lo substitui seus dados atuais."
        );
        assert_eq!(
            summary(Language::Russian, 1),
            "В этом файле: 1 победа, 1 поражение, 1 набор фишек, 1 скрытый совет. Решено на время: 1. Применение заменит ваши текущие данные."
        );
        assert_eq!(
            summary(Language::Russian, 2),
            "В этом файле: 2 победы, 2 поражения, 2 набора фишек, 2 скрытых совета. Решено на время: 2. Применение заменит ваши текущие данные."
        );
        assert_eq!(
            summary(Language::Russian, 5),
            "В этом файле: 5 побед, 5 поражений, 5 наборов фишек, 5 скрытых советов. Решено на время: 5. Применение заменит ваши текущие данные."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_built_in_family_has_a_name() {
        for l in Language::ALL {
            let text = Text::new(l).expect("text");
            for set in builtin() {
                for family in &set.families {
                    assert!(text.family_name(&family.id).is_ok(), "{l:?} {}", family.id);
                }
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn an_unnamed_tile_and_a_missing_message_are_errors() {
        let text = Text::new(Language::English).expect("text");
        let clue = Clue::Near(tile(0, 0), tile(0, 1));
        assert_eq!(
            text.clue(&clue, |_| None),
            Err(TextError::UnnamedTile(tile(0, 0)))
        );
        assert!(matches!(
            text.message("nope"),
            Err(TextError::MissingMessage(_))
        ));
    }

    // The sentences come from the message file alone: a made-up language
    // needs no code.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_new_language_needs_only_a_message_file() {
        let ftl = "tile-subject = <{ $name }>\ntile-def = [{ $name }]\ntile-of = ({ $name })\nclue-near = { $a } ~ { $b } ~ { $b_of }\n";
        let text = Text::from_source("tlh", ftl).expect("text");
        let sentence = text
            .clue(
                &Clue::Near(tile(0, 0), tile(0, 1)),
                name_in(Language::English),
            )
            .expect("sentence");
        assert_eq!(sentence, "<dog> ~ [cat] ~ (cat)");
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn bad_sources_are_rejected() {
        assert!(matches!(
            Text::from_source("en", "this is = = not ftl {"),
            Err(TextError::BadSource(_))
        ));
        assert!(matches!(
            Text::from_source("!!", ""),
            Err(TextError::BadSource(_))
        ));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn tutorial_reasons_dead_ends_and_witnesses_format_in_every_language() {
        use zebra_core::tutorial::{DeadEnd, Reason};
        let reasons = [
            Reason::DirectionalAfter {
                tile: tile(0, 0),
                other: tile(1, 0),
            },
            Reason::DirectionalBefore {
                tile: tile(0, 0),
                other: tile(1, 0),
            },
            Reason::Vertical {
                tile: tile(0, 0),
                other: tile(1, 0),
            },
            Reason::EitherSubject {
                tile: tile(0, 0),
                first: tile(1, 0),
                second: tile(1, 1),
            },
            Reason::EitherBranch {
                subject: tile(0, 0),
                tile: tile(1, 0),
                other: tile(1, 1),
            },
            Reason::EitherOther {
                tile: tile(1, 2),
                first: tile(1, 0),
                second: tile(1, 1),
            },
            Reason::Near {
                tile: tile(0, 0),
                other: tile(1, 0),
            },
            Reason::BetweenMiddle {
                tile: tile(0, 0),
                a: tile(1, 0),
                b: tile(2, 0),
            },
            Reason::BetweenOuter {
                tile: tile(1, 0),
                middle: tile(0, 0),
                far: tile(2, 0),
            },
        ];
        let dead_ends = [
            DeadEnd::Clue(Clue::Vertical(tile(0, 0), tile(1, 0))),
            DeadEnd::Clue(Clue::Directional {
                left: tile(0, 0),
                right: tile(1, 0),
            }),
            DeadEnd::NoPlace(tile(0, 0)),
        ];
        for l in Language::ALL {
            let text = Text::new(l).expect("text");
            let names = name_in(l);
            for reason in reasons {
                for positions in [&[0u8][..], &[0, 3][..], &[0, 1, 2][..]] {
                    for turned in [false, true] {
                        let out = text
                            .tutorial_reason(reason, positions, turned, &names)
                            .expect("reason");
                        assert!(
                            out.chars().next().is_some_and(char::is_uppercase),
                            "{l:?} {reason:?}: {out}"
                        );
                        assert!(out.ends_with('.'), "{l:?} {reason:?}: {out}");
                    }
                }
            }
            for end in dead_ends {
                for turned in [false, true] {
                    let out = text
                        .tutorial_dead_end(end, turned, &names)
                        .expect("dead end");
                    assert!(out.ends_with('.'), "{l:?} {end:?}: {out}");
                }
            }
            for witness in [
                None,
                Some(&[(tile(1, 0), 0)][..]),
                Some(&[(tile(1, 0), 0), (tile(1, 1), 2)][..]),
            ] {
                let out = text
                    .tutorial_still_fits(tile(0, 0), 1, witness, &names)
                    .expect("still fits");
                assert!(out.ends_with('.'), "{l:?}: {out}");
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn tutorial_reason_grammar_golden_checks() {
        use zebra_core::tutorial::Reason;
        // Golden checks for turned orientation and German/Russian grammar.
        let en = Text::new(Language::English).expect("en");
        let en_names = name_in(Language::English);
        assert_eq!(
            en.tutorial_reason(
                Reason::DirectionalAfter {
                    tile: tile(1, 0),
                    other: tile(0, 0)
                },
                &[3],
                false,
                &en_names,
            )
            .expect("en"),
            "If the apple were in position 4, the dog would have nowhere to go to its right."
        );
        assert_eq!(
            en.tutorial_reason(
                Reason::DirectionalAfter {
                    tile: tile(1, 0),
                    other: tile(0, 0)
                },
                &[3],
                true,
                &en_names,
            )
            .expect("en turned"),
            "If the apple were in position 4, the dog would have nowhere to go below it."
        );
        let de = Text::new(Language::German).expect("de");
        let de_names = name_in(Language::German);
        // Bear (0, 5) takes weak dative "dem Bären".
        let de_branch = de
            .tutorial_reason(
                Reason::EitherBranch {
                    subject: tile(1, 0),
                    tile: tile(0, 5),
                    other: tile(0, 0),
                },
                &[1],
                false,
                &de_names,
            )
            .expect("de");
        assert!(
            de_branch.contains("dem Bären") && de_branch.contains("dem Hund"),
            "expected German dative in: {de_branch}"
        );
        let ru = Text::new(Language::Russian).expect("ru");
        let ru_names = name_in(Language::Russian);
        // Bear (0, 5) takes genitive "медведя" after "для" and instrumental "медведем".
        let ru_dir = ru
            .tutorial_reason(
                Reason::DirectionalAfter {
                    tile: tile(1, 0),
                    other: tile(0, 5),
                },
                &[3],
                false,
                &ru_names,
            )
            .expect("ru");
        assert!(
            ru_dir.contains("медведя"),
            "expected Russian genitive in: {ru_dir}"
        );
    }
}
