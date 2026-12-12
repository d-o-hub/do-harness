//! The line-oriented classification the magic-numbers rule rests on.
//!
//! Kept beside the command rather than in its module so each file stays under
//! the repository's LOC ceiling. The rules are the reference scanner's exactly:
//! `//` comments, string/char/raw-string literals, and `#[…]` attribute spans
//! are blanked before numeric tokens are read, `\d+(?:\.\d+)?` and the
//! radix-prefixed forms are the only tokens, and a token touching an identifier
//! character, a field access, or a `$` is not free-standing.

use super::Finding;

/// Conventional values: indices, increments, small counts, success codes.
const ALLOWED_VALUES: [&str; 6] = ["0", "1", "2", "0.0", "1.0", "2.0"];

/// `line.find("'", index + 1, index + 4)`: a char literal is at most two
/// characters plus its closing quote.
const CHAR_LITERAL_WINDOW: usize = 4;

/// `0o`/`0b`/`0x` prefix width.
const RADIX_PREFIX_WIDTH: usize = 2;

/// Characters before a raw string's content: the `r` and the opening quote.
const RAW_OPENER_WIDTH: usize = 2;

/// U+0085 NEXT LINE, a line break in `str.splitlines()`.
const NEXT_LINE: u32 = 0x85;

/// U+2028 LINE SEPARATOR, a line break in `str.splitlines()`.
const LINE_SEPARATOR: u32 = 0x2028;

/// U+2029 PARAGRAPH SEPARATOR, a line break in `str.splitlines()`.
const PARAGRAPH_SEPARATOR: u32 = 0x2029;

/// Finds the unreblessed findings in one source text.
pub(super) fn findings_in(source: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut inside_literal = false;
    let mut raw_terminator: Option<Vec<char>> = None;

    for (offset, line) in split_lines(source).iter().enumerate() {
        let chars: Vec<char> = line.chars().collect();

        if let Some(terminator) = raw_terminator.take() {
            if let Some(close) = find_sequence(&chars, &terminator, 0) {
                let rest = &chars[close + terminator.len()..];
                raw_terminator = find_unclosed_raw_string(rest);
            } else {
                raw_terminator = Some(terminator);
            }
            continue;
        }

        if inside_literal {
            inside_literal = chars.iter().filter(|c| **c == '"').count() % 2 == 0;
            continue;
        }

        if let Some(terminator) = find_unclosed_raw_string(&chars) {
            raw_terminator = Some(terminator);
            continue;
        }

        if declares_constant(&chars) {
            continue;
        }

        let (stripped, ends_inside) = strip_comments_and_literals(&chars);
        inside_literal = ends_inside;
        for literal in numeric_literals(&stripped) {
            if !ALLOWED_VALUES.contains(&literal.as_str()) {
                found.push(Finding {
                    line: offset + 1,
                    literal,
                });
            }
        }
    }
    found
}

/// `str.splitlines()`: `\n`, `\r`, `\r\n`, `\v`, `\f`, `\x1c`–`\x1e`, `\x85`,
/// U+2028, and U+2029 all separate lines, and a trailing separator adds no
/// empty final line.
pub(super) fn split_lines(source: &str) -> Vec<String> {
    let chars: Vec<char> = source.chars().collect();
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];
        if is_line_break(character) {
            lines.push(std::mem::take(&mut current));
            if character == '\r' && chars.get(index + 1) == Some(&'\n') {
                index += 1;
            }
        } else {
            current.push(character);
        }
        index += 1;
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn is_line_break(character: char) -> bool {
    matches!(
        character,
        '\n' | '\r' | '\u{000b}' | '\u{000c}' | '\u{001c}' | '\u{001d}' | '\u{001e}'
    ) || character as u32 == NEXT_LINE
        || character as u32 == LINE_SEPARATOR
        || character as u32 == PARAGRAPH_SEPARATOR
}

/// Locates `needle` in `haystack` at or after `from`.
fn find_sequence(haystack: &[char], needle: &[char], from: usize) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    (from..=haystack.len() - needle.len())
        .find(|start| haystack[*start..*start + needle.len()] == *needle)
}

