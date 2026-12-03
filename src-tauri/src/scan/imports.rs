//! `@path` imports of CLAUDE.md files, rules and memory notes, resolved the way Claude Code follows them: relative
//! to the importing file, `~/` from the home folder, at most `MAX_IMPORT_HOPS` deep, never in a circle.

use std::io;
use std::path::{Component, Path, PathBuf};

use super::Scan;
use super::files::read_file;
use super::item::{Import, ImportState, Problem, ProblemKind};

/// Claude Code follows imports this many hops deep.
pub const MAX_IMPORT_HOPS: usize = 5;

/// Files read below one starting file. Files that import each other multiply with every hop; past this the rest
/// is left unread.
const MAX_IMPORTS_PER_FILE: usize = 500;

const STOP_CHARS: &[char] = &['`', '"', '\'', '<', '>', '(', ')'];
const TRAILING_PUNCTUATION: &[char] = &['.', ',', ';', ':', '!', '?'];

/// The `@path` references in `text`, in order, each once. A reference needs a `/` or a file extension, so
/// `@mentions` and e-mail addresses don't count; neither does anything in code spans or fenced blocks.
pub fn find_imports(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (_, line) in code_free_lines(text) {
        for (_, reference) in at_references(&line) {
            if !found.iter().any(|known| known == reference) {
                found.push(reference.to_string());
            }
        }
    }
    found
}

/// The `@path` references in `line` with their byte offsets: an `@` at the start or after a space or `(`,
/// followed by a path (`is_path`).
pub(crate) fn at_references(line: &str) -> Vec<(usize, &str)> {
    let mut previous = ' ';
    let mut found = Vec::new();
    for (index, c) in line.char_indices() {
        if c == '@' && (previous.is_whitespace() || previous == '(') {
            let reference = reference_at(&line[index + 1..]);
            if is_path(reference) {
                found.push((index + 1, reference));
            }
        }
        previous = c;
    }
    found
}

/// The lines of `text` outside fenced blocks, each with its byte offset in `text`; code spans become spaces byte
/// for byte, so offsets into a line stay offsets into `text`.
pub(crate) fn code_free_lines(text: &str) -> Vec<(usize, String)> {
    let mut fence: Option<&str> = None;
    let mut lines = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let trimmed = line.trim_start();
        let marker = ["```", "~~~"]
            .into_iter()
            .find(|marker| trimmed.starts_with(marker));
        match (fence, marker) {
            (None, Some(marker)) => fence = Some(marker),
            (Some(open), Some(marker)) if open == marker => fence = None,
            (None, None) => lines.push((start, blank_code_spans(line))),
            _ => {}
        }
    }
    lines
}

/// `line` with its code spans as spaces, byte for byte: a run of backticks opens a span that only a run of the same
/// length closes (``` `` a ` b `` ``` is one span); an unclosed span runs to the end of the line.
fn blank_code_spans(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut blanked = bytes.to_vec();
    let mut open: Option<usize> = None;
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'`' {
            if open.is_some() {
                blanked[index] = b' ';
            }
            index += 1;
            continue;
        }
        let run = bytes[index..]
            .iter()
            .take_while(|&&byte| byte == b'`')
            .count();
        blanked[index..index + run].fill(b' ');
        open = match open {
            None => Some(run),
            Some(length) if length == run => None,
            still_open => still_open,
        };
        index += run;
    }
    // Only ASCII bytes became spaces, and a multi-byte character is blanked whole or not at all.
    String::from_utf8(blanked).unwrap_or_default()
}

fn reference_at(rest: &str) -> &str {
    let end = rest
        .find(|c: char| c.is_whitespace() || STOP_CHARS.contains(&c))
        .unwrap_or(rest.len());
    rest[..end].trim_end_matches(TRAILING_PUNCTUATION)
}

fn is_path(reference: &str) -> bool {
    if reference.is_empty() {
        return false;
    }
    if reference.contains('/') {
        return true;
    }
    reference.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty() && !ext.is_empty() && ext.chars().all(|c| c.is_ascii_alphanumeric())
    })
}

/// The imports of `file` (whose text is `text`), recursively; broken ones are recorded as problems of `item`.
pub(super) fn resolve(
    file: &Path,
    text: &str,
    home: &Path,
    item: &str,
    scan: &mut Scan,
) -> Vec<Import> {
    let mut resolver = Resolver {
        home,
        item,
        scan,
        chain: vec![normalize(file)],
        reads_left: MAX_IMPORTS_PER_FILE,
    };
    resolver.imports_of(file, text, 0)
}

