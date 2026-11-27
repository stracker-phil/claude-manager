//! Secrets inside values the detail shows as they are: a password or token in a server's URL, and the value of a
//! secret-looking option among its arguments. Names decide, as for variables and headers (`is_secret_name`).

use url::Url;

use super::properties::{MASK, is_secret_name};

/// `url` with its password and the values of secret-looking query parameters masked; anything that isn't a URL
/// with either stays as written.
pub fn masked_url(text: &str) -> String {
    let Ok(mut url) = Url::parse(text) else {
        return text.to_string();
    };
    let has_password = url.password().is_some();
    let has_secret_query = url.query_pairs().any(|(name, _)| is_secret_name(&name));
    if !has_password && !has_secret_query {
        return text.to_string();
    }
    if has_password {
        // Only a URL that can't carry a password refuses, and that one has none.
        let _ = url.set_password(Some(MASK));
    }
    if has_secret_query {
        mask_secret_query(&mut url);
    }
    // The mask reads better as written than percent-encoded.
    url.as_str().replace(&encoded_mask(), MASK)
}

fn mask_secret_query(url: &mut Url) {
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(name, value)| {
            let value = if is_secret_name(&name) {
                MASK.to_string()
            } else {
                value.into_owned()
            };
            (name.into_owned(), value)
        })
        .collect();
    url.query_pairs_mut().clear().extend_pairs(pairs);
}

fn encoded_mask() -> String {
    url::form_urlencoded::byte_serialize(MASK.as_bytes()).collect()
}

/// A command's arguments with the value of each secret-looking option masked (`--api-key=…`, and the argument
/// after `--token`), and URLs as `masked_url` shows them.
pub fn masked_args(args: &[String]) -> Vec<String> {
    let mut masked = Vec::with_capacity(args.len());
    let mut value_follows = false;
    for arg in args {
        let is_option = arg.starts_with('-');
        if value_follows && !is_option {
            masked.push(MASK.to_string());
        } else if let Some((name, _)) = arg
            .split_once('=')
            .filter(|(name, _)| is_secret_option(name))
        {
            masked.push(format!("{name}={MASK}"));
        } else {
            masked.push(masked_url(arg));
        }
        value_follows = is_option && !arg.contains('=') && is_secret_option(arg);
    }
    masked
}

fn is_secret_option(name: &str) -> bool {
    name.starts_with('-') && is_secret_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn a_password_in_a_url_shows_as_the_mask() {
        assert_eq!(
            masked_url("https://admin:hunter2@db.example.com/mcp"),
            format!("https://admin:{MASK}@db.example.com/mcp")
        );
    }

    #[test]
    fn secret_looking_query_parameters_are_masked_and_others_stay() {
        for (input, expected) in [
            (
                "https://api.example.com/mcp?token=abc123&page=2".to_string(),
                format!("https://api.example.com/mcp?token={MASK}&page=2"),
            ),
            (
                "https://api.example.com/mcp?region=eu&api_key=abc123".to_string(),
                format!("https://api.example.com/mcp?region=eu&api_key={MASK}"),
            ),
        ] {
            assert_eq!(masked_url(&input), expected, "{input}");
        }
    }

    #[test]
    fn a_password_and_a_secret_query_are_both_masked() {
        assert_eq!(
            masked_url("https://admin:hunter2@example.com/mcp?token=abc"),
            format!("https://admin:{MASK}@example.com/mcp?token={MASK}")
        );
    }

    #[test]
    fn a_url_without_secrets_is_returned_as_written() {
        for input in [
            "https://example.com",
            "HTTPS://Example.com/a/../b?x=1&y=%20",
            "https://user@example.com/mcp",
        ] {
            assert_eq!(masked_url(input), input);
        }
    }

    #[test]
    fn text_that_is_no_url_is_returned_unchanged() {
        for input in ["npx -y pkg", "", "--token=abc", "/usr/local/bin/node"] {
            assert_eq!(masked_url(input), input, "{input}");
        }
    }

    #[test]
    fn the_value_of_a_secret_option_with_an_equals_sign_is_masked() {
        assert_eq!(
            masked_args(&args(&["--api-key=abc", "--mode=fast"])),
            [format!("--api-key={MASK}"), "--mode=fast".to_string()]
        );
    }

    #[test]
    fn the_argument_after_a_secret_option_is_masked() {
        assert_eq!(
            masked_args(&args(&["--token", "abc", "serve"])),
            ["--token".to_string(), MASK.to_string(), "serve".to_string()]
        );
    }

    #[test]
    fn an_option_after_a_secret_option_is_not_masked() {
        assert_eq!(
            masked_args(&args(&["--token", "--verbose", "serve"])),
            ["--token", "--verbose", "serve"]
        );
    }

    #[test]
    fn ordinary_arguments_stay_untouched() {
        let items = ["-y", "@example/postgres-mcp", "--port", "8080"];

        assert_eq!(masked_args(&args(&items)), items);
    }

    #[test]
    fn url_arguments_are_masked_as_urls() {
        assert_eq!(
            masked_args(&args(&["https://admin:hunter2@example.com/x?token=abc"])),
            [format!("https://admin:{MASK}@example.com/x?token={MASK}")]
        );
    }
}