/// The closing delimiter for a raw string with `hashes` `#` characters.
fn raw_terminator(hashes: usize) -> Vec<char> {
    let mut terminator = Vec::with_capacity(hashes + 1);
    terminator.push('"');
    terminator.extend(std::iter::repeat_n('#', hashes));
    terminator
}

/// The earliest raw-string opener at or after `from`: `(index of r, hashes)`.
///
/// Mirrors `(?<![a-zA-Z0-9_])r(#*)"` — the lookbehind is ASCII-only in the
/// reference scanner, so a non-ASCII letter before the `r` still opens one.
fn raw_opener(line: &[char], from: usize) -> Option<(usize, usize)> {
    let mut index = from;
    while index < line.len() {
        if line[index] == 'r' {
            let bounded =
                index == 0 || !(line[index - 1].is_ascii_alphanumeric() || line[index - 1] == '_');
            if bounded {
                let mut hashes = 0;
                let mut cursor = index + 1;
                while cursor < line.len() && line[cursor] == '#' {
                    hashes += 1;
                    cursor += 1;
                }
                if cursor < line.len() && line[cursor] == '"' {
                    return Some((index, hashes));
                }
            }
        }
        index += 1;
    }
    None
}

/// The closing delimiter when `line` opens a raw string it never closes.
fn find_unclosed_raw_string(line: &[char]) -> Option<Vec<char>> {
    let mut index = 0;
    while let Some((start, hashes)) = raw_opener(line, index) {
        let terminator = raw_terminator(hashes);
        let content_start = start + hashes + RAW_OPENER_WIDTH;
        match find_sequence(line, &terminator, content_start) {
            Some(close) => index = close + terminator.len(),
            None => return Some(terminator),
        }
    }
    None
}

/// Index just past a raw string that starts at `start`, or `None` if unclosed.
///
/// A `start` that is not actually a raw-string opener returns `start + 1`, which
/// the caller treats as "not a raw string after all".
fn skip_raw_string(line: &[char], start: usize) -> Option<usize> {
    let mut index = start + 1;
    let mut hashes = 0;
    while index < line.len() && line[index] == '#' {
        hashes += 1;
        index += 1;
    }
    if index >= line.len() || line[index] != '"' {
        return Some(start + 1);
    }
    let terminator = raw_terminator(hashes);
    find_sequence(line, &terminator, index + 1).map(|close| close + terminator.len())
}

/// Index just past the string literal, or `None` when it runs past this line.
fn skip_string(line: &[char], start: usize) -> Option<usize> {
    let mut index = start + 1;
    while index < line.len() {
        if line[index] == '\\' {
            index += 2;
            continue;
        }
        if line[index] == '"' {
            return Some(index + 1);
        }
        index += 1;
    }
    None
}

/// Index of the closing quote of a char literal opened at `start`, if any.
fn char_literal_end(line: &[char], start: usize) -> Option<usize> {
    let stop = (start + CHAR_LITERAL_WINDOW).min(line.len());
    (start + 1..stop).find(|index| line[*index] == '\'')
}

/// Pushes `count` spaces so column positions stay intact.
fn blank_into(out: &mut Vec<char>, count: usize) {
    out.extend(std::iter::repeat_n(' ', count));
}

