use crate::locale::canonicalize;
use crate::localization::Localization;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Match {
    pub(crate) tag: String,
    pub(crate) quality: f64,
}

impl Localization {
    /// Picks the supported locale for an `Accept-Language` header, the way the PHP package's `LanguageNegotiator`
    /// does. Header values are tried by quality, then by their less specific forms (`pt-BR` also offers `pt`). A tag
    /// matches a locale by code, by [`Locale::regional`](crate::Locale::regional) or by
    /// [`Locale::lang`](crate::Locale::lang). `*` answers the first supported locale. `remote_host` (the
    /// `REMOTE_HOST` of CGI) may carry a country code TLD that names a locale. Nothing matching returns the default
    /// locale.
    ///
    /// ```
    /// use laravel_localized_routes::{Config, Localization, pick};
    ///
    /// let (locales, _) = pick(&["en", "es", "tr"]);
    /// let localization = Localization::new(Config::new(locales)).unwrap();
    /// assert_eq!(localization.negotiate("tr-TR,tr;q=0.9,en;q=0.5", ""), "tr");
    /// assert_eq!(localization.negotiate("de", ""), "en");
    /// ```
    #[must_use]
    pub fn negotiate(&self, accept_language: &str, remote_host: &str) -> String {
        let matches = accepted_languages(accept_language);

        for candidate in &matches {
            let mut key = candidate.tag.as_str();

            if self.inner.by_code.contains_key(key) {
                return key.to_owned();
            }

            if let Some(mapped) = self.inner.config.locales_mapping.get(key) {
                key = mapped;

                if self.inner.by_code.contains_key(key) {
                    return key.to_owned();
                }
            }

            let canonical = canonicalize(key);

            for locale in self.locales() {
                let lang = canonicalize(locale.tag());
                let regional = if locale.regional.is_empty() {
                    String::new()
                } else {
                    canonicalize(&locale.regional)
                };

                if (!regional.is_empty() && regional == canonical) || lang == canonical {
                    return locale.code.clone();
                }
            }
        }

        if matches.iter().any(|candidate| candidate.tag == "*") {
            return self.locales()[0].code.clone();
        }

        if !remote_host.is_empty() {
            let tld = remote_host.rsplit('.').next().unwrap_or_default().to_lowercase();

            if self.inner.by_code.contains_key(&tld) {
                return tld;
            }
        }

        self.default_locale().to_owned()
    }
}

