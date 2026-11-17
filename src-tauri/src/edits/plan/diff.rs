//! A whole file as a line diff for the review: every line once inline (same, removed, added), the same lines
//! paired for side by side, and the hunks (each change with a few lines around it). Lines compare with their line
//! ending, so a changed ending shows as a changed line.

use std::path::{Path, PathBuf};

use serde::Serialize;
use ts_rs::TS;

/// Unchanged lines shown around a change in a hunk.
const CONTEXT_LINES: usize = 3;
/// Beyond this many line pairs in the changed middle, the middle is shown as removed, then added.
const MAX_COMPARED_PAIRS: usize = 4_000_000;

#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum LineKind {
    Same,
    Removed,
    Added,
}

/// One line of the inline view, with its numbers in the old and the new file (1-based).
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: LineKind,
    pub old: Option<u32>,
    pub new: Option<u32>,
    /// Without its line ending.
    pub text: String,
}

/// One side of a side-by-side row.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct DiffCell {
    pub number: u32,
    pub text: String,
    pub changed: bool,
}

/// A side-by-side row: the old line on the left, the new one on the right; a side is empty where the other file
/// has more lines.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct DiffRow {
    pub left: Option<DiffCell>,
    pub right: Option<DiffCell>,
}

/// Lines `start..end` of `lines`: a change and the unchanged lines around it.
#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Hunk {
    pub start: u32,
    pub end: u32,
}

/// One file of a plan as the review shows it.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    pub path: PathBuf,
    /// The path with `~` for the home folder.
    pub display_path: String,
    pub lines: Vec<DiffLine>,
    pub rows: Vec<DiffRow>,
    pub hunks: Vec<Hunk>,
    /// The first changed line in `lines` and in `rows`, where the review opens.
    pub first_line: Option<u32>,
    pub first_row: Option<u32>,
    pub added: u32,
    pub removed: u32,
    /// What happens to the file besides its lines: "New file", "Moved from ~/…", "Copied from ~/…"; none for a
    /// file whose content changes in place.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<String>,
}

/// The diff of `before` and `after`, the file at `path`.
pub fn file_diff(path: &Path, display_path: String, before: &str, after: &str) -> FileDiff {
    let lines = diff_lines(before, after);
    let rows = side_by_side(&lines);
    let count = |kind| lines.iter().filter(|line| line.kind == kind).count() as u32;
    FileDiff {
        path: path.to_path_buf(),
        display_path,
        hunks: hunks(&lines),
        first_line: lines
            .iter()
            .position(|line| line.kind != LineKind::Same)
            .map(|at| at as u32),
        first_row: rows.iter().position(row_changed).map(|at| at as u32),
        added: count(LineKind::Added),
        removed: count(LineKind::Removed),
        lines,
        rows,
        note: None,
    }
}

fn row_changed(row: &DiffRow) -> bool {
    [&row.left, &row.right]
        .into_iter()
        .flatten()
        .any(|cell| cell.changed)
}

/// Every line of both files in order; a change lists its removed lines before its added ones.
pub fn diff_lines(before: &str, after: &str) -> Vec<DiffLine> {
    let old: Vec<&str> = before.split_inclusive('\n').collect();
    let new: Vec<&str> = after.split_inclusive('\n').collect();
    let (prefix, suffix) = common_ends(&old, &new);
    let middle = middle_ops(
        &old[prefix..old.len() - suffix],
        &new[prefix..new.len() - suffix],
    );
    let kinds = std::iter::repeat_n(LineKind::Same, prefix)
        .chain(middle)
        .chain(std::iter::repeat_n(LineKind::Same, suffix));
    numbered(&old, &new, kinds)
}

