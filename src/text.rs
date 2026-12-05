//! Small string helpers for URLs: a forgiving splitter, path escaping and `*` wildcards. They never fail: a string
//! that does not look like a URL is treated as a path.

/// A URL split into its parts, borrowing from the input. Nothing is normalized or decoded.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Parts<'a> {
    /// `scheme://authority`, `//authority` or empty.
    pub(crate) prefix: &'a str,
    pub(crate) scheme: &'a str,
    pub(crate) has_host: bool,
    pub(crate) path: &'a str,
    pub(crate) query: &'a str,
    pub(crate) fragment: &'a str,
}

pub(crate) fn split(input: &str) -> Parts<'_> {
    let (rest, fragment) = input.split_once('#').unwrap_or((input, ""));
    let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));

    let (scheme, after_scheme) = match rest.find("://") {
        Some(at) if is_scheme(&rest[..at]) => (&rest[..at], at + 1),
        _ => ("", 0),
    };

    let after = &rest[after_scheme..];
    let (prefix_end, has_host) = if let Some(authority) = after.strip_prefix("//") {
        let authority_end = authority.find('/').map_or(after.len(), |slash| slash + 2);

        (after_scheme + authority_end, authority_end > 2)
    } else {
        (0, false)
    };

    Parts {
        prefix: &rest[..prefix_end],
        scheme,
        has_host,
        path: &rest[prefix_end..],
        query,
        fragment,
    }
}

fn is_scheme(candidate: &str) -> bool {
    let mut chars = candidate.chars();

    chars.next().is_some_and(|first| first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// `url + ?query + #fragment`, leaving out the empty ones.
pub(crate) fn with_tail(mut url: String, query: &str, fragment: &str) -> String {
    if !query.is_empty() {
        url.push('?');
        url.push_str(query);
    }

    if !fragment.is_empty() {
        url.push('#');
        url.push_str(fragment);
    }

    url
}

/// Percent-decodes (no `+` handling). Invalid escapes or non UTF-8 bytes return the input unchanged.
pub(crate) fn unescape(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'%' {
            let decoded = bytes
                .get(index + 1..index + 3)
                .and_then(|hex| std::str::from_utf8(hex).ok())
                .and_then(|hex| u8::from_str_radix(hex, 16).ok());

            match decoded {
                Some(byte) => {
                    out.push(byte);
                    index += 3;
                }
                None => return input.to_owned(),
            }
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }

    String::from_utf8(out).unwrap_or_else(|_| input.to_owned())
}

/// Escapes one path segment: everything but letters, digits and `- _ . ~ $ & + = : @` becomes `%XX`.
pub(crate) fn escape_segment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());

    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'-' | b'_' | b'.' | b'~' | b'$' | b'&' | b'+' | b'=' | b':' | b'@'
            )
        {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }

    out
}

/// Matches text against a pattern where `*` stands for any run of characters.
pub(crate) fn wildcard(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();

    if parts.len() == 1 {
        return pattern == text;
    }

    let Some(mut text) = text.strip_prefix(parts[0]) else {
        return false;
    };

    for middle in &parts[1..parts.len() - 1] {
        match text.find(middle) {
            Some(at) => text = &text[at + middle.len()..],
            None => return false,
        }
    }

    text.ends_with(parts[parts.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_handles_absolute_relative_and_scheme_relative_urls() {
        let absolute = split("https://example.com:8080/a/b?x=1#top");
        assert_eq!(
            (absolute.prefix, absolute.scheme, absolute.has_host, absolute.path),
            ("https://example.com:8080", "https", true, "/a/b")
        );
        assert_eq!((absolute.query, absolute.fragment), ("x=1", "top"));

        let host_only = split("http://example.com");
        assert_eq!((host_only.prefix, host_only.path), ("http://example.com", ""));

        let relative = split("manage/0?ex=2&ex2=a");
        assert_eq!(
            (relative.prefix, relative.path, relative.query),
            ("", "manage/0", "ex=2&ex2=a")
        );

        let scheme_relative = split("//cdn.example.com/x");
        assert_eq!(
            (scheme_relative.prefix, scheme_relative.scheme, scheme_relative.path),
            ("//cdn.example.com", "", "/x")
        );

        let odd = split("not a scheme://x/y");
        assert_eq!((odd.prefix, odd.path), ("", "not a scheme://x/y"));
    }

    #[test]
    fn unescape_decodes_and_never_fails() {
        assert_eq!(unescape("a%20b"), "a b");
        assert_eq!(unescape("%C3%A7"), "ç");
        assert_eq!(unescape("a+b"), "a+b");
        assert_eq!(unescape("100%"), "100%");
        assert_eq!(unescape("%FF"), "%FF");
    }

    #[test]
    fn escape_segment_keeps_path_safe_characters() {
        assert_eq!(escape_segment("a b"), "a%20b");
        assert_eq!(escape_segment("a/b?c"), "a%2Fb%3Fc");
        assert_eq!(escape_segment("ç"), "%C3%A7");
        assert_eq!(escape_segment("a-b_c.d~e$&+=:@"), "a-b_c.d~e$&+=:@");
    }

    #[test]
    fn wildcard_matches_like_the_php_str_is() {
        assert!(wildcard("api/*", "api/v1/users"));
        assert!(wildcard("*.json", "a/b.json"));
        assert!(wildcard("a*c*e", "abcde"));
        assert!(!wildcard("api/*", "apix"));
        assert!(wildcard("skipped", "skipped"));
        assert!(!wildcard("skipped", "skipped/more"));
        assert!(wildcard("*", ""));
    }

    #[test]
    fn with_tail_orders_query_before_fragment() {
        assert_eq!(with_tail("/x".into(), "a=1", "top"), "/x?a=1#top");
        assert_eq!(with_tail("/x".into(), "", ""), "/x");
    }
}
