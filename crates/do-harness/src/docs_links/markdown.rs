//! Markdown parsing for the link gate: heading anchors, explicit HTML anchors,
//! and links with their line numbers.
//!
//! Port of `scripts/doc_tools/markdown.py` on `pulldown-cmark` (`CommonMark` plus
//! tables, the same dialect `markdown-it-py` was configured with). A spike
//! compared both parsers over the whole corpus: 658 headings with zero
//! differences and identical link URL sets, so the only visible change is that
//! a link is now reported at its own line instead of at the start of the
//! paragraph that contains it.
//!
//! Fenced and indented code never yields link or heading events, so code
//! samples in documentation cannot contribute anchors or links — the same
//! guarantee the Python parser got by skipping `fence`/`code_block` tokens.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use super::slugger::Slugger;

/// One link or image target from a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedLink {
    /// Destination exactly as written (`./x.md#anchor`, `mailto:…`, …).
    pub raw_url: String,
    /// 1-based line the link starts on.
    pub line: usize,
    /// True for an image (`![alt](src)`).
    pub is_image: bool,
}

/// A parsed document: its anchors and its outbound links.
#[derive(Debug, Default)]
pub struct MarkdownDocument {
    /// Anchor names `GitHub` would (or does) expose: heading slugs plus explicit
    /// HTML `name`/`id` attributes.
    pub anchors: std::collections::HashSet<String>,
    /// Every link and image in document order.
    pub links: Vec<ParsedLink>,
}

/// Parses one document's text.
#[must_use]
pub fn parse(content: &str) -> MarkdownDocument {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    let line_index = LineIndex::new(content);
    let mut document = MarkdownDocument::default();
    let mut slugger = Slugger::default();
    let mut heading: Option<String> = None;
    for (event, range) in Parser::new_ext(content, options).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { .. }) => heading = Some(String::new()),
            Event::End(TagEnd::Heading(_)) => {
                if let Some(text) = heading.take() {
                    document.anchors.insert(slugger.slug(&text));
                }
            }
            Event::Start(Tag::Link { dest_url, .. }) => document.links.push(ParsedLink {
                raw_url: dest_url.to_string(),
                line: line_index.line_of(range.start),
                is_image: false,
            }),
            Event::Start(Tag::Image { dest_url, .. }) => document.links.push(ParsedLink {
                raw_url: dest_url.to_string(),
                line: line_index.line_of(range.start),
                is_image: true,
            }),
            // Text and inline code build the heading's slug; an image's alt
            // text arrives as text, which is what the reference parser used.
            Event::Text(text) | Event::Code(text) => {
                if let Some(buffer) = heading.as_mut() {
                    buffer.push_str(&text);
                }
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                for anchor in html_anchors(&html) {
                    document.anchors.insert(anchor);
                }
            }
            _ => {}
        }
    }
    document
}

/// Byte offsets of every line start, for offset → line lookup.
struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    fn new(content: &str) -> Self {
        let mut starts = vec![0];
        for (offset, byte) in content.bytes().enumerate() {
            if byte == b'\n' {
                starts.push(offset + 1);
            }
        }
        Self { starts }
    }

    fn line_of(&self, offset: usize) -> usize {
        match self.starts.binary_search(&offset) {
            Ok(index) => index + 1,
            Err(index) => index,
        }
    }
}

/// Explicit anchor names from raw HTML: `<a name="x">` and any element's `id`.
///
/// Comments are dropped first and only real tags are scanned, so prose, inline
/// code, and fenced examples can never contribute an anchor. The attribute
/// matcher rejects a suffix match (`data-id="x"` is not `id="x"`).
pub fn html_anchors(html: &str) -> Vec<String> {
    let mut found = Vec::new();
    for tag in tags(&strip_comments(html)) {
        for (name, value) in attributes(tag) {
            if name.eq_ignore_ascii_case("name") || name.eq_ignore_ascii_case("id") {
                found.push(value.to_owned());
            }
        }
    }
    found
}

/// Drops `<!-- … -->` spans, including multi-line ones.
fn strip_comments(html: &str) -> String {
    let bytes = html.as_bytes();
    let mut out = String::with_capacity(html.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index..].starts_with(b"<!--") {
            match html[index..].find("-->") {
                Some(end) => index += end + 3,
                None => break,
            }
        } else {
            let character = html[index..].chars().next().unwrap_or_default();
            out.push(character);
            index += character.len_utf8();
        }
    }
    out
}

/// Every `<name …>` tag body, in order.
fn tags(html: &str) -> Vec<&str> {
    let bytes = html.as_bytes();
    let mut bodies = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'<' && bytes.get(index + 1).is_some_and(u8::is_ascii_alphabetic) {
            if let Some(end) = html[index..].find('>') {
                bodies.push(&html[index + 1..index + end]);
                index += end + 1;
                continue;
            }
        }
        index += html[index..].chars().next().map_or(1, char::len_utf8);
    }
    bodies
}

/// `name="value"` pairs inside one tag body.
fn attributes(tag: &str) -> Vec<(&str, &str)> {
    let bytes = tag.as_bytes();
    let mut pairs = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        // An attribute name starts after whitespace or the tag name.
        if !(bytes[index].is_ascii_alphanumeric() || bytes[index] == b'-' || bytes[index] == b'_') {
            index += 1;
            continue;
        }
        let name_start = index;
        while index < bytes.len()
            && (bytes[index].is_ascii_alphanumeric()
                || bytes[index] == b'-'
                || bytes[index] == b'_')
        {
            index += 1;
        }
        let name = &tag[name_start..index];
        let mut cursor = index;
        while cursor < bytes.len() && bytes[cursor] == b' ' {
            cursor += 1;
        }
        if bytes.get(cursor) != Some(&b'=') {
            continue;
        }
        cursor += 1;
        while cursor < bytes.len() && bytes[cursor] == b' ' {
            cursor += 1;
        }
        let Some(quote) = bytes
            .get(cursor)
            .copied()
            .filter(|b| *b == b'"' || *b == b'\'')
        else {
            continue;
        };
        let value_start = cursor + 1;
        let Some(relative_end) = tag[value_start..].find(char::from(quote)) else {
            continue;
        };
        pairs.push((name, &tag[value_start..value_start + relative_end]));
        index = value_start + relative_end + 1;
    }
    pairs
}
