//! What an export leaves out of the text it shares: the home folder's path, and email addresses and token-like
//! strings.

/// Written in place of an email address, and of an API key, password or token.
const EMAIL_MASK: &str = "[email]";
const SECRET_MASK: &str = "[secret]";

/// Prefixes API keys and tokens of common services start with.
const KEY_PREFIXES: &[&str] = &[
    "sk-",
    "sk_",
    "pk_live_",
    "rk_live_",
    "ghp_",
    "gho_",
    "ghs_",
    "ghu_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "npm_",
    "xoxa-",
    "xoxb-",
    "xoxp-",
    "xapp-",
    "AKIA",
    "ASIA",
    "AIza",
    // A JSON Web Token: the Base64 of `{"`.
    "eyJ",
];
/// `name=value` pairs whose value is masked, matched in lowercase.
const SECRET_NAMES: [&str; 5] = ["token", "secret", "password", "passwd", "api"];
const MIN_KEY_LEN: usize = 16;
const MIN_TOKEN_LEN: usize = 24;

#[derive(Debug, Clone, Default)]
pub struct Redactor {
    /// The home folder's path, written as `~`; `None` keeps paths as they are.
    pub home: Option<String>,
    pub secrets: bool,
}

impl Redactor {
    pub fn apply(&self, text: &str) -> String {
        let text = match self.home.as_deref().filter(|home| home.len() > 1) {
            Some(home) => {
                // Claude Code names a project's log folder after its path with `-` for `/`, so there `-` ends a
                // segment too.
                let encoded = home.replace('/', "-");
                let plain = with_tilde(text, home, &['_', '-']);
                with_tilde(&plain, &encoded, &['_'])
            }
            None => text.to_string(),
        };
        if self.secrets { masked(&text) } else { text }
    }
}

/// `text` with every `home` that ends a path segment written as `~`, so `/Users/al` leaves `/Users/alex` alone;
/// besides letters and digits, `name_chars` continue a segment.
fn with_tilde(text: &str, home: &str, name_chars: &[char]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(home) {
        let after = &rest[at + home.len()..];
        let ends_segment = after
            .chars()
            .next()
            .is_none_or(|next| !(next.is_alphanumeric() || name_chars.contains(&next)));
        out.push_str(&rest[..at]);
        out.push_str(if ends_segment { "~" } else { home });
        rest = after;
    }
    out.push_str(rest);
    out
}

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "_-.+=@%".contains(c)
}

fn masked(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run = String::new();
    for c in text.chars() {
        if is_token_char(c) {
            run.push(c);
        } else {
            out.push_str(&masked_run(&run));
            run.clear();
            out.push(c);
        }
    }
    out.push_str(&masked_run(&run));
    out
}

/// One run of token characters, masked when it's an address or a secret; a trailing `.` stays.
fn masked_run(run: &str) -> String {
    let word = run.trim_end_matches('.');
    let tail = &run[word.len()..];
    if is_email(word) {
        return format!("{EMAIL_MASK}{tail}");
    }
    if let Some((name, value)) = word.split_once('=')
        && !value.is_empty()
        && is_secret_name(name)
    {
        return format!("{name}={SECRET_MASK}{tail}");
    }
    if is_secret(word) {
        return format!("{SECRET_MASK}{tail}");
    }
    run.to_string()
}

fn is_secret_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    SECRET_NAMES.iter().any(|secret| lower.contains(secret))
}

fn is_email(word: &str) -> bool {
    let Some((local, domain)) = word.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && local.chars().next().is_some_and(char::is_alphanumeric)
        && domain.contains('.')
        && !domain.contains('@')
        && domain
            .chars()
            .last()
            .is_some_and(|c| c.is_ascii_alphabetic())
}

