//! References in the body to files that don't exist: relative Markdown links (`[notes](docs/notes.md)`) and `@path`
//! references, outside code. Each broken one is one issue with every place it is written, so the editor can
//! underline them. Paths resolve as Claude Code resolves imports: from the file's folder, `~/` from home.

use std::path::Path;

use percent_encoding::percent_decode_str;

use super::Subject;
use crate::detail::facts::{Issue, Severity, TextRange};
use crate::edits::draft::BODY_FIELD;
use crate::scan::imports::{at_references, code_free_lines, target_of};

/// More references than this aren't looked up.
const MAX_REFERENCES: usize = 200;

/// A reference as written, and the byte ranges where the body has it.
struct Reference {
    text: String,
    spans: Vec<(usize, usize)>,
}

pub fn issues(subject: &Subject, home: &Path) -> Vec<Issue> {
    let Some(dir) = subject.path.and_then(Path::parent) else {
        return Vec::new();
    };
    find(subject.body, !subject.imports_reported)
        .into_iter()
        .take(MAX_REFERENCES)
        .filter(|reference| !exists(&reference.text, dir, home))
        .map(|reference| {
            let line = line_of(subject.body, reference.spans[0].0);
            let mut issue = Issue::new(
                Severity::Warning,
                Some(BODY_FIELD),
                format!(
                    "Broken reference: {} doesn't exist (line {line})",
                    reference.text
                ),
            );
            issue.ranges = reference
                .spans
                .iter()
                .map(|&(from, to)| TextRange {
                    from: utf16_offset(subject.body, from),
                    to: utf16_offset(subject.body, to),
                })
                .collect();
            issue
        })
        .collect()
}

/// The file part of a link: without `#heading` or `?query`, `%20` decoded.
fn file_part(reference: &str) -> String {
    let end = reference.find(['#', '?']).unwrap_or(reference.len());
    percent_decode_str(&reference[..end])
        .decode_utf8_lossy()
        .into_owned()
}

fn exists(reference: &str, dir: &Path, home: &Path) -> bool {
    let file = file_part(reference);
    file.is_empty() || target_of(&file, dir, home).exists()
}

/// The references in `body` in order of first appearance, each once with all its places; `@` references only
/// with `with_imports`.
fn find(body: &str, with_imports: bool) -> Vec<Reference> {
    let mut found: Vec<Reference> = Vec::new();
    let mut add = |text: &str, start: usize| {
        let span = (start, start + text.len());
        match found.iter_mut().find(|known| known.text == text) {
            Some(known) => known.spans.push(span),
            None => found.push(Reference {
                text: text.to_string(),
                spans: vec![span],
            }),
        }
    };
    for (offset, line) in code_free_lines(body) {
        for (start, text) in links(&line) {
            add(text, offset + start);
        }
        if with_imports {
            for (start, text) in at_references(&line) {
                add(text, offset + start);
            }
        }
    }
    found
}

/// `](target)` of links and images whose target is a path: not a URL, not an anchor, not `<…>`.
fn links(line: &str) -> Vec<(usize, &str)> {
    line.match_indices("](")
        .filter_map(|(index, _)| {
            let start = index + 2;
            let rest = &line[start..];
            let end = rest.find(|c: char| c == ')' || c.is_whitespace())?;
            let target = &rest[..end];
            (!target.is_empty() && !target.starts_with(['#', '<']) && !has_scheme(target))
                .then_some((start, target))
        })
        .collect()
}

/// `mailto:`, `https:`: a scheme of letters before a colon.
fn has_scheme(target: &str) -> bool {
    target.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
    })
}

/// The 1-based line of the byte `offset`.
fn line_of(body: &str, offset: usize) -> usize {
    body[..offset].matches('\n').count() + 1
}

fn utf16_offset(body: &str, byte: usize) -> u32 {
    u32::try_from(body[..byte].encode_utf16().count()).unwrap_or(u32::MAX)
}
