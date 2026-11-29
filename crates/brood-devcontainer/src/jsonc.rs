//! JSON with comments and trailing commas, as `devcontainer.json` allows it
//! (API-devcontainer-json-subset-with-features §2).

/// The text with its comments blanked and its trailing commas removed, so that a JSON parser reads
/// it. Line and column numbers stay as they were, since comments turn into spaces.
pub(crate) fn strip(text: &str) -> String {
    // A byte order mark, which editors on Windows write, is no JSON.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '"' => {
                // A string, copied as it is, escapes included.
                out.push(c);
                i += 1;
                while i < chars.len() {
                    out.push(chars[i]);
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        out.push(chars[i + 1]);
                        i += 2;
                        continue;
                    }
                    i += 1;
                    if chars[i - 1] == '"' {
                        break;
                    }
                }
            }
            '/' if chars.get(i + 1) == Some(&'/') => {
                while i < chars.len() && chars[i] != '\n' {
                    out.push(' ');
                    i += 1;
                }
            }
            '/' if chars.get(i + 1) == Some(&'*') => {
                out.push_str("  ");
                i += 2;
                while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                    out.push(if chars[i] == '\n' { '\n' } else { ' ' });
                    i += 1;
                }
                if i < chars.len() {
                    out.push_str("  ");
                    i += 2;
                }
            }
            ',' if next_significant(&chars, i + 1).is_some_and(|n| n == '}' || n == ']') => {
                out.push(' ');
                i += 1;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// The next character after `from` that is neither white space nor inside a comment.
fn next_significant(chars: &[char], mut from: usize) -> Option<char> {
    while from < chars.len() {
        match chars[from] {
            c if c.is_whitespace() => from += 1,
            '/' if chars.get(from + 1) == Some(&'/') => {
                while from < chars.len() && chars[from] != '\n' {
                    from += 1;
                }
            }
            '/' if chars.get(from + 1) == Some(&'*') => {
                from += 2;
                while from < chars.len()
                    && !(chars[from] == '*' && chars.get(from + 1) == Some(&'/'))
                {
                    from += 1;
                }
                from += 2;
            }
            c => return Some(c),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::strip;

    fn parse(text: &str) -> serde_json::Value {
        serde_json::from_str(&strip(text)).expect("valid after strip")
    }

    #[test]
    fn comments_and_trailing_commas_go() {
        let text = r#"{
            // a line comment
            "image": "debian", /* a block
            comment */ "mounts": [ "a", "b", ],
            "env": { "A": "1", /* last */ },
        }"#;
        let value = parse(text);
        assert_eq!(value["image"], "debian");
        assert_eq!(value["mounts"][1], "b");
        assert_eq!(value["env"]["A"], "1");
    }

    #[test]
    fn strings_keep_slashes_commas_and_escaped_quotes() {
        let value = parse(r#"{ "url": "http://x/*y*/", "q": "a \"//\" b", "c": ",]" }"#);
        assert_eq!(value["url"], "http://x/*y*/");
        assert_eq!(value["q"], "a \"//\" b");
        assert_eq!(value["c"], ",]");
    }

    #[test]
    fn line_numbers_stay() {
        let stripped = strip("{\n/* one\ntwo */\n\"a\": 1\n}");
        assert_eq!(stripped.lines().count(), 5);
    }

    #[test]
    fn a_byte_order_mark_and_a_comment_before_a_bracket_are_dropped() {
        assert_eq!(
            parse("\u{feff}[1, /* x */ 2, // y\n]"),
            serde_json::json!([1, 2])
        );
    }
}