/// Returns `line` blanked out, plus whether it ends inside a string literal.
///
/// A multi-line literal (a `"\n…"` panic message, a raw string) continues on
/// the next line, where a naive line scanner would read its contents as code.
fn strip_comments_and_literals(line: &[char]) -> (Vec<char>, bool) {
    let mut out = Vec::with_capacity(line.len());
    let mut index = 0;
    while index < line.len() {
        if line[index] == '/' && line.get(index + 1) == Some(&'/') {
            break;
        }
        let character = line[index];
        if character == 'r' && index + 1 < line.len() && matches!(line[index + 1], '"' | '#') {
            match skip_raw_string(line, index) {
                None => {
                    blank_into(&mut out, line.len() - index);
                    return (out, true);
                }
                Some(end) if end != index + 1 => {
                    blank_into(&mut out, end - index);
                    index = end;
                    continue;
                }
                Some(_) => {}
            }
        }
        if character == '"' {
            match skip_string(line, index) {
                None => {
                    blank_into(&mut out, line.len() - index);
                    return (out, true);
                }
                Some(end) => {
                    blank_into(&mut out, end - index);
                    index = end;
                    continue;
                }
            }
        }
        if character == '\'' {
            if let Some(close) = char_literal_end(line, index) {
                blank_into(&mut out, close + 1 - index);
                index = close + 1;
                continue;
            }
        }
        if character == '#' && line.get(index + 1) == Some(&'[') {
            if let Some(close) = find_sequence(line, &[']'], index) {
                blank_into(&mut out, close + 1 - index);
                index = close + 1;
                continue;
            }
        }
        out.push(character);
        index += 1;
    }
    (out, false)
}

/// `\b(?:const|static)\s+[A-Z_][A-Z0-9_]*\s*:` — where a value earns its name.
fn declares_constant(line: &[char]) -> bool {
    for keyword in ["const", "static"] {
        let keyword_chars: Vec<char> = keyword.chars().collect();
        let mut index = 0;
        while let Some(start) = find_sequence(line, &keyword_chars, index) {
            let bounded = start == 0 || !is_word(line[start - 1]);
            let after = start + keyword_chars.len();
            if bounded && line.get(after).is_some_and(|c| c.is_whitespace()) {
                let mut cursor = after;
                while line.get(cursor).is_some_and(|c| c.is_whitespace()) {
                    cursor += 1;
                }
                let name_start = cursor;
                if name_start < line.len()
                    && (line[name_start].is_ascii_uppercase() || line[name_start] == '_')
                {
                    cursor = name_start + 1;
                    while line
                        .get(cursor)
                        .is_some_and(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
                    {
                        cursor += 1;
                    }
                    while line.get(cursor).is_some_and(|c| c.is_whitespace()) {
                        cursor += 1;
                    }
                    if line.get(cursor) == Some(&':') {
                        return true;
                    }
                }
            }
            index = start + 1;
        }
    }
    false
}

fn is_word(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// Numeric literal tokens in `line`, in order.
fn numeric_literals(line: &[char]) -> Vec<String> {
    let mut literals = Vec::new();
    let mut index = 0;
    while index < line.len() {
        if line[index].is_ascii_digit() && (index == 0 || !is_token_prefix(line[index - 1])) {
            let (end, token) = parse_number(line, index);
            if line.get(end).is_none_or(|next| !is_token_suffix(*next)) {
                literals.push(token);
                index = end;
                continue;
            }
        }
        index += 1;
    }
    literals
}

/// `(?<![\w.$])`: a literal cannot start inside an identifier, a field access,
/// or a macro metavariable.
fn is_token_prefix(character: char) -> bool {
    is_word(character) || matches!(character, '.' | '$')
}

/// `(?![\w.])`: a literal cannot continue into an identifier or a field access.
fn is_token_suffix(character: char) -> bool {
    is_word(character) || character == '.'
}

/// Parses the literal at `start`: radix-prefixed, decimal, or float.
fn parse_number(line: &[char], start: usize) -> (usize, String) {
    if line[start] == '0'
        && start + 1 < line.len()
        && matches!(line[start + 1], 'o' | 'O' | 'b' | 'B' | 'x' | 'X')
    {
        let mut end = start + RADIX_PREFIX_WIDTH;
        while end < line.len() && (line[end].is_ascii_hexdigit() || line[end] == '_') {
            end += 1;
        }
        if end > start + RADIX_PREFIX_WIDTH {
            return (end, line[start..end].iter().collect());
        }
    }
    let mut end = start;
    while end < line.len() && line[end].is_ascii_digit() {
        end += 1;
    }
    if end + 1 < line.len() && line[end] == '.' && line[end + 1].is_ascii_digit() {
        end += 1;
        while end < line.len() && line[end].is_ascii_digit() {
            end += 1;
        }
    }
    (end, line[start..end].iter().collect())
}
