//! The `<!-- example: … -->` marker above a documented code fence.
//!
//! Port of the marker half of `scripts/doc_tools/examples.py`. The grammar is
//! fixed — `<!-- example: [id=]<id> classification=<class> [reason="…"]
//! [fixture=<id>] -->`, case-insensitive — so it is parsed by hand rather than
//! with a regex engine the rest of the harness does not carry.
//!
//! Two rules make the marker a contract instead of a comment: the
//! classification must be one of four known values, and anything that is not
//! `executable` must state a `reason`, because "we deliberately do not run
//! this" is a decision that has to be written down.

/// What an example block promises.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    /// Runs against a fixture in the manifest.
    Executable,
    /// Only syntax-checked: a config or JSON payload, never executed.
    ParserCheckOnly,
    /// Shows a shape; nothing is checked beyond the marker being well formed.
    Illustrative,
    /// A past artifact kept for the record.
    Historical,
}

impl Classification {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "executable" => Some(Self::Executable),
            "parser-check-only" => Some(Self::ParserCheckOnly),
            "illustrative" => Some(Self::Illustrative),
            "historical" => Some(Self::Historical),
            _ => None,
        }
    }

    /// True when the block must carry a `reason`.
    #[must_use]
    pub fn needs_reason(self) -> bool {
        self != Self::Executable
    }
}

/// One parsed marker.
#[derive(Debug, Clone)]
pub struct Marker {
    /// The example id (`id=` prefix optional, as in the reference grammar).
    pub id: String,
    /// What the block promises.
    pub classification: Classification,
    /// The fixture to run, defaulting to the example id.
    pub fixture: String,
}

/// Scans one line for a marker.
///
/// Returns `None` when the line does not *structurally* match the grammar,
/// `Some(Err)` when it matches but breaks a rule, and `Some(Ok)` for a valid
/// marker. The distinction is the reference implementation's: a document that
/// quotes the grammar itself (`classification=<class>`, `example: ...`) is
/// prose, while a marker with a real value and an unknown classification is a
/// finding. A fence whose marker was misspelled is still caught downstream —
/// the fence then has no marker and reports as an unclassified CLI block.
#[must_use]
pub fn parse(line: &str) -> Option<Result<Marker, String>> {
    let open = line.find("<!--")?;
    let rest = &line[open + 4..];
    let (body, _) = rest.split_once("-->")?;
    let trimmed = body.trim_start();
    let keyword = trimmed.get(.."example:".len())?;
    if !keyword.eq_ignore_ascii_case("example:") {
        return None;
    }
    parse_argument(&trimmed["example:".len()..])
}

/// `[A-Za-z0-9_-]+`, the character class the reference grammar allows in an id,
/// a classification value, and a fixture name.
fn is_simple(value: &str) -> bool {
    !value.is_empty()
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == '-'
        })
}

/// Parses `[id=]<id> classification=<class> [reason="…"] [fixture=<id>]`.
///
/// `None` when the argument is not the grammar at all.
fn parse_argument(argument: &str) -> Option<Result<Marker, String>> {
    let mut cursor = Cursor::new(argument);
    let first = cursor.token();
    // The `id=` prefix is optional and case-insensitive; the value follows it
    // in the same token (`id=foo`) — never as a separate token.
    let id = if first
        .get(..3)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("id="))
    {
        first[3..].to_owned()
    } else {
        first
    };
    if !is_simple(&id) {
        return None;
    }
    cursor.skip_spaces();
    let classification_token = cursor.token();
    let classification_value = classification_token
        .to_lowercase()
        .strip_prefix("classification=")?
        .to_owned();
    if !is_simple(&classification_value) {
        return None;
    }
    let Some(classification) = Classification::parse(&classification_value) else {
        return Some(Err(format!(
            "Invalid classification '{classification_value}' for example '{id}'. \
             Allowed: [\"executable\", \"historical\", \"illustrative\", \"parser-check-only\"]"
        )));
    };
    let mut reason = None;
    let mut fixture = None;
    loop {
        cursor.skip_spaces();
        if cursor.at_end() {
            break;
        }
        let token = cursor.token();
        let lowered = token.to_lowercase();
        if lowered.starts_with("reason=") {
            match cursor.quoted_after(&token["reason=".len()..]) {
                Ok(value) => reason = Some(value),
                Err(_) => return None,
            }
        } else if lowered.starts_with("fixture=") {
            let value = token["fixture=".len()..].to_owned();
            if !is_simple(&value) {
                return None;
            }
            fixture = Some(value);
        } else {
            return None;
        }
    }
    if classification.needs_reason() && reason.as_deref().is_none_or(|text| text.trim().is_empty())
    {
        return Some(Err(format!(
            "Non-executable example '{id}' [{classification_value}] must specify a non-empty reason"
        )));
    }
    Some(Ok(Marker {
        fixture: fixture.unwrap_or_else(|| id.clone()),
        id,
        classification,
    }))
}

/// A byte cursor over the marker argument, so quoting is handled once.
struct Cursor<'a> {
    text: &'a str,
    index: usize,
}

impl<'a> Cursor<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, index: 0 }
    }

    fn skip_spaces(&mut self) {
        while self
            .text
            .as_bytes()
            .get(self.index)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.index += 1;
        }
    }

    fn at_end(&self) -> bool {
        self.index >= self.text.len()
    }

    fn token(&mut self) -> String {
        self.skip_spaces();
        let rest = &self.text[self.index..];
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let token = &rest[..end];
        self.index += end;
        token.to_owned()
    }

    /// Reads a quoted value: the token may already hold the opening quote with
    /// the value attached, or the value may follow a space.
    fn quoted_after(&mut self, attached: &str) -> Result<String, String> {
        let mut remaining = attached.trim().to_owned();
        if remaining.is_empty() {
            self.skip_spaces();
            remaining = self.token();
        }
        let Some(quote) = remaining.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            return Err(format!(
                "example marker reason must be quoted, found '{remaining}'"
            ));
        };
        let body = &remaining[quote.len_utf8()..];
        if let Some(end) = body.find(quote) {
            return Ok(body[..end].to_owned());
        }
        // The value spans spaces: consume until the closing quote, then leave
        // the cursor after it.
        let mut collected = body.to_owned();
        while !self.at_end() {
            let next = self.token();
            collected.push(' ');
            if let Some(end) = next.find(quote) {
                collected.push_str(&next[..end]);
                return Ok(collected);
            }
            collected.push_str(&next);
        }
        Err("example marker reason quote is not closed".to_owned())
    }
}
