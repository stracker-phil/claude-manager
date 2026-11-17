//! Warnings and hints beside the blocking errors (`validate.rs`): what doesn't stop a save but is worth a look.
//! The same pass runs while reading (`detail::item`, on the scanned file) and while editing (`edits::editor`, on
//! the draft), so both show the same issues. Pure but for checking that referenced files exist.
//!
//! - a description that overlaps a sibling's, is vague, or is much longer than the siblings' (`description.rs`)
//! - unknown tools in `tools` / `allowed-tools` (`tools.rs`)
//! - a skill's or agent's `name` that differs from its folder or file
//! - references in the body to files that don't exist, with their ranges (`references.rs`)
//! - `paths` on anything but a rule

mod description;
mod references;
mod tools;

use std::path::Path;

use serde_json::Value;

use crate::detail::facts::{Issue, Severity};
use crate::environment::EnvItem;
use crate::scan::schema::schema;
use crate::scan::{Field, ItemType};

/// What is checked: an item's frontmatter fields and body, where its file is, and who it is in the environment.
pub struct Subject<'a> {
    pub item_type: ItemType,
    /// The item's id and slug, so the item and its copies in other sources aren't their own siblings.
    pub id: &'a str,
    pub slug: &'a str,
    pub path: Option<&'a Path>,
    pub fields: &'a [Field],
    /// The body the ranges count in.
    pub body: &'a str,
    /// The scan already reports this file's broken `@` imports (CLAUDE.md files, rules, memory notes while
    /// reading), so only its links are checked here.
    pub imports_reported: bool,
}

impl Subject<'_> {
    fn field(&self, key: &str) -> Option<&Value> {
        self.fields
            .iter()
            .find(|field| field.key == key)
            .map(|field| &field.value)
    }

    fn text(&self, key: &str) -> &str {
        match self.field(key) {
            Some(Value::String(text)) => text.trim(),
            _ => "",
        }
    }
}

/// The warnings and hints of `subject` among the environment's `items`, worst first; `home` resolves `~/`.
pub fn issues(subject: &Subject, items: &[EnvItem], home: &Path) -> Vec<Issue> {
    let mut found = description::issues(subject, items);
    found.extend(tools::issues(subject, &schema().tools));
    found.extend(name_mismatch(subject));
    found.extend(references::issues(subject, home));
    found.extend(paths_on_non_rule(subject));
    found.sort_by_key(|issue| issue.severity);
    found
}

/// A skill's `name` that differs from its folder, an agent's or command's from its file: the item goes by two
/// names, and one of them is the wrong one to type or look for.
fn name_mismatch(subject: &Subject) -> Option<Issue> {
    let name = subject.text("name");
    let path = subject.path?;
    if name.is_empty() {
        return None;
    }
    let os = |part: Option<&std::ffi::OsStr>| part.map(|part| part.to_string_lossy().into_owned());
    let message = match subject.item_type {
        ItemType::Skill => {
            let folder = os(path.parent().and_then(Path::file_name))?;
            (folder != name)
                .then(|| format!("The name “{name}” differs from its folder “{folder}”"))
        }
        ItemType::Agent | ItemType::Command => {
            let stem = os(path.file_stem())?;
            let file = os(path.file_name())?;
            (stem != name).then(|| format!("The name “{name}” differs from its file “{file}”"))
        }
        _ => None,
    }?;
    Some(Issue::new(Severity::Warning, Some("name"), message))
}