struct Resolver<'a> {
    home: &'a Path,
    item: &'a str,
    scan: &'a mut Scan,
    /// The files from the start down to the one being read, so a circle is noticed.
    chain: Vec<PathBuf>,
    reads_left: usize,
}

impl Resolver<'_> {
    /// The imports of `file`, which sits `hops` imports below the start.
    fn imports_of(&mut self, file: &Path, text: &str, hops: usize) -> Vec<Import> {
        let dir = file.parent().unwrap_or(Path::new("/"));
        find_imports(text)
            .into_iter()
            .filter_map(|reference| {
                let target = normalize(&target_of(&reference, dir, self.home));
                (!self.chain.contains(&target)).then(|| self.import(file, reference, target, hops))
            })
            .collect()
    }

    /// `reference` in `file`, read from `target` with its own imports.
    fn import(&mut self, file: &Path, reference: String, target: PathBuf, hops: usize) -> Import {
        let mut import = Import {
            reference,
            path: target,
            state: ImportState::Loaded,
            text: String::new(),
            imports: Vec::new(),
        };
        let reference = &import.reference;
        if hops + 1 > MAX_IMPORT_HOPS {
            import.state = ImportState::TooDeep;
            self.broken(
                file,
                format!("`@{reference}` isn't loaded: imports stop after {MAX_IMPORT_HOPS} hops"),
            );
            return import;
        }
        if self.reads_left == 0 {
            import.state = ImportState::Unreadable;
            self.broken(
                file,
                format!(
                    "`@{reference}` isn't loaded: more than {MAX_IMPORTS_PER_FILE} imports below one file"
                ),
            );
            return import;
        }
        self.reads_left -= 1;
        match read_file(&import.path) {
            Ok(bytes) => {
                import.text = String::from_utf8_lossy(&bytes).into_owned();
                self.chain.push(import.path.clone());
                import.imports = self.imports_of(&import.path, &import.text, hops + 1);
                self.chain.pop();
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                import.state = ImportState::Missing;
                self.broken(
                    file,
                    format!("`@{reference}` points to a file that doesn't exist"),
                );
            }
            Err(e) => {
                import.state = ImportState::Unreadable;
                self.broken(file, format!("`@{reference}` can't be read: {e}"));
            }
        }
        import
    }

    fn broken(&mut self, file: &Path, message: String) {
        self.scan.problem(Problem {
            item: Some(self.item.to_string()),
            ..Problem::new(file, ProblemKind::BrokenImport, message)
        });
    }
}

pub(crate) fn target_of(reference: &str, dir: &Path, home: &Path) -> PathBuf {
    if let Some(rest) = reference.strip_prefix("~/") {
        home.join(rest)
    } else {
        dir.join(reference)
    }
}

