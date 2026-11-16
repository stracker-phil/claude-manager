//! Human names for slugs: `write-sql-query` → "Write SQL query", `git/commit` → "Git / Commit".

/// Words written in capitals wherever they appear in a slug.
const ACRONYMS: &[&str] = &[
    "ai", "api", "aws", "cd", "ci", "cli", "css", "csv", "db", "docx", "gcp", "html", "http", "id",
    "js", "json", "jwt", "llm", "mcp", "md", "pdf", "php", "pptx", "pr", "qa", "rest", "sdk",
    "seo", "sql", "ts", "ui", "url", "ux", "xlsx", "yaml",
];

/// The slug as words: without a `plugin:` namespace or `.md`, separators as spaces, the first word
/// capitalized, acronyms in capitals, words that already mix cases kept.
pub fn humanize(slug: &str) -> String {
    let name = slug.rsplit(':').next().unwrap_or(slug);
    let name = name
        .strip_suffix(".md")
        .or_else(|| name.strip_suffix(".MD"))
        .unwrap_or(name);
    let human = name
        .split('/')
        .map(humanize_segment)
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join(" / ");
    if human.is_empty() {
        slug.to_string()
    } else {
        human
    }
}

fn humanize_segment(segment: &str) -> String {
    segment
        .split(['-', '_', ' ', '\t'])
        .filter(|word| !word.is_empty())
        .enumerate()
        .map(|(index, word)| humanize_word(word, index))
        .collect::<Vec<_>>()
        .join(" ")
}

fn humanize_word(word: &str, index: usize) -> String {
    let lower = word.to_lowercase();
    if ACRONYMS.contains(&lower.as_str()) {
        return word.to_uppercase();
    }
    if word != lower || index > 0 {
        return word.to_string();
    }
    let mut chars = word.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_become_sentence_case_words() {
        for (slug, expected) in [
            ("release-notes", "Release notes"),
            ("my_cool_skill", "My cool skill"),
            ("review-kit:pr-checklist", "PR checklist"),
            ("git/commit", "Git / Commit"),
            ("plugin:git/commit", "Git / Commit"),
            ("write-sql-query", "Write SQL query"),
            ("ci-setup", "CI setup"),
        ] {
            assert_eq!(humanize(slug), expected, "{slug}");
        }
    }

    #[test]
    fn words_that_mix_cases_are_kept() {
        for (slug, expected) in [
            ("GitHub-actions", "GitHub actions"),
            ("iOS-release", "iOS release"),
            ("README", "README"),
        ] {
            assert_eq!(humanize(slug), expected, "{slug}");
        }
    }

    #[test]
    fn a_markdown_extension_is_dropped() {
        for (slug, expected) in [
            ("style-guide.md", "Style guide"),
            ("notes/api-design.md", "Notes / API design"),
            ("README.MD", "README"),
        ] {
            assert_eq!(humanize(slug), expected, "{slug}");
        }
    }

    #[test]
    fn a_slug_without_words_stays_as_it_is() {
        for slug in ["", "---", "/"] {
            assert_eq!(humanize(slug), slug, "{slug:?}");
        }
    }
}