fn paths_on_non_rule(subject: &Subject) -> Option<Issue> {
    (subject.item_type != ItemType::Rule && subject.field("paths").is_some()).then(|| {
        Issue::new(
            Severity::Hint,
            Some("paths"),
            "Only rules use paths; Claude Code ignores it here",
        )
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;
    use tempfile::TempDir;

    use super::*;
    use crate::cost::Cost;
    use crate::detail::facts::TextRange;
    use crate::environment::ItemState;
    use crate::scan::{Item, Source};

    const OWN_SLUG: &str = "subject";
    const NO_HOME: &str = "/w/home";

    fn field(key: &str, value: Value) -> Field {
        Field {
            key: key.into(),
            value,
        }
    }

    fn described(text: &str) -> Vec<Field> {
        vec![field("description", json!(text))]
    }

    fn sibling_in(
        source: Source,
        item_type: ItemType,
        slug: &str,
        description: &str,
        state: ItemState,
    ) -> EnvItem {
        let mut item = Item::new(source, item_type, slug, slug.into(), slug.into());
        item.description = description.into();
        EnvItem::new(&item, Cost::default(), state, None)
    }

    fn sibling(item_type: ItemType, slug: &str, description: &str) -> EnvItem {
        sibling_in(
            Source::User,
            item_type,
            slug,
            description,
            ItemState::Active,
        )
    }

    fn check(
        item_type: ItemType,
        fields: &[Field],
        body: &str,
        path: Option<&Path>,
        items: &[EnvItem],
        home: &Path,
        imports_reported: bool,
    ) -> Vec<Issue> {
        let id = format!("user/{}/{OWN_SLUG}", crate::scan::type_info(item_type).id);
        let subject = Subject {
            item_type,
            id: &id,
            slug: OWN_SLUG,
            path,
            fields,
            body,
            imports_reported,
        };
        issues(&subject, items, home)
    }

    fn lint(item_type: ItemType, fields: &[Field], items: &[EnvItem]) -> Vec<Issue> {
        check(
            item_type,
            fields,
            "",
            None,
            items,
            Path::new(NO_HOME),
            false,
        )
    }

    fn at_path(item_type: ItemType, fields: &[Field], path: &str) -> Vec<Issue> {
        check(
            item_type,
            fields,
            "",
            Some(Path::new(path)),
            &[],
            Path::new(NO_HOME),
            false,
        )
    }

    fn warning(field: &str, message: &str) -> Issue {
        Issue::new(Severity::Warning, Some(field), message)
    }

    fn hint(field: &str, message: &str) -> Issue {
        Issue::new(Severity::Hint, Some(field), message)
    }

    fn terms(numbers: std::ops::RangeInclusive<u32>) -> String {
        numbers
            .map(|number| format!("term{number:02}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn overlap(sibling: &str, percent: u32) -> Issue {
        warning(
            "description",
            &format!(
                "Overlaps with {sibling} ({percent}% shared key words); Claude may pick the wrong one"
            ),
        )
    }

    #[test]
    fn descriptions_sharing_at_least_45_percent_of_their_key_words_overlap() {
        let mine = format!("{} {}", terms(1..=9), terms(10..=14));
        let theirs = format!("{} {}", terms(1..=9), terms(15..=20));

        let found = lint(
            ItemType::Skill,
            &described(&mine),
            &[sibling(ItemType::Skill, "release-notes", &theirs)],
        );

        assert_eq!(found, [overlap("release-notes", 45)]);
    }

    #[test]
    fn descriptions_sharing_less_than_45_percent_do_not_overlap() {
        let mine = format!("{} {}", terms(1..=8), terms(10..=14));
        let theirs = format!("{} {}", terms(1..=8), terms(15..=19));

        let found = lint(
            ItemType::Skill,
            &described(&mine),
            &[sibling(ItemType::Skill, "release-notes", &theirs)],
        );

        assert_eq!(found, Vec::<Issue>::new());
    }

    #[test]
    fn short_words_stop_words_and_case_do_not_count_as_key_words() {
        let found = lint(
            ItemType::Agent,
            &described("Reviews THE diff WITH care when asked"),
            &[sibling(
                ItemType::Agent,
                "other",
                "reviews a diff; that this from your into care asked",
            )],
        );

        assert_eq!(found, [overlap("other", 100)]);
    }

    #[test]
    fn overlaps_apply_to_skills_agents_and_commands() {
        let text = terms(1..=10);

        for item_type in [ItemType::Skill, ItemType::Agent, ItemType::Command] {
            let found = lint(
                item_type,
                &described(&text),
                &[sibling(item_type, "other", &text)],
            );

            assert_eq!(found, [overlap("other", 100)], "{item_type:?}");
        }
    }

    #[test]
    fn rules_and_context_files_never_overlap_or_count_as_vague() {
        let text = terms(1..=10);

        for item_type in [ItemType::Rule, ItemType::ClaudeMd, ItemType::OutputStyle] {
            let found = lint(
                item_type,
                &described(&format!("{text} helper")),
                &[sibling(item_type, "other", &text)],
            );

            assert_eq!(found, Vec::<Issue>::new(), "{item_type:?}");
        }
    }

    #[test]
    fn siblings_that_are_the_item_itself_copies_inactive_other_types_or_blank_do_not_count() {
        let text = terms(1..=10);
        let skill = |source, slug, description: &str, state| {
            sibling_in(source, ItemType::Skill, slug, description, state)
        };
        let cases = [
            (
                "the item itself",
                skill(Source::User, OWN_SLUG, &text, ItemState::Active),
            ),
            (
                "a copy in another source",
                skill(Source::Project, OWN_SLUG, &text, ItemState::Active),
            ),
            (
                "a shadowed skill",
                skill(Source::Project, "other", &text, ItemState::Shadowed),
            ),
            (
                "a skill that needs approval",
                skill(Source::Project, "other", &text, ItemState::NeedsApproval),
            ),
            ("an agent", sibling(ItemType::Agent, "other", &text)),
            (
                "a blank description",
                skill(Source::User, "other", "  ", ItemState::Active),
            ),
        ];

        for (label, other) in cases {
            let found = lint(ItemType::Skill, &described(&text), &[other]);

            assert_eq!(found, Vec::<Issue>::new(), "{label}");
        }
    }

    #[test]
    fn only_the_two_closest_siblings_are_named_the_closest_first() {
        let mine = terms(1..=10);
        let items = [
            sibling(ItemType::Skill, "third", &format!("{mine} xtra01 xtra02")),
            sibling(ItemType::Skill, "first", &mine),
            sibling(ItemType::Skill, "second", &format!("{mine} xtra01")),
        ];

        let found = lint(ItemType::Skill, &described(&mine), &items);

        assert_eq!(found, [overlap("first", 100), overlap("second", 91)]);
    }

    #[test]
    fn the_first_vague_phrase_in_the_schemas_order_is_a_hint() {
        for (item_type, text, phrase) in [
            (
                ItemType::Skill,
                "Formats a helper for notes",
                Some("helper"),
            ),
            (ItemType::Skill, "Helper: formats notes", Some("helper")),
            (ItemType::Skill, "Formats notes (helper)", Some("helper")),
            (ItemType::Skill, "Formats helpers", Some("helper")),
            (
                ItemType::Skill,
                "Collects stuff and a helper",
                Some("helper"),
            ),
            (ItemType::Agent, "Does misc things", Some("misc")),
            (
                ItemType::Command,
                "A general purpose tool",
                Some("general purpose"),
            ),
            (ItemType::Skill, "A subhelper tool", None),
            (ItemType::Skill, "A helpership tool", None),
            (ItemType::Skill, "A thing for notes", None),
            (ItemType::Skill, "Reviews diffs for correctness", None),
        ] {
            let found = lint(item_type, &described(text), &[]);

            let expected: Vec<Issue> = phrase
                .map(|phrase| {
                    hint(
                        "description",
                        &format!("“{phrase}” is vague; say what it does and when to use it"),
                    )
                })
                .into_iter()
                .collect();
            assert_eq!(found, expected, "{text}");
        }
    }

    #[test]
    fn a_missing_or_blank_description_has_no_description_issues() {
        assert_eq!(lint(ItemType::Skill, &[], &[]), Vec::<Issue>::new());
        assert_eq!(
            lint(ItemType::Skill, &described("   "), &[]),
            Vec::<Issue>::new()
        );
    }

    fn long_description_issues(
        item_type: ItemType,
        sibling_lengths: &[usize],
        own_length: usize,
    ) -> Vec<Issue> {
        let items: Vec<EnvItem> = sibling_lengths
            .iter()
            .enumerate()
            .map(|(index, length)| {
                let letter = char::from(b'b' + index as u8).to_string();
                sibling(
                    item_type,
                    &format!("sibling-{index}"),
                    &letter.repeat(*length),
                )
            })
            .collect();
        lint(item_type, &described(&"z".repeat(own_length)), &items)
    }

    #[test]
    fn a_description_over_one_and_a_half_times_the_median_is_a_hint() {
        for (siblings, own, typical) in [
            (vec![10, 10, 10], 100, None),
            (vec![10, 10, 10, 10], 15, None),
            (vec![10, 10, 10, 10], 16, Some(10)),
            (vec![10, 10, 20, 40, 40], 30, None),
            (vec![10, 10, 20, 40, 40], 31, Some(20)),
            (vec![10, 20, 30, 40], 37, None),
            (vec![10, 20, 30, 40], 38, Some(25)),
            (vec![10, 10, 15, 15], 18, None),
            (vec![10, 10, 15, 15], 19, Some(13)),
        ] {
            let found = long_description_issues(ItemType::Skill, &siblings, own);

            let expected: Vec<Issue> = typical
                .map(|typical| {
                    hint(
                        "description",
                        &format!(
                            "Longer than most of your skills ({own} characters; typical is {typical})"
                        ),
                    )
                })
                .into_iter()
                .collect();
            assert_eq!(found, expected, "{siblings:?} {own}");
        }
    }

    #[test]
    fn the_long_description_hint_names_the_type_in_plural() {
        for (item_type, plural) in [
            (ItemType::Skill, "skills"),
            (ItemType::Agent, "agents"),
            (ItemType::Command, "commands"),
        ] {
            let found = long_description_issues(item_type, &[10, 10, 10, 10], 16);

            assert_eq!(
                found,
                [hint(
                    "description",
                    &format!("Longer than most of your {plural} (16 characters; typical is 10)")
                )],
                "{item_type:?}"
            );
        }
    }

    fn tool_issues(item_type: ItemType, key: &str, value: Value) -> Vec<Issue> {
        lint(item_type, &[field(key, value)], &[])
    }

    #[test]
    fn known_tools_with_or_without_a_specifier_and_mcp_tools_raise_nothing() {
        for value in [
            json!("Read, Grep, Glob"),
            json!("Bash(git log:*)"),
            json!("Bash(git log:*, git diff:*), Read"),
            json!("mcp__docs"),
            json!("mcp__docs__search"),
            json!("mcp__docs__search_*"),
            json!("mcp__docs-search__*"),
            json!(["Read", "Bash(git status)", "mcp__docs__search"]),
            json!(""),
        ] {
            assert_eq!(
                tool_issues(ItemType::Agent, "tools", value.clone()),
                Vec::<Issue>::new(),
                "{value}"
            );
        }
    }

    #[test]
    fn a_misspelled_tool_unclosed_specifier_or_malformed_mcp_name_is_unknown() {
        for (value, unknown) in [
            (json!("Read, Bsh(x)"), "Bsh(x)"),
            (json!("Grepp"), "Grepp"),
            (json!("read"), "read"),
            (json!("Bash(git log"), "Bash(git log"),
            (json!("mcp__"), "mcp__"),
            (json!("mcp__docs__"), "mcp__docs__"),
            (json!("mcp__*"), "mcp__*"),
            (json!("mcp__do cs"), "mcp__do cs"),
            (json!("mcp__docs!"), "mcp__docs!"),
            (json!(["Read", "Nope"]), "Nope"),
        ] {
            assert_eq!(
                tool_issues(ItemType::Agent, "tools", value.clone()),
                [warning("tools", &format!("Unknown tool “{unknown}”"))],
                "{value}"
            );
        }
    }

    #[test]
    fn several_unknown_tools_are_one_issue_per_field() {
        let found = lint(
            ItemType::Agent,
            &[
                field("tools", json!("Nope, Read, Grepp")),
                field("disallowedTools", json!(["Nada"])),
            ],
            &[],
        );

        assert_eq!(
            found,
            [
                warning("tools", "Unknown tools “Nope”, “Grepp”"),
                warning("disallowedTools", "Unknown tool “Nada”"),
            ]
        );
    }

    #[test]
    fn skills_and_commands_check_their_allowed_tools() {
        for item_type in [ItemType::Skill, ItemType::Command] {
            assert_eq!(
                tool_issues(item_type, "allowed-tools", json!("Read, Nope")),
                [warning("allowed-tools", "Unknown tool “Nope”")],
                "{item_type:?}"
            );
        }
    }

    #[test]
    fn a_tools_field_on_a_type_that_does_not_list_tools_is_left_alone() {
        assert_eq!(
            tool_issues(ItemType::Rule, "tools", json!("Nope")),
            Vec::<Issue>::new()
        );
    }

    #[test]
    fn a_name_that_differs_from_the_folder_or_file_is_a_warning() {
        let skill = "/w/home/.claude/skills/release-notes/SKILL.md";
        let agent = "/w/home/.claude/agents/reviewer.md";
        let command = "/w/home/.claude/commands/standup.md";
        for (item_type, path, name, expected) in [
            (ItemType::Skill, skill, "release-notes", None),
            (ItemType::Skill, skill, " release-notes ", None),
            (
                ItemType::Skill,
                skill,
                "notes",
                Some("The name “notes” differs from its folder “release-notes”"),
            ),
            (ItemType::Agent, agent, "reviewer", None),
            (
                ItemType::Agent,
                agent,
                "code-reviewer",
                Some("The name “code-reviewer” differs from its file “reviewer.md”"),
            ),
            (
                ItemType::Command,
                command,
                "daily",
                Some("The name “daily” differs from its file “standup.md”"),
            ),
            (ItemType::Rule, "/w/home/.claude/rules/x.md", "other", None),
            (ItemType::Agent, agent, "   ", None),
        ] {
            let found = at_path(item_type, &[field("name", json!(name))], path);

            let expected: Vec<Issue> = expected
                .map(|message| warning("name", message))
                .into_iter()
                .collect();
            assert_eq!(found, expected, "{item_type:?} {name:?}");
        }
    }

    #[test]
    fn nothing_is_said_about_the_name_when_it_is_unset_or_the_item_has_no_file() {
        assert_eq!(
            at_path(ItemType::Skill, &[], "/w/home/.claude/skills/a/SKILL.md"),
            Vec::<Issue>::new()
        );
        assert_eq!(
            lint(ItemType::Skill, &[field("name", json!("notes"))], &[]),
            Vec::<Issue>::new()
        );
    }

    #[test]
    fn paths_are_a_hint_on_anything_but_a_rule() {
        let fields = [field("paths", json!(["**/*.ts"]))];

        for item_type in [ItemType::Skill, ItemType::Agent, ItemType::Command] {
            assert_eq!(
                lint(item_type, &fields, &[]),
                [hint(
                    "paths",
                    "Only rules use paths; Claude Code ignores it here"
                )],
                "{item_type:?}"
            );
        }
        assert_eq!(lint(ItemType::Rule, &fields, &[]), Vec::<Issue>::new());
    }

    #[test]
    fn warnings_come_before_hints() {
        let found = lint(
            ItemType::Skill,
            &[
                field("description", json!("A helper for notes")),
                field("allowed-tools", json!("Nope")),
                field("paths", json!("**/*.md")),
            ],
            &[],
        );

        assert_eq!(
            found,
            [
                warning("allowed-tools", "Unknown tool “Nope”"),
                hint(
                    "description",
                    "“helper” is vague; say what it does and when to use it"
                ),
                hint("paths", "Only rules use paths; Claude Code ignores it here"),
            ]
        );
    }

    struct Folder {
        dir: TempDir,
    }

    impl Folder {
        fn new() -> Self {
            Self {
                dir: tempfile::tempdir().unwrap(),
            }
        }

        fn home(&self) -> std::path::PathBuf {
            self.dir.path().join("home")
        }

        fn file(&self, relative: &str) {
            let path = self.dir.path().join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        }

        fn home_file(&self, relative: &str) {
            let path = self.home().join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        }

        fn lint_reported(&self, body: &str, imports_reported: bool) -> Vec<Issue> {
            check(
                ItemType::Agent,
                &[],
                body,
                Some(&self.dir.path().join("agent.md")),
                &[],
                &self.home(),
                imports_reported,
            )
        }

        fn lint(&self, body: &str) -> Vec<Issue> {
            self.lint_reported(body, false)
        }
    }

    fn broken(reference: &str, line: usize, ranges: &[(u32, u32)]) -> Issue {
        Issue {
            ranges: ranges
                .iter()
                .map(|&(from, to)| TextRange { from, to })
                .collect(),
            ..warning(
                "body",
                &format!("Broken reference: {reference} doesn't exist (line {line})"),
            )
        }
    }

    #[test]
    fn a_link_to_a_missing_file_is_a_warning_with_its_line_and_range() {
        let folder = Folder::new();

        let found = folder.lint("See [guide](docs/guide.md) now.\n");

        assert_eq!(found, [broken("docs/guide.md", 1, &[(12, 25)])]);
    }

    #[test]
    fn a_link_to_an_existing_file_is_fine() {
        let folder = Folder::new();
        folder.file("docs/guide.md");

        assert_eq!(
            folder.lint("See [guide](docs/guide.md) now.\n"),
            Vec::<Issue>::new()
        );
    }

    #[test]
    fn images_and_at_references_are_checked_in_order_with_their_own_lines() {
        let folder = Folder::new();

        let found = folder.lint("![shot](img/a.png)\n@docs/notes.md\n");

        assert_eq!(
            found,
            [
                broken("img/a.png", 1, &[(8, 17)]),
                broken("docs/notes.md", 2, &[(20, 33)]),
            ]
        );
    }

    #[test]
    fn a_title_after_the_target_is_not_part_of_the_reference() {
        let folder = Folder::new();

        let found = folder.lint("[a](gone.md \"Title\")");

        assert_eq!(found, [broken("gone.md", 1, &[(4, 11)])]);
    }

    #[test]
    fn urls_anchors_other_schemes_and_angle_targets_are_not_looked_up() {
        let folder = Folder::new();

        let found = folder.lint(
            "[a](https://example.com/x) [b](#top) [c](mailto:me@example.com) [d](<x y.md>)\n",
        );

        assert_eq!(found, Vec::<Issue>::new());
    }

    #[test]
    fn an_anchor_or_query_is_stripped_before_looking_up_the_file() {
        let folder = Folder::new();
        folder.file("docs/guide.md");

        assert_eq!(
            folder.lint("[a](docs/guide.md#setup) [b](docs/guide.md?plain=1)\n"),
            Vec::<Issue>::new()
        );
        assert_eq!(
            folder.lint("[a](docs/missing.md#setup)\n"),
            [broken("docs/missing.md#setup", 1, &[(4, 25)])]
        );
    }

    #[test]
    fn percent_escapes_in_a_link_are_decoded_to_find_the_file() {
        let folder = Folder::new();
        folder.file("my notes.md");

        assert_eq!(folder.lint("[n](my%20notes.md)\n"), Vec::<Issue>::new());
        assert_eq!(
            folder.lint("[n](your%20notes.md)\n"),
            [broken("your%20notes.md", 1, &[(4, 19)])]
        );
    }

    #[test]
    fn a_home_relative_reference_is_looked_up_from_the_home_folder() {
        let folder = Folder::new();
        folder.home_file("notes/a.md");

        let found = folder.lint("[a](~/notes/a.md) [b](~/notes/b.md)\n");

        assert_eq!(found, [broken("~/notes/b.md", 1, &[(22, 34)])]);
    }

    #[test]
    fn code_spans_and_fenced_blocks_are_not_looked_at() {
        let folder = Folder::new();
        let body = "`[a](gone.md)` and\n```\n[b](gone2.md)\n@gone3.md\n```\n~~~\n[c](gone4.md)\n~~~\n[d](gone5.md)\n";

        let found = folder.lint(body);

        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].message,
            "Broken reference: gone5.md doesn't exist (line 9)"
        );
    }

    #[test]
    fn ranges_count_utf16_units_so_umlauts_and_emoji_before_the_link_shift_them() {
        let folder = Folder::new();

        let found = folder.lint("\u{dc}n\u{ef} \u{1f600} see [x](gone.md)");

        assert_eq!(found, [broken("gone.md", 1, &[(15, 22)])]);
    }

    #[test]
    fn a_reference_written_several_times_is_one_issue_with_every_place_and_the_first_line() {
        let folder = Folder::new();

        let found = folder.lint("[a](gone.md)\n\n[b](gone.md) and [c](gone.md)\n");

        assert_eq!(
            found,
            [broken("gone.md", 1, &[(4, 11), (18, 25), (35, 42)])]
        );
    }

    #[test]
    fn at_references_are_left_to_the_scan_when_it_reports_imports() {
        let folder = Folder::new();
        let body = "[l](gone.md) @gone2.md\n";

        assert_eq!(
            folder.lint_reported(body, true),
            [broken("gone.md", 1, &[(4, 11)])]
        );
        assert_eq!(
            folder.lint_reported(body, false),
            [
                broken("gone.md", 1, &[(4, 11)]),
                broken("gone2.md", 1, &[(14, 22)]),
            ]
        );
    }

    #[test]
    fn an_item_without_a_file_has_no_broken_references() {
        let found = check(
            ItemType::Agent,
            &[],
            "[a](gone.md)",
            None,
            &[],
            Path::new(NO_HOME),
            false,
        );

        assert_eq!(found, Vec::<Issue>::new());
    }

    #[test]
    fn at_most_200_references_are_looked_up() {
        let folder = Folder::new();
        let missing: String = (0..201).map(|n| format!("[l](gone{n}.md)\n")).collect();
        let mut existing: String = (0..200).map(|n| format!("[l](ok{n}.md)\n")).collect();
        for n in 0..200 {
            folder.file(&format!("ok{n}.md"));
        }
        existing.push_str("[l](gone.md)\n");

        let reported = folder.lint(&missing);
        let past_the_cap = folder.lint(&existing);

        assert_eq!(reported.len(), 200);
        assert!(
            reported
                .iter()
                .all(|issue| !issue.message.contains("gone200.md"))
        );
        assert_eq!(past_the_cap, Vec::<Issue>::new());
    }
}
