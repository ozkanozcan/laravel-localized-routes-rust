use std::collections::{BTreeMap, BTreeSet};

use crate::error::{Error, Result};
use crate::locale::Locale;

/// The settings of the package, like `config/laravellocalization.php` of the PHP package.
///
/// ```
/// use laravel_localized_routes::{Config, pick};
///
/// let (locales, _) = pick(&["en", "es", "tr"]);
/// let config = Config::new(locales).hide_default_locale_in_url(true).default_locale("en");
/// assert!(config.hide_default_locale_in_url);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The supported locales in configuration order (`supportedLocales`). The first one is what a `*`
    /// `Accept-Language` answers. Required.
    pub locales: Vec<Locale>,
    /// The application's default locale (the PHP package reads `app.locale`). It must be one of
    /// [`locales`](Self::locales).
    pub default_locale: String,
    /// Negotiates the locale from the `Accept-Language` header when the URL names none (`useAcceptLanguageHeader`).
    pub use_accept_language_header: bool,
    /// Leaves the prefix off URLs of the default locale (`hideDefaultLocaleInURL`).
    pub hide_default_locale_in_url: bool,
    /// Locale codes in the order language selectors show them (`localesOrder`). Locales that are not listed follow in
    /// configuration order.
    pub locales_order: Vec<String>,
    /// Maps a locale code to the code used in URLs (`localesMapping`): `{"en-GB": "en"}` serves the locale `en-GB`
    /// under `/en`. An entry whose key is not a supported locale but whose value is one is a negotiation alias: the
    /// `Accept-Language` value `en-GB` then selects the locale `uk`.
    pub locales_mapping: BTreeMap<String, String>,
    /// Paths that are never localized (`urlsIgnored`), matched with `*` wildcards after trimming `/` (the pattern `/`
    /// matches the root only).
    pub urls_ignored: Vec<String>,
    /// Methods that are never localized (`httpMethodsIgnored`).
    pub http_methods_ignored: Vec<String>,
}

impl Config {
    /// The PHP package's defaults for the given locales: `Accept-Language` negotiation on, default locale `en` and
    /// visible, no ignored paths (the PHP file ignores the example path `/skipped`), and `POST`, `PUT`, `PATCH` and
    /// `DELETE` ignored.
    #[must_use]
    pub fn new(locales: Vec<Locale>) -> Self {
        Self {
            locales,
            default_locale: "en".to_owned(),
            use_accept_language_header: true,
            hide_default_locale_in_url: false,
            locales_order: Vec::new(),
            locales_mapping: BTreeMap::new(),
            urls_ignored: Vec::new(),
            http_methods_ignored: ["POST", "PUT", "PATCH", "DELETE"].map(str::to_owned).to_vec(),
        }
    }

    /// Sets the default locale.
    #[must_use]
    pub fn default_locale(mut self, locale: impl Into<String>) -> Self {
        self.default_locale = locale.into();
        self
    }

    /// Sets `useAcceptLanguageHeader`.
    #[must_use]
    pub const fn use_accept_language_header(mut self, on: bool) -> Self {
        self.use_accept_language_header = on;
        self
    }

    /// Sets `hideDefaultLocaleInURL`.
    #[must_use]
    pub const fn hide_default_locale_in_url(mut self, on: bool) -> Self {
        self.hide_default_locale_in_url = on;
        self
    }

    /// Sets `localesOrder`.
    #[must_use]
    pub fn locales_order<S: Into<String>>(mut self, order: impl IntoIterator<Item = S>) -> Self {
        self.locales_order = order.into_iter().map(Into::into).collect();
        self
    }

    /// Adds one `localesMapping` entry: the locale (or negotiation alias) `code` is `url_code` in URLs.
    #[must_use]
    pub fn map_locale(mut self, code: impl Into<String>, url_code: impl Into<String>) -> Self {
        self.locales_mapping.insert(code.into(), url_code.into());
        self
    }

    /// Sets `urlsIgnored`.
    #[must_use]
    pub fn urls_ignored<S: Into<String>>(mut self, patterns: impl IntoIterator<Item = S>) -> Self {
        self.urls_ignored = patterns.into_iter().map(Into::into).collect();
        self
    }

    /// Sets `httpMethodsIgnored`.
    #[must_use]
    pub fn http_methods_ignored<S: Into<String>>(mut self, methods: impl IntoIterator<Item = S>) -> Self {
        self.http_methods_ignored = methods.into_iter().map(Into::into).collect();
        self
    }

    pub(crate) fn validate(&self) -> Result<()> {
        if self.locales.is_empty() {
            return Err(Error::NoSupportedLocales);
        }

        let invalid = |message: String| Err(Error::InvalidConfig(message));
        let url_unsafe = |text: &str| text.contains(['/', ' ', '?', '#']);
        let mut seen = BTreeSet::new();

        for locale in &self.locales {
            if locale.code.trim().is_empty() {
                return invalid("a locale has no code".to_owned());
            }

            if url_unsafe(&locale.code) {
                return invalid(format!(
                    "locale code {:?} contains a character that cannot be in a URL segment",
                    locale.code
                ));
            }

            if !seen.insert(locale.code.as_str()) {
                return invalid(format!("locale {:?} is listed twice", locale.code));
            }
        }

        if !seen.contains(self.default_locale.as_str()) {
            return Err(Error::UnsupportedLocale(self.default_locale.clone()));
        }

        for code in &self.locales_order {
            if !seen.contains(code.as_str()) {
                return invalid(format!("order names {code:?}, which is not a supported locale"));
            }
        }

        for (code, url) in &self.locales_mapping {
            if url.is_empty() || url_unsafe(url) {
                return invalid(format!("mapping of {code:?} is {url:?}, which cannot be a URL segment"));
            }

            if !seen.contains(code.as_str()) {
                // An alias of a header value, such as {"en-GB": "uk"} when only "uk" is supported: it only takes
                // part in negotiation.
                if !seen.contains(url.as_str()) {
                    return invalid(format!(
                        "mapping names {code:?}, which is not a supported locale, and {url:?} is not one either"
                    ));
                }

                continue;
            }

            if seen.contains(url.as_str()) && url != code {
                return invalid(format!("mapping of {code:?} to {url:?} clashes with that locale"));
            }
        }

        let mut urls: BTreeMap<&str, &str> = BTreeMap::new();

        for locale in &self.locales {
            let url = self.locales_mapping.get(&locale.code).unwrap_or(&locale.code);

            if let Some(previous) = urls.insert(url, &locale.code) {
                return invalid(format!(
                    "locales {previous:?} and {:?} share the URL code {url:?}",
                    locale.code
                ));
            }
        }

        Ok(())
    }
}