/// `path` without `.` and `..` parts, so one file has one name in the chain.
fn normalize(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normal.pop();
            }
            other => normal.push(other),
        }
    }
    normal
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn write(root: &Path, relative: &str, text: &str) -> PathBuf {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("a folder")).expect("create folders");
        fs::write(&path, text).expect("write file");
        path
    }

    /// The imports of `file`, resolved with `root/home` as the home folder, and the problems met.
    fn resolved(root: &Path, file: &Path) -> (Vec<Import>, Vec<Problem>) {
        let text = fs::read_to_string(file).expect("read file");
        let mut scan = Scan::default();
        let imports = resolve(file, &text, &root.join("home"), "item-1", &mut scan);
        (imports, scan.problems)
    }

    #[test]
    fn only_references_with_a_slash_or_an_extension_count() {
        let text = "@mention and mail ann@example.com and @docs and @docs/guide.md and @README.md";

        assert_eq!(find_imports(text), vec!["docs/guide.md", "README.md"]);
    }

    #[test]
    fn code_spans_and_fenced_blocks_are_not_searched() {
        let text = "`@docs/span.md` no\n\
                    ```\n@docs/backticks.md\n```\n\
                    ~~~\n@docs/tildes.md\n~~~\n\
                    ````\n@docs/long-fence.md\n````\n\
                    yes @docs/real.md";

        assert_eq!(find_imports(text), vec!["docs/real.md"]);
    }

    #[test]
    fn code_free_lines_keep_byte_offsets_with_multibyte_characters_in_spans_and_fences() {
        let text = "`caf\u{e9}` note\nline \u{1f600}\n```\n\u{e9}\u{e9}\n```\nafter @docs/a.md\n";

        let lines = code_free_lines(text);

        assert_eq!(
            lines,
            [
                (0, "        note\n".to_string()),
                (13, "line \u{1f600}\n".to_string()),
                (36, "after @docs/a.md\n".to_string()),
            ]
        );
        for (offset, line) in &lines {
            assert_eq!(
                line.len(),
                text[*offset..].lines().next().unwrap().len() + 1
            );
        }
    }

    #[test]
    fn a_crlf_file_has_the_same_imports_as_the_same_file_with_lf() {
        let lf = "@a/x.md\n@b/y.md and ``@c/z.md``\n```\n@d/w.md\n```\nend @e/v.md\n";
        let crlf = lf.replace('\n', "\r\n");

        assert_eq!(find_imports(&crlf), find_imports(lf));
        assert_eq!(find_imports(&crlf), vec!["a/x.md", "b/y.md", "e/v.md"]);
    }

    #[test]
    fn a_reference_may_sit_in_parentheses_and_loses_trailing_punctuation() {
        for (text, expected) in [
            ("see (@docs/a.md)", "docs/a.md"),
            ("see @docs/a.md.", "docs/a.md"),
            ("see @docs/a.md, then", "docs/a.md"),
            ("see @docs/a.md; then", "docs/a.md"),
            ("see @docs/a.md: then", "docs/a.md"),
            ("see @docs/a.md!", "docs/a.md"),
            ("see @docs/a.md?", "docs/a.md"),
        ] {
            assert_eq!(find_imports(text), vec![expected], "{text}");
        }
    }

    #[test]
    fn each_reference_is_listed_once_in_order_of_first_appearance() {
        let text = "@b/x.md\n@a/y.md and again @b/x.md\n@c/z.md";

        assert_eq!(find_imports(text), vec!["b/x.md", "a/y.md", "c/z.md"]);
    }

    #[test]
    fn an_import_is_read_relative_to_the_file_that_names_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = write(root, "a/CLAUDE.md", "Read @notes/b.md");
        write(root, "a/notes/b.md", "Hello");

        let (imports, problems) = resolved(root, &file);

        assert_eq!(
            imports,
            vec![Import {
                reference: "notes/b.md".into(),
                path: root.join("a/notes/b.md"),
                state: ImportState::Loaded,
                text: "Hello".into(),
                imports: Vec::new(),
            }]
        );
        assert!(problems.is_empty());
    }

    #[test]
    fn a_tilde_import_starts_in_the_home_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = write(root, "a/CLAUDE.md", "Read @~/shared/style.md");
        write(root, "home/shared/style.md", "Style");

        let (imports, problems) = resolved(root, &file);

        assert_eq!(imports[0].path, root.join("home/shared/style.md"));
        assert_eq!(imports[0].state, ImportState::Loaded);
        assert_eq!(imports[0].text, "Style");
        assert!(problems.is_empty());
    }

    #[test]
    fn parent_folder_parts_are_normalized_in_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = write(root, "a/b/CLAUDE.md", "Read @../c.md");
        write(root, "a/c.md", "Sibling");

        let (imports, _) = resolved(root, &file);

        assert_eq!(imports[0].reference, "../c.md");
        assert_eq!(imports[0].path, root.join("a/c.md"));
        assert_eq!(imports[0].text, "Sibling");
    }

    #[test]
    fn imports_nest_and_each_level_is_filled_in() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = write(root, "a.md", "@b.md");
        write(root, "b.md", "B @c.md");
        write(root, "c.md", "C");

        let (imports, problems) = resolved(root, &file);

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].text, "B @c.md");
        assert_eq!(imports[0].imports.len(), 1);
        assert_eq!(imports[0].imports[0].reference, "c.md");
        assert_eq!(imports[0].imports[0].text, "C");
        assert!(problems.is_empty());
    }

    #[test]
    fn a_circle_is_skipped_without_a_problem() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = write(root, "a.md", "@b.md and @a.md");
        write(root, "b.md", "@a.md");

        let (imports, problems) = resolved(root, &file);

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].reference, "b.md");
        assert!(imports[0].imports.is_empty());
        assert!(problems.is_empty());
    }

    #[test]
    fn imports_stop_after_the_last_allowed_hop_with_a_broken_import_problem() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let last = MAX_IMPORT_HOPS + 1;
        for index in 0..last {
            write(
                root,
                &format!("f{index}.md"),
                &format!("@f{}.md", index + 1),
            );
        }
        write(root, &format!("f{last}.md"), "The end");
        let file = root.join("f0.md");

        let (imports, problems) = resolved(root, &file);

        let mut level = &imports;
        for hop in 1..=MAX_IMPORT_HOPS {
            assert_eq!(level.len(), 1, "hop {hop}");
            assert_eq!(level[0].state, ImportState::Loaded, "hop {hop}");
            level = &level[0].imports;
        }
        assert_eq!(level.len(), 1);
        assert_eq!(level[0].reference, format!("f{last}.md"));
        assert_eq!(level[0].state, ImportState::TooDeep);
        assert_eq!(level[0].text, "");
        assert_eq!(
            problems,
            vec![Problem {
                path: Some(root.join(format!("f{MAX_IMPORT_HOPS}.md"))),
                kind: ProblemKind::BrokenImport,
                message: format!(
                    "`@f{last}.md` isn't loaded: imports stop after {MAX_IMPORT_HOPS} hops"
                ),
                item: Some("item-1".into()),
            }]
        );
    }

    #[test]
    fn a_missing_file_is_a_missing_import_and_a_problem_of_the_item() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = write(root, "CLAUDE.md", "Read @docs/gone.md");

        let (imports, problems) = resolved(root, &file);

        assert_eq!(imports[0].state, ImportState::Missing);
        assert_eq!(imports[0].path, root.join("docs/gone.md"));
        assert_eq!(imports[0].text, "");
        assert_eq!(
            problems,
            vec![Problem {
                path: Some(file),
                kind: ProblemKind::BrokenImport,
                message: "`@docs/gone.md` points to a file that doesn't exist".into(),
                item: Some("item-1".into()),
            }]
        );
    }

    fn states(imports: &[Import], into: &mut Vec<ImportState>) {
        for import in imports {
            into.push(import.state);
            states(&import.imports, into);
        }
    }

    #[test]
    fn an_import_of_a_device_is_unreadable_without_hanging() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = write(root, "CLAUDE.md", "Read @/dev/zero");

        let (imports, problems) = resolved(root, &file);

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].state, ImportState::Unreadable);
        assert_eq!(imports[0].text, "");
        assert_eq!(
            problems,
            vec![Problem {
                path: Some(file),
                kind: ProblemKind::BrokenImport,
                message: "`@/dev/zero` can't be read: it isn't a regular file".into(),
                item: Some("item-1".into()),
            }]
        );
    }

    #[test]
    fn files_importing_each_other_stop_at_the_read_limit_with_a_broken_import_problem() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let count = 8;
        for index in 0..count {
            let others: Vec<String> = (0..count)
                .filter(|other| *other != index)
                .map(|other| format!("@m{other}.md"))
                .collect();
            write(root, &format!("m{index}.md"), &others.join("\n"));
        }

        let (imports, problems) = resolved(root, &root.join("m0.md"));

        let mut all = Vec::new();
        states(&imports, &mut all);
        let loaded = all.iter().filter(|s| **s == ImportState::Loaded).count();
        assert!(loaded <= MAX_IMPORTS_PER_FILE, "{loaded}");
        assert!(all.contains(&ImportState::Unreadable));
        assert!(
            problems.iter().any(|p| p.kind == ProblemKind::BrokenImport
                && p.message.contains("more than 500 imports")),
            "{problems:?}"
        );
    }

    #[test]
    fn a_file_that_cannot_be_read_is_an_unreadable_import() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = write(root, "CLAUDE.md", "Read @docs/folder.md");
        fs::create_dir_all(root.join("docs/folder.md")).unwrap();

        let (imports, problems) = resolved(root, &file);

        assert_eq!(imports[0].state, ImportState::Unreadable);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].kind, ProblemKind::BrokenImport);
        assert!(
            problems[0]
                .message
                .starts_with("`@docs/folder.md` can't be read: "),
            "{}",
            problems[0].message
        );
    }
}
