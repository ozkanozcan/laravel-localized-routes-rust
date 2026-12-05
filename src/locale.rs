use crate::known_data::KNOWN;

/// One supported locale, like an entry of the `supportedLocales` array of the PHP package.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Locale {
    /// The locale key, such as `en` or `pt-BR`. It is compared with the first URL segment (see
    /// [`Config::mapping`](crate::Config::mapping) for URL aliases).
    pub code: String,
    /// The English name, such as `Spanish`.
    pub name: String,
    /// The name in the language itself, such as `español`.
    pub native: String,
    /// The ISO 15924 script code, such as `Latn` or `Arab`.
    pub script: String,
    /// The platform locale, such as `es_ES`. It also takes part in language negotiation.
    pub regional: String,
    /// The language tag used when negotiating with `Accept-Language`. Empty means [`code`](Self::code).
    pub lang: String,
    /// Overrides the text direction (`ltr` or `rtl`). Empty derives it from the script.
    pub dir: String,
}

impl Locale {
    /// A locale with a code and an English name; everything else is empty.
    #[must_use]
    pub fn new(code: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            name: name.into(),
            ..Self::default()
        }
    }

    /// Sets the native name.
    #[must_use]
    pub fn native(mut self, native: impl Into<String>) -> Self {
        self.native = native.into();
        self
    }

    /// Sets the ISO 15924 script code.
    #[must_use]
    pub fn script(mut self, script: impl Into<String>) -> Self {
        self.script = script.into();
        self
    }

    /// Sets the platform locale, such as `es_ES`.
    #[must_use]
    pub fn regional(mut self, regional: impl Into<String>) -> Self {
        self.regional = regional.into();
        self
    }

    /// Sets the language tag used for `Accept-Language` matching.
    #[must_use]
    pub fn lang(mut self, lang: impl Into<String>) -> Self {
        self.lang = lang.into();
        self
    }

    /// Forces the text direction, `ltr` or `rtl`.
    #[must_use]
    pub fn dir(mut self, dir: impl Into<String>) -> Self {
        self.dir = dir.into();
        self
    }

    /// `rtl` or `ltr`. An explicit [`dir`](Self::dir) wins; otherwise the scripts `Arab`, `Hebr`, `Mong`, `Tfng` and
    /// `Thaa` are right to left.
    #[must_use]
    pub fn direction(&self) -> &str {
        if !self.dir.is_empty() {
            return &self.dir;
        }

        match self.script.as_str() {
            "Arab" | "Hebr" | "Mong" | "Tfng" | "Thaa" => "rtl",
            _ => "ltr",
        }
    }

    /// The language tag for `hreflang` attributes and `Accept-Language` matching: [`lang`](Self::lang), or
    /// [`code`](Self::code).
    #[must_use]
    pub fn tag(&self) -> &str {
        if self.lang.is_empty() { &self.code } else { &self.lang }
    }
}

/// The locale of the built-in table (the 297 entries of the PHP package's example configuration) for a code such as
/// `tr` or `pt-BR`.
#[must_use]
pub fn known(code: &str) -> Option<Locale> {
    KNOWN
        .iter()
        .find(|row| row.0 == code)
        .map(|&(code, name, native, script, regional)| Locale {
            code: code.to_owned(),
            name: name.to_owned(),
            native: native.to_owned(),
            script: script.to_owned(),
            regional: regional.to_owned(),
            lang: String::new(),
            dir: String::new(),
        })
}

/// The built-in locales for the codes, in the order given, and the codes the table does not have (so a typo in
/// configuration can be reported).
#[must_use]
pub fn pick<S: AsRef<str>>(codes: &[S]) -> (Vec<Locale>, Vec<String>) {
    let mut locales = Vec::new();
    let mut missing = Vec::new();

    for code in codes {
        match known(code.as_ref()) {
            Some(locale) => locales.push(locale),
            None => missing.push(code.as_ref().to_owned()),
        }
    }

    (locales, missing)
}

/// The codes of the built-in table, in table order.
#[must_use]
pub fn known_codes() -> Vec<&'static str> {
    KNOWN.iter().map(|row| row.0).collect()
}

/// Imitates intl's `Locale::canonicalize` for the common shapes: `en-gb`, `en_GB` and `EN-gb` become `en_GB`,
/// `zh-hans-cn` becomes `zh_Hans_CN`. Other input has `-` replaced by `_`.
pub(crate) fn canonicalize(tag: &str) -> String {
    let tag = tag.replace('-', "_");
    let tag = tag.trim();

    if tag.is_empty() || tag == "*" {
        return tag.to_owned();
    }

    tag.split('_')
        .enumerate()
        .map(|(index, part)| {
            let length = part.chars().count();

            if index == 0 {
                part.to_lowercase()
            } else if length == 4 {
                let mut chars = part.chars();
                let first = chars
                    .next()
                    .map(|c| c.to_uppercase().collect::<String>())
                    .unwrap_or_default();

                first + &chars.as_str().to_lowercase()
            } else if length == 2 || length == 3 {
                part.to_uppercase()
            } else {
                part.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalize_matches_intl_for_common_shapes() {
        for (input, expected) in [
            ("en-gb", "en_GB"),
            ("EN_us", "en_US"),
            ("zh-hans-cn", "zh_Hans_CN"),
            ("fr", "fr"),
            ("*", "*"),
            ("", ""),
        ] {
            assert_eq!(canonicalize(input), expected, "{input}");
        }
    }

    #[test]
    fn direction_follows_the_script_unless_forced() {
        assert_eq!(known("ar").unwrap().direction(), "rtl");
        assert_eq!(known("he").unwrap().direction(), "rtl");
        assert_eq!(known("tr").unwrap().direction(), "ltr");
        assert_eq!(Locale::new("x", "X").dir("rtl").direction(), "rtl");
        assert_eq!(Locale::new("x", "X").script("Latn").direction(), "ltr");
    }

    #[test]
    fn the_table_has_the_php_entries() {
        assert_eq!(known_codes().len(), 297);

        let en = known("en").unwrap();
        assert_eq!(
            (en.name.as_str(), en.regional.as_str(), en.native.as_str()),
            ("English", "en_GB", "English")
        );

        let es = known("es").unwrap();
        assert_eq!(
            (es.name.as_str(), es.regional.as_str(), es.native.as_str()),
            ("Spanish", "es_ES", "español")
        );
        assert!(known("xx").is_none());
    }

    #[test]
    fn pick_keeps_the_order_and_reports_missing_codes() {
        let (locales, missing) = pick(&["tr", "xx", "en"]);

        assert_eq!(
            locales.iter().map(|l| l.code.as_str()).collect::<Vec<_>>(),
            ["tr", "en"]
        );
        assert_eq!(missing, ["xx"]);
    }

    #[test]
    fn tag_prefers_lang() {
        assert_eq!(Locale::new("en", "English").tag(), "en");
        assert_eq!(Locale::new("en", "English").lang("en-GB").tag(), "en-GB");
    }
}
