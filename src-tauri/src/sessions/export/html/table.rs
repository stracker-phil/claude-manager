//! A Markdown table in Claude's text as an HTML table, its columns aligned as the delimiter row says.

use super::lines::inline_html;

/// How many of `lines` form a table: a header row, a delimiter row such as `|---|:-:|`, then the rows that
/// start with `|`.
pub fn table_rows(lines: &[&str]) -> Option<usize> {
    let is_row = |line: &str| line.trim_start().starts_with('|');
    let delimiter = lines
        .get(1)
        .filter(|line| is_row(line))
        .map(|line| cells(line))?;
    if !is_row(lines[0]) || !delimiter.iter().all(|cell| is_delimiter(cell)) {
        return None;
    }
    Some(2 + lines[2..].iter().take_while(|line| is_row(line)).count())
}

fn is_delimiter(cell: &str) -> bool {
    let dashes = cell.trim().trim_start_matches(':').trim_end_matches(':');
    !dashes.is_empty() && dashes.chars().all(|c| c == '-')
}

/// The table `table_rows` found.
pub fn table_html(lines: &[&str]) -> String {
    let classes: Vec<&str> = cells(lines[1])
        .iter()
        .map(|cell| {
            let cell = cell.trim();
            match (cell.starts_with(':'), cell.ends_with(':')) {
                (true, true) => " class=\"center\"",
                (false, true) => " class=\"right\"",
                _ => "",
            }
        })
        .collect();
    let row = |line: &str, tag: &str| {
        let row_html: String = cells(line)
            .iter()
            .enumerate()
            .map(|(index, cell)| {
                let class = classes.get(index).copied().unwrap_or("");
                format!("<{tag}{class}>{}</{tag}>", inline_html(cell.trim()))
            })
            .collect();
        format!("<tr>{row_html}</tr>")
    };
    let body: String = lines[2..].iter().map(|line| row(line, "td")).collect();
    format!(
        "<table class=\"md\"><thead>{}</thead><tbody>{body}</tbody></table>",
        row(lines[0], "th")
    )
}

/// A table row's cells: split at `|` outside inline code, `\|` kept as a `|`.
fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line
        .strip_suffix('|')
        .filter(|_| !line.ends_with("\\|"))
        .unwrap_or(line);
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut in_code = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                current.push('|');
                chars.next();
            }
            '|' if !in_code => cells.push(std::mem::take(&mut current)),
            _ => {
                if c == '`' {
                    in_code = !in_code;
                }
                current.push(c);
            }
        }
    }
    cells.push(current);
    cells
}