/// Parses an `Accept-Language` header into tags ordered by quality, highest first. An entry without `q` is ranked by
/// its position, so the first listed wins; `*/*` and `x*` forms rank last. Less specific forms of a tag are added
/// just below it.
pub(crate) fn accepted_languages(header: &str) -> Vec<Match> {
    if header.trim().is_empty() {
        return Vec::new();
    }

    let mut explicit: Vec<Match> = Vec::new();
    let mut generic: Vec<Match> = Vec::new();

    for option in header.split(',') {
        let mut fields = option.split(';');
        let tag = fields.next().unwrap_or_default().trim();

        if tag.is_empty() {
            continue;
        }

        let mut quality = 0.0_f64;
        let mut has_quality = false;

        if let Some(second) = fields.next() {
            let raw = second.trim();
            let raw = raw.strip_prefix("q=").unwrap_or(raw);

            quality = raw.parse().unwrap_or(0.0);
            has_quality = true;
        } else if tag == "*/*" {
            (quality, has_quality) = (0.01, true);
        } else if tag.ends_with('*') {
            (quality, has_quality) = (0.02, true);
        }

        if !has_quality {
            quality = f64::from(1000_u32.saturating_sub(u32::try_from(explicit.len()).unwrap_or(u32::MAX)));
        }

        match explicit.iter_mut().find(|entry| entry.tag == tag) {
            Some(entry) => entry.quality = quality,
            None => explicit.push(Match {
                tag: tag.to_owned(),
                quality,
            }),
        }

        let mut parts: Vec<&str> = tag.split('-').collect();

        while parts.len() > 1 {
            parts.pop();
            quality -= 0.001;
            let less_specific = parts.join("-");

            match generic.iter_mut().find(|entry| entry.tag == less_specific) {
                Some(entry) => {
                    if entry.quality > quality {
                        entry.quality = quality;
                    }
                }
                None => generic.push(Match {
                    tag: less_specific,
                    quality,
                }),
            }
        }
    }

    // array_merge($generic, $explicit): generic keys first, explicit values win.
    let mut merged = generic;

    for entry in explicit {
        match merged.iter_mut().find(|existing| existing.tag == entry.tag) {
            Some(existing) => existing.quality = entry.quality,
            None => merged.push(entry),
        }
    }

    merged.sort_by(|a, b| b.quality.total_cmp(&a.quality));

    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Config, Locale, pick};

    fn localization(mutate: impl FnOnce(Config) -> Config) -> Localization {
        let (locales, missing) = pick(&[
            "en", "en-GB", "en-US", "fr", "fr-CA", "az", "zh", "zh-Hant", "es", "uk", "tr",
        ]);
        assert!(missing.is_empty(), "{missing:?}");

        Localization::new(mutate(Config::new(locales))).unwrap()
    }

    /// The vectors of the PHP package's language negotiation tests.
    #[test]
    fn negotiate_matches_the_php_vectors() {
        let localization = localization(|config| config);

        for (header, expected) in [
            ("en-GB", "en-GB"),
            ("en-US", "en-US"),
            ("en-ZA", "en"),
            ("en", "en"),
            ("az-AZ", "az"),
            ("fr-CA,fr;q=0.8", "fr-CA"),
            ("fr-150", "fr"),
            ("zh-Hant-cn", "zh-Hant"),
            ("zh-cn", "zh"),
            ("tr;q=0.4, es;q=0.9", "es"),
            ("de,es;q=0.5", "es"),
            ("*", "en"),
            ("de", "en"),
            ("", "en"),
            ("es, tr", "es"),
            ("tr, es", "tr"),
            ("en_GB", "en"),
            ("tr-TR", "tr"),
        ] {
            assert_eq!(localization.negotiate(header, ""), expected, "{header:?}");
        }
    }

    #[test]
    fn a_mapping_alias_selects_the_mapped_locale() {
        let (mut locales, _) = pick(&["en", "es"]);
        locales.push(Locale::new("uk", "Ukrainian").script("Cyrl"));
        let localization = Localization::new(Config::new(locales).map_locale("en-GB", "uk")).unwrap();

        assert_eq!(localization.negotiate("en-GB", ""), "uk");
    }

    #[test]
    fn the_exact_code_wins_over_its_url_alias() {
        let (locales, _) = pick(&["en-GB", "es"]);
        let config = Config::new(locales).default_locale("en-GB").map_locale("en-GB", "en");
        let localization = Localization::new(config).unwrap();

        assert_eq!(localization.negotiate("en-GB", ""), "en-GB");
    }

    #[test]
    fn the_remote_host_tld_is_a_last_resort() {
        let localization = localization(|config| config);

        assert_eq!(localization.negotiate("", "host.example.es"), "es");
        assert_eq!(localization.negotiate("de", "host.example.com"), "en");
        assert_eq!(localization.negotiate("de", "host.example.TR"), "tr");
    }

    #[test]
    fn accepted_languages_are_ordered_by_quality() {
        let tags: Vec<String> = accepted_languages("fr-CA,fr;q=0.8, en;q=0.5")
            .into_iter()
            .map(|m| m.tag)
            .collect();

        assert_eq!(tags, ["fr-CA", "fr", "en"]);
        assert!(accepted_languages("  ").is_empty());
    }

    #[test]
    fn wildcards_rank_below_explicit_languages() {
        let tags: Vec<String> = accepted_languages("*;q=0.5, de").into_iter().map(|m| m.tag).collect();

        assert_eq!(tags, ["de", "*"]);
    }
}
