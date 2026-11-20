//! Code blocks colored by their language's grammar: each token in a span named after its kind, which the page's
//! palette colors.

use std::sync::OnceLock;

use syntect::parsing::{ParseState, ScopeStack, ScopeStackOp, SyntaxReference, SyntaxSet};

use super::escape;

/// Grammar scopes by the class they get, checked from the innermost scope out; the first prefix that matches
/// decides, and an empty class leaves the token plain.
const KINDS: &[(&str, &str)] = &[
    ("comment", "hl-comment"),
    ("string", "hl-string"),
    ("constant.numeric", "hl-number"),
    ("constant.language", "hl-number"),
    ("constant.character", "hl-number"),
    ("keyword.operator", ""),
    ("keyword", "hl-keyword"),
    ("storage", "hl-keyword"),
    ("entity.name.tag", "hl-keyword"),
    ("entity.name.function", "hl-function"),
    ("support.function", "hl-function"),
    ("variable.function", "hl-function"),
    ("entity.other.attribute-name", "hl-function"),
    ("entity.name", "hl-type"),
    ("support.type", "hl-type"),
    ("support.class", "hl-type"),
];

/// Loaded once: the grammars take a moment to unpack.
fn syntaxes() -> &'static SyntaxSet {
    static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();
    SYNTAXES.get_or_init(SyntaxSet::load_defaults_newlines)
}

/// Each line of a code block as HTML whose spans close on the line; plain when the language is unknown.
pub fn highlight(lines: &[&str], language: &str) -> Vec<String> {
    let set = syntaxes();
    let Some(syntax) = syntax(set, language) else {
        return lines.iter().map(|line| escape(line)).collect();
    };
    let mut state = ParseState::new(syntax);
    let mut scopes = ScopeStack::new();
    lines
        .iter()
        .map(|line| match state.parse_line(&format!("{line}\n"), set) {
            Ok(ops) => line_html(line, &ops, &mut scopes),
            Err(_) => escape(line),
        })
        .collect()
}

/// TypeScript and the shells go by names the bundled grammars don't know.
fn syntax<'a>(set: &'a SyntaxSet, language: &str) -> Option<&'a SyntaxReference> {
    let language = language.trim().to_lowercase();
    let token = match language.as_str() {
        "" => return None,
        "ts" | "tsx" | "typescript" | "jsx" | "mjs" | "cjs" => "js",
        "shell" | "zsh" | "console" | "bash" => "sh",
        other => other,
    };
    set.find_syntax_by_token(token)
}

fn line_html(line: &str, ops: &[(usize, ScopeStackOp)], scopes: &mut ScopeStack) -> String {
    let mut html = String::new();
    let mut from = 0;
    for (at, op) in ops {
        // Offsets can point past the line, at the newline the grammar was given.
        let at = (*at).min(line.len());
        push_token(&mut html, &line[from..at], scopes);
        from = at;
        let _ = scopes.apply(op);
    }
    push_token(&mut html, &line[from..], scopes);
    html
}

fn push_token(html: &mut String, token: &str, scopes: &ScopeStack) {
    if token.is_empty() {
        return;
    }
    match class(scopes) {
        Some(class) => html.push_str(&format!("<span class=\"{class}\">{}</span>", escape(token))),
        None => html.push_str(&escape(token)),
    }
}

/// The class of the innermost scope that has a kind.
fn class(scopes: &ScopeStack) -> Option<&'static str> {
    scopes
        .as_slice()
        .iter()
        .rev()
        .find_map(|scope| {
            let name = scope.build_string();
            KINDS
                .iter()
                .find(|(prefix, _)| is_kind(&name, prefix))
                .map(|(_, class)| *class)
        })
        .filter(|class| !class.is_empty())
}

/// `string.quoted` is of kind `string`; `stringy` is not.
fn is_kind(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `html` without its spans: the escaped source text.
    fn without_spans(html: &str) -> String {
        let mut out = String::new();
        let mut rest = html;
        while let Some(start) = rest.find("<span") {
            out.push_str(&rest[..start]);
            rest = &rest[start..];
            rest = &rest[rest.find('>').unwrap() + 1..];
        }
        out.push_str(rest);
        out.replace("</span>", "")
    }

    fn balanced(html: &str) -> bool {
        html.matches("<span").count() == html.matches("</span>").count()
    }

    #[test]
    fn rust_keywords_strings_and_comments_get_their_classes() {
        let lines = highlight(&["fn main() {", "    let s = \"hi\"; // note", "}"], "rust");

        assert!(
            lines[0].contains("<span class=\"hl-keyword\">"),
            "{}",
            lines[0]
        );
        assert!(
            lines[1].contains("<span class=\"hl-string\">"),
            "{}",
            lines[1]
        );
        assert!(
            lines[1].contains("<span class=\"hl-comment\">"),
            "{}",
            lines[1]
        );
    }

    #[test]
    fn numbers_get_their_class() {
        let lines = highlight(&["let n = 42;"], "rust");

        assert!(
            lines[0].contains("<span class=\"hl-number\">42</span>"),
            "{}",
            lines[0]
        );
    }

    #[test]
    fn every_line_closes_its_spans_even_inside_a_block_comment() {
        let lines = highlight(&["/* first", "second", "third */ let x = 1;"], "rust");

        assert_eq!(lines.len(), 3);
        for line in &lines {
            assert!(balanced(line), "{line}");
        }
        assert!(lines[1].contains("hl-comment"), "{}", lines[1]);
    }

    #[test]
    fn highlighting_keeps_the_source_text_and_escapes_it() {
        let source = ["let s = \"<b> & </b>\"; // a < b"];

        let lines = highlight(&source, "rust");

        assert_eq!(
            without_spans(&lines[0]),
            "let s = &quot;&lt;b&gt; &amp; &lt;/b&gt;&quot;; // a &lt; b"
        );
        assert!(!lines[0].contains("<b>"));
    }

    #[test]
    fn a_language_without_a_grammar_is_escaped_plain_text() {
        for language in ["nolang", "", "  "] {
            assert_eq!(
                highlight(&["<a & \"b\">", "plain"], language),
                ["&lt;a &amp; &quot;b&quot;&gt;", "plain"],
                "{language:?}"
            );
        }
    }

    #[test]
    fn no_lines_give_no_output() {
        assert!(highlight(&[], "rust").is_empty());
    }

    #[test]
    fn typescript_names_use_the_javascript_grammar() {
        let source = ["const n = \"a\"; // c"];
        let js = highlight(&source, "js");

        assert!(js[0].contains("hl-"), "{}", js[0]);
        for alias in ["ts", "tsx", "typescript", "TypeScript"] {
            assert_eq!(highlight(&source, alias), js, "{alias}");
        }
    }

    #[test]
    fn shell_names_use_the_sh_grammar() {
        let source = ["echo \"hi\" # note"];
        let sh = highlight(&source, "sh");

        assert!(sh[0].contains("hl-string"), "{}", sh[0]);
        for alias in ["bash", "zsh", "shell", "console"] {
            assert_eq!(highlight(&source, alias), sh, "{alias}");
        }
    }

    #[test]
    fn the_language_name_ignores_case() {
        let source = ["fn main() {}"];

        assert_eq!(highlight(&source, "Rust"), highlight(&source, "rust"));
    }
}