/// How many lines `old` and `new` share at their start and, after that, at their end.
fn common_ends(old: &[&str], new: &[&str]) -> (usize, usize) {
    let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let suffix = old[prefix..]
        .iter()
        .rev()
        .zip(new[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    (prefix, suffix)
}

/// `kinds` as the lines of `old` and `new` they take, each with its numbers in the files it is in.
fn numbered(old: &[&str], new: &[&str], kinds: impl Iterator<Item = LineKind>) -> Vec<DiffLine> {
    let (mut o, mut n) = (0usize, 0usize);
    kinds
        .map(|kind| {
            let in_old = kind != LineKind::Added;
            let in_new = kind != LineKind::Removed;
            let text = if in_old { old[o] } else { new[n] };
            let line = DiffLine {
                kind,
                old: in_old.then(|| o as u32 + 1),
                new: in_new.then(|| n as u32 + 1),
                text: text.trim_end_matches(['\n', '\r']).to_string(),
            };
            o += usize::from(in_old);
            n += usize::from(in_new);
            line
        })
        .collect()
}

/// The changed middle as operations: the longest common subsequence, or all removed then all added when the
/// middle is too large to compare.
fn middle_ops(old: &[&str], new: &[&str]) -> Vec<LineKind> {
    let (rows, cols) = (old.len(), new.len());
    if rows == 0 || cols == 0 || rows.saturating_mul(cols) > MAX_COMPARED_PAIRS {
        return grouped(rows, cols);
    }
    // lcs[i][j]: the common lines of old[i..] and new[j..].
    let width = cols + 1;
    let mut lcs = vec![0u32; (rows + 1) * width];
    for i in (0..rows).rev() {
        for j in (0..cols).rev() {
            lcs[i * width + j] = if old[i] == new[j] {
                lcs[(i + 1) * width + j + 1] + 1
            } else {
                lcs[(i + 1) * width + j].max(lcs[i * width + j + 1])
            };
        }
    }
    let mut ops = Vec::with_capacity(rows + cols);
    let (mut i, mut j) = (0, 0);
    let mut pending_added = 0;
    while i < rows || j < cols {
        if i < rows && j < cols && old[i] == new[j] {
            ops.extend(std::iter::repeat_n(LineKind::Added, pending_added));
            pending_added = 0;
            ops.push(LineKind::Same);
            i += 1;
            j += 1;
        } else if j < cols && (i == rows || lcs[i * width + j + 1] >= lcs[(i + 1) * width + j]) {
            pending_added += 1;
            j += 1;
        } else {
            ops.push(LineKind::Removed);
            i += 1;
        }
    }
    ops.extend(std::iter::repeat_n(LineKind::Added, pending_added));
    ops
}

fn grouped(removed: usize, added: usize) -> Vec<LineKind> {
    std::iter::repeat_n(LineKind::Removed, removed)
        .chain(std::iter::repeat_n(LineKind::Added, added))
        .collect()
}

/// The inline lines as side-by-side rows: a change's removed and added lines side by side, pair by pair.
fn side_by_side(lines: &[DiffLine]) -> Vec<DiffRow> {
    let cell = |line: &DiffLine, number: Option<u32>| DiffCell {
        number: number.unwrap_or_default(),
        text: line.text.clone(),
        changed: line.kind != LineKind::Same,
    };
    let mut rows = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let line = &lines[at];
        if line.kind == LineKind::Same {
            rows.push(DiffRow {
                left: Some(cell(line, line.old)),
                right: Some(cell(line, line.new)),
            });
            at += 1;
            continue;
        }
        let removed: Vec<&DiffLine> = lines[at..]
            .iter()
            .take_while(|line| line.kind == LineKind::Removed)
            .collect();
        let added: Vec<&DiffLine> = lines[at + removed.len()..]
            .iter()
            .take_while(|line| line.kind == LineKind::Added)
            .collect();
        for pair in 0..removed.len().max(added.len()) {
            rows.push(DiffRow {
                left: removed.get(pair).map(|line| cell(line, line.old)),
                right: added.get(pair).map(|line| cell(line, line.new)),
            });
        }
        at += removed.len() + added.len();
    }
    rows
}

/// Each run of changed lines with `CONTEXT_LINES` around it; runs whose context meets are one hunk.
fn hunks(lines: &[DiffLine]) -> Vec<Hunk> {
    let mut found: Vec<Hunk> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if line.kind == LineKind::Same {
            continue;
        }
        let start = at.saturating_sub(CONTEXT_LINES) as u32;
        let end = (at + 1 + CONTEXT_LINES).min(lines.len()) as u32;
        match found.last_mut() {
            Some(last) if start <= last.end => last.end = last.end.max(end),
            _ => found.push(Hunk { start, end }),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(kind: LineKind, old: Option<u32>, new: Option<u32>, text: &str) -> DiffLine {
        DiffLine {
            kind,
            old,
            new,
            text: text.into(),
        }
    }

    fn same(old: u32, new: u32, text: &str) -> DiffLine {
        line(LineKind::Same, Some(old), Some(new), text)
    }

    fn removed(old: u32, text: &str) -> DiffLine {
        line(LineKind::Removed, Some(old), None, text)
    }

    fn added(new: u32, text: &str) -> DiffLine {
        line(LineKind::Added, None, Some(new), text)
    }

    fn cell(number: u32, text: &str, changed: bool) -> Option<DiffCell> {
        Some(DiffCell {
            number,
            text: text.into(),
            changed,
        })
    }

    fn numbered(prefix: &str, count: usize) -> Vec<String> {
        (0..count).map(|at| format!("{prefix}{at}\n")).collect()
    }

    fn diff_of(before: &str, after: &str) -> FileDiff {
        file_diff(Path::new("/w/a.md"), "~/a.md".into(), before, after)
    }

    fn kinds(lines: &[DiffLine]) -> Vec<LineKind> {
        lines.iter().map(|line| line.kind).collect()
    }

    #[test]
    fn identical_files_are_all_unchanged_lines_without_hunks() {
        let diff = diff_of("a\nb\n", "a\nb\n");

        assert_eq!(diff.lines, [same(1, 1, "a"), same(2, 2, "b")]);
        assert_eq!(diff.hunks, Vec::<Hunk>::new());
        assert_eq!(
            (diff.first_line, diff.first_row, diff.added, diff.removed),
            (None, None, 0, 0)
        );
    }

    #[test]
    fn two_empty_files_have_no_lines() {
        let diff = diff_of("", "");

        assert_eq!(
            (diff.lines, diff.rows, diff.hunks),
            (vec![], vec![], vec![])
        );
        assert_eq!(diff.first_line, None);
    }

    #[test]
    fn a_changed_line_shows_removed_before_added_between_its_neighbours() {
        assert_eq!(
            diff_lines("a\nb\nc\n", "a\nB\nc\n"),
            [
                same(1, 1, "a"),
                removed(2, "b"),
                added(2, "B"),
                same(3, 3, "c"),
            ]
        );
    }

    #[test]
    fn a_replaced_run_lists_all_removed_lines_before_all_added_ones() {
        assert_eq!(
            diff_lines("a\nb\nc\nd\n", "a\nX\nY\nZ\nd\n"),
            [
                same(1, 1, "a"),
                removed(2, "b"),
                removed(3, "c"),
                added(2, "X"),
                added(3, "Y"),
                added(4, "Z"),
                same(4, 5, "d"),
            ]
        );
    }

    #[test]
    fn added_lines_into_an_empty_file_and_removed_lines_out_of_one() {
        assert_eq!(diff_lines("", "a\nb\n"), [added(1, "a"), added(2, "b")]);
        assert_eq!(diff_lines("a\nb\n", ""), [removed(1, "a"), removed(2, "b")]);
    }

    #[test]
    fn a_line_added_at_the_end_keeps_the_lines_before_it() {
        assert_eq!(
            diff_lines("a\n", "a\nb\n"),
            [same(1, 1, "a"), added(2, "b")]
        );
    }

    #[test]
    fn lines_that_moved_are_matched_by_the_longest_common_run() {
        assert_eq!(
            diff_lines("a\nb\nc\nd\n", "b\nc\nd\na\n"),
            [
                removed(1, "a"),
                same(2, 1, "b"),
                same(3, 2, "c"),
                same(4, 3, "d"),
                added(4, "a"),
            ]
        );
    }

    #[test]
    fn a_changed_line_ending_shows_as_a_changed_line_with_the_same_text() {
        for (before, after, expected) in [
            (
                "a\nb",
                "a\nb\n",
                vec![same(1, 1, "a"), removed(2, "b"), added(2, "b")],
            ),
            (
                "a\r\nb\r\n",
                "a\nb\r\n",
                vec![removed(1, "a"), added(1, "a"), same(2, 2, "b")],
            ),
        ] {
            assert_eq!(diff_lines(before, after), expected, "{before:?}");
        }
    }

    #[test]
    fn a_middle_within_the_limit_keeps_its_common_lines_and_beyond_it_is_removed_then_added() {
        let common = numbered("m", 2000);
        let before = format!("first\n{}", common.concat());
        let after = format!("{}last\n", common.concat());

        let beyond = diff_lines(&before, &after);

        assert_eq!(beyond.len(), 4002);
        assert!(beyond[..2001].iter().all(|l| l.kind == LineKind::Removed));
        assert!(beyond[2001..].iter().all(|l| l.kind == LineKind::Added));

        let common = numbered("m", 1999);
        let before = format!("first\n{}", common.concat());
        let after = format!("{}last\n", common.concat());

        let within = diff_lines(&before, &after);

        assert_eq!(within.len(), 2001);
        assert_eq!(within[0], removed(1, "first"));
        assert!(within[1..2000].iter().all(|l| l.kind == LineKind::Same));
        assert_eq!(within[2000], added(2000, "last"));
    }

    #[test]
    fn a_change_inside_a_long_file_keeps_every_line_numbered_in_both_files() {
        let before = numbered("l", 10).concat();
        let after = before.replace("l4\n", "x4\n");

        let lines = diff_lines(&before, &after);

        assert_eq!(lines.len(), 11);
        assert_eq!(lines[4], removed(5, "l4"));
        assert_eq!(lines[5], added(5, "x4"));
        assert_eq!(lines[6], same(6, 6, "l5"));
        assert_eq!(lines[10], same(10, 10, "l9"));
    }

    #[test]
    fn rows_pair_removed_and_added_lines_and_leave_a_side_empty_where_one_has_more() {
        let diff = diff_of("a\nb\nc\nd\n", "a\nX\nY\nZ\nd\n");

        assert_eq!(
            diff.rows,
            [
                DiffRow {
                    left: cell(1, "a", false),
                    right: cell(1, "a", false)
                },
                DiffRow {
                    left: cell(2, "b", true),
                    right: cell(2, "X", true)
                },
                DiffRow {
                    left: cell(3, "c", true),
                    right: cell(3, "Y", true)
                },
                DiffRow {
                    left: None,
                    right: cell(4, "Z", true)
                },
                DiffRow {
                    left: cell(4, "d", false),
                    right: cell(5, "d", false)
                },
            ]
        );
    }

    #[test]
    fn rows_of_removed_lines_only_have_an_empty_right_side() {
        let diff = diff_of("a\nb\nc\n", "a\n");

        assert_eq!(
            diff.rows,
            [
                DiffRow {
                    left: cell(1, "a", false),
                    right: cell(1, "a", false)
                },
                DiffRow {
                    left: cell(2, "b", true),
                    right: None
                },
                DiffRow {
                    left: cell(3, "c", true),
                    right: None
                },
            ]
        );
    }

    #[test]
    fn the_review_opens_at_the_first_changed_line_and_row_and_counts_the_changes() {
        let diff = diff_of("a\nb\nc\nd\ne\n", "a\nb\nX\nY\nd\ne\n");

        assert_eq!(diff.first_line, Some(2));
        assert_eq!(diff.first_row, Some(2));
        assert_eq!((diff.added, diff.removed), (2, 1));
        assert_eq!(
            kinds(&diff.lines[2..5]),
            [LineKind::Removed, LineKind::Added, LineKind::Added]
        );
    }

    #[test]
    fn a_change_with_three_lines_around_it_is_one_hunk() {
        let before = numbered("l", 20).concat();
        let after = before.replace("l9\n", "x9\n");

        let diff = diff_of(&before, &after);

        assert_eq!(diff.hunks, [Hunk { start: 6, end: 14 }]);
    }

    #[test]
    fn a_change_at_the_edges_of_the_file_has_its_context_cut_off() {
        let before = numbered("l", 10).concat();

        let at_start = diff_of(&before, &before.replace("l0\n", "x0\n"));
        let at_end = diff_of(&before, &before.replace("l9\n", "x9\n"));

        assert_eq!(at_start.hunks, [Hunk { start: 0, end: 5 }]);
        assert_eq!(at_end.hunks, [Hunk { start: 6, end: 11 }]);
    }

    #[test]
    fn far_apart_changes_are_separate_hunks() {
        let before = numbered("l", 20).concat();
        let after = before.replace("l2\n", "x2\n").replace("l17\n", "x17\n");

        let diff = diff_of(&before, &after);

        assert_eq!(
            diff.hunks,
            [Hunk { start: 0, end: 7 }, Hunk { start: 15, end: 22 }]
        );
    }

    #[test]
    fn changes_whose_context_touches_are_one_hunk_and_with_a_gap_are_two() {
        let before = numbered("l", 10).concat();
        let touching = before.replace("l0\n", "x0\n").replace("l7\n", "x7\n");
        let apart = before.replace("l0\n", "x0\n").replace("l8\n", "x8\n");

        assert_eq!(
            diff_of(&before, &touching).hunks,
            [Hunk { start: 0, end: 12 }]
        );
        assert_eq!(
            diff_of(&before, &apart).hunks,
            [Hunk { start: 0, end: 5 }, Hunk { start: 6, end: 12 }]
        );
    }

    #[test]
    fn a_note_is_serialized_only_when_it_is_set() {
        let plain = serde_json::to_value(diff_of("a\n", "b\n")).unwrap();
        let noted = serde_json::to_value(FileDiff {
            note: Some("Copied from ~/old.md".into()),
            ..diff_of("a\n", "b\n")
        })
        .unwrap();

        assert!(plain.get("note").is_none());
        assert_eq!(noted["note"], "Copied from ~/old.md");
    }

    #[test]
    fn a_file_diff_serializes_with_the_names_the_page_reads() {
        let diff = diff_of("a\n", "b\n");

        assert_eq!(
            serde_json::to_value(&diff).unwrap(),
            serde_json::json!({
                "path": "/w/a.md",
                "displayPath": "~/a.md",
                "lines": [
                    { "kind": "removed", "old": 1, "new": null, "text": "a" },
                    { "kind": "added", "old": null, "new": 1, "text": "b" },
                ],
                "rows": [{
                    "left": { "number": 1, "text": "a", "changed": true },
                    "right": { "number": 1, "text": "b", "changed": true },
                }],
                "hunks": [{ "start": 0, "end": 2 }],
                "firstLine": 0,
                "firstRow": 0,
                "added": 1,
                "removed": 1,
            })
        );
    }
}