/// A known key prefix, or a long run of mixed-case letters and digits; hashes and UUIDs (hex only) are no secrets.
fn is_secret(word: &str) -> bool {
    if word.len() >= MIN_KEY_LEN && KEY_PREFIXES.iter().any(|prefix| word.starts_with(prefix)) {
        return true;
    }
    word.len() >= MIN_TOKEN_LEN
        && word.chars().any(|c| c.is_ascii_uppercase())
        && word.chars().any(|c| c.is_ascii_lowercase())
        && word.chars().any(|c| c.is_ascii_digit())
        && !word.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> Redactor {
        Redactor {
            home: Some("/Users/alex".into()),
            secrets: false,
        }
    }

    fn secrets() -> Redactor {
        Redactor {
            home: None,
            secrets: true,
        }
    }

    #[test]
    fn the_home_path_is_written_as_a_tilde_where_it_ends_a_path_segment() {
        for (input, expected) in [
            ("/Users/alex/x", "~/x"),
            ("cd /Users/alex", "cd ~"),
            ("/Users/alex and /Users/alex/y", "~ and ~/y"),
            ("/Users/alexander/x", "/Users/alexander/x"),
            ("/Users/alex_old/x", "/Users/alex_old/x"),
            ("/Users/alex-smith/x", "/Users/alex-smith/x"),
            ("/Users/al/x", "/Users/al/x"),
            ("nothing to hide", "nothing to hide"),
        ] {
            assert_eq!(home().apply(input), expected, "{input}");
        }
    }

    #[test]
    fn the_encoded_home_of_a_log_folder_is_written_as_a_tilde() {
        assert_eq!(home().apply("-Users-alex-Coding-app"), "~-Coding-app");
    }

    #[test]
    fn without_a_home_paths_stay_as_they_are() {
        let redactor = Redactor {
            home: None,
            secrets: false,
        };

        assert_eq!(redactor.apply("/Users/alex/x"), "/Users/alex/x");
    }

    #[test]
    fn email_addresses_are_masked_and_a_trailing_period_stays() {
        for (input, expected) in [
            ("write to alex@example.com", "write to [email]"),
            ("write to alex@example.com.", "write to [email]."),
            ("a.b+tag@mail.example.com, ok", "[email], ok"),
            ("install @types/node", "install @types/node"),
            ("meet @ noon", "meet @ noon"),
        ] {
            assert_eq!(secrets().apply(input), expected, "{input}");
        }
    }

    #[test]
    fn keys_with_a_known_prefix_are_masked_from_16_characters() {
        for (input, expected) in [
            ("key sk-abcdefghijklmnop1234", "key [secret]"),
            ("ghp_abcdefghijklmnopqrstuvwx", "[secret]"),
            ("AKIAABCDEFGHIJKLMNOP.", "[secret]."),
            ("sk-short", "sk-short"),
            (
                "risk-assessment-of-the-whole-thing",
                "risk-assessment-of-the-whole-thing",
            ),
        ] {
            assert_eq!(secrets().apply(input), expected, "{input}");
        }
    }

    #[test]
    fn every_known_key_prefix_masks_a_long_enough_run_and_spares_a_short_word() {
        for prefix in KEY_PREFIXES {
            let long = format!("{prefix}{}", "abcdefghijklmnop");
            let short = format!("{prefix}ab");

            assert_eq!(
                secrets().apply(&format!("key {long}.")),
                "key [secret].",
                "{long}"
            );
            assert_eq!(secrets().apply(&short), short, "{short}");
        }
        for (input, expected) in [
            ("ghs_abcdefghijklmnop", "[secret]"),
            ("npm_abcdefghijklmnop", "[secret]"),
            ("xapp-abcdefghijklmnop", "[secret]"),
            ("pk_live_abcdefghijklmnop", "[secret]"),
            ("eyJhbGciOiJIUzI1NiJ9.e30.abc", "[secret]"),
            ("npm_install", "npm_install"),
            ("ASIAN", "ASIAN"),
            ("eyJhbGci", "eyJhbGci"),
        ] {
            assert_eq!(secrets().apply(input), expected, "{input}");
        }
    }

    #[test]
    fn a_long_run_of_mixed_case_letters_and_digits_is_masked() {
        for (input, expected) in [
            ("aB3dE5gH7jK9mN1pQ3sT5vW7xY", "[secret]"),
            ("token aB3dE5gH7jK9mN1pQ3sT5vW7 end", "token [secret] end"),
            ("aB3dE5gH7jK9mN1pQ3sT5v", "aB3dE5gH7jK9mN1pQ3sT5v"),
            ("abcdefghijklmnopqrstuvwxyz", "abcdefghijklmnopqrstuvwxyz"),
        ] {
            assert_eq!(secrets().apply(input), expected, "{input}");
        }
    }

    #[test]
    fn hashes_uuids_and_commit_ids_are_no_secrets() {
        for input in [
            "3f786850e387550fdab836ed7e6dc881de23001b",
            "123e4567-e89b-12d3-a456-426614174000",
            "commit 9fceb02",
        ] {
            assert_eq!(secrets().apply(input), input, "{input}");
        }
    }

    #[test]
    fn the_value_of_a_secret_named_pair_is_masked() {
        for (input, expected) in [
            ("password=hunter2", "password=[secret]"),
            ("export API_TOKEN=abc", "export API_TOKEN=[secret]"),
            ("db_passwd=x.", "db_passwd=[secret]."),
            ("color=blue", "color=blue"),
            ("token=", "token="),
        ] {
            assert_eq!(secrets().apply(input), expected, "{input}");
        }
    }

    #[test]
    fn ordinary_words_and_paths_are_left_alone() {
        let text = "Refactor the sync queue in src/sync/queue.ts, then run cargo test -p app.";

        assert_eq!(secrets().apply(text), text);
    }

    #[test]
    fn secrets_stay_when_masking_is_off() {
        let redactor = Redactor {
            home: None,
            secrets: false,
        };
        let text = "alex@example.com sk-abcdefghijklmnop1234 password=hunter2";

        assert_eq!(redactor.apply(text), text);
    }

    #[test]
    fn home_and_secrets_are_applied_together() {
        let redactor = Redactor {
            home: Some("/Users/alex".into()),
            secrets: true,
        };

        assert_eq!(
            redactor.apply("/Users/alex/.env has alex@example.com"),
            "~/.env has [email]"
        );
    }
}
