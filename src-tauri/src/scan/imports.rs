//! `@path` imports of CLAUDE.md files, rules and memory notes, resolved the way Claude Code follows them: relative
//! to the importing file, `~/` from the home folder, at most five hops deep, never in a circle.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use super::Scan;
use super::item::{Import, ImportState, Problem, ProblemKind};

/// Claude Code follows imports this many hops deep.
pub const MAX_IMPORT_HOPS: usize = 5;

const STOP_CHARS: &[char] = &['`', '"', '\'', '<', '>', '(', ')'];
const TRAILING_PUNCTUATION: &[char] = &['.', ',', ';', ':', '!', '?'];

/// The `@path` references in `text`, in order, each once. A reference needs a `/` or a file extension, so
/// `@mentions` and e-mail addresses don't count; neither does anything in code spans or fenced blocks.
pub fn find_imports(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for line in without_code(text) {
        let mut previous = ' ';
        for (index, c) in line.char_indices() {
            if c == '@' && (previous.is_whitespace() || previous == '(') {
                let reference = reference_at(&line[index + 1..]);
                if is_path(reference) && !found.iter().any(|known| known == reference) {
                    found.push(reference.to_string());
                }
            }
            previous = c;
        }
    }
    found
}

/// The lines outside fenced blocks, with inline code spans blanked.
fn without_code(text: &str) -> Vec<String> {
    let mut fence: Option<&str> = None;
    let mut lines = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        let marker = ["```", "~~~"]
            .into_iter()
            .find(|marker| trimmed.starts_with(marker));
        match (fence, marker) {
            (None, Some(marker)) => fence = Some(marker),
            (Some(open), Some(marker)) if open == marker => fence = None,
            (None, None) => lines.push(blank_code_spans(line)),
            _ => {}
        }
    }
    lines
}

fn blank_code_spans(line: &str) -> String {
    let mut inside = false;
    line.chars()
        .map(|c| {
            if c == '`' {
                inside = !inside;
                ' '
            } else if inside {
                ' '
            } else {
                c
            }
        })
        .collect()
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
    };
    resolver.imports_of(file, text, 0)
}

struct Resolver<'a> {
    home: &'a Path,
    item: &'a str,
    scan: &'a mut Scan,
    /// The files from the start down to the one being read, so a circle is noticed.
    chain: Vec<PathBuf>,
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
        match fs::read(&import.path) {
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

fn target_of(reference: &str, dir: &Path, home: &Path) -> PathBuf {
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
    fn imports_stop_after_the_fifth_hop_with_a_broken_import_problem() {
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
