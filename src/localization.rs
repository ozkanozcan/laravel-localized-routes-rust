use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock};

use crate::attributes::{AttributeHook, Attributes};
use crate::config::Config;
use crate::error::Result;
use crate::locale::Locale;
use crate::text::wildcard;
use crate::translator::Translator;

pub(crate) struct Inner {
    pub(crate) config: Config,
    pub(crate) by_code: HashMap<String, usize>,
    pub(crate) to_url: HashMap<String, String>,
    pub(crate) from_url: HashMap<String, String>,
    pub(crate) translator: Option<Arc<dyn Translator>>,
    pub(crate) hook: Option<AttributeHook>,
    /// Translated route keys, in registration order.
    pub(crate) routes: RwLock<Vec<String>>,
    /// Route URIs registered through the route group helper, used to recover attributes of other URLs.
    pub(crate) patterns: RwLock<Vec<String>>,
}

/// The supported locales and the URL rules: the port of the `LaravelLocalization` class.
///
/// It is cheap to clone (a shared handle), immutable apart from the registry of translated route keys, and safe to
/// share between threads. Everything that depends on the current request goes into a [`Context`](crate::Context).
///
/// ```
/// use laravel_localized_routes::{Config, Context, Localization, MapTranslator, pick};
///
/// let (locales, _) = pick(&["en", "es"]);
/// let localization = Localization::builder(Config::new(locales).hide_default_locale_in_url(true))
///     .translator(MapTranslator::new().with("en", "routes.about", "about").with("es", "routes.about", "acerca"))
///     .build()
///     .unwrap();
/// localization.trans("routes.about", "en");
///
/// let context = Context::new().locale("en").root("https://example.com");
/// let url = localization.localized_url(&context, "es", Some("https://example.com/about")).unwrap();
/// assert_eq!(url, "https://example.com/es/acerca");
/// ```
#[derive(Clone)]
pub struct Localization {
    pub(crate) inner: Arc<Inner>,
}

impl fmt::Debug for Localization {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Localization")
            .field("locales", &self.codes())
            .field("default", &self.default_locale())
            .finish_non_exhaustive()
    }
}

/// Builds a [`Localization`]: see [`Localization::builder`].
#[must_use]
pub struct LocalizationBuilder {
    config: Config,
    translator: Option<Arc<dyn Translator>>,
    hook: Option<AttributeHook>,
}

impl LocalizationBuilder {
    /// Sets the source of the translated route segments.
    pub fn translator(mut self, translator: impl Translator) -> Self {
        self.translator = Some(Arc::new(translator));
        self
    }

    /// Sets the hook that translates route attributes (the `routes.translation` event of the PHP package).
    pub fn attribute_hook(mut self, hook: impl Fn(&str, &Attributes) -> Attributes + Send + Sync + 'static) -> Self {
        self.hook = Some(Arc::new(hook));
        self
    }

    /// Validates the configuration and builds the service.
    ///
    /// # Errors
    ///
    /// [`Error::NoSupportedLocales`](crate::Error::NoSupportedLocales) for an empty list,
    /// [`Error::UnsupportedLocale`](crate::Error::UnsupportedLocale) when the default locale is not in the list and
    /// [`Error::InvalidConfig`](crate::Error::InvalidConfig) for other mistakes.
    pub fn build(self) -> Result<Localization> {
        self.config.validate()?;

        let mut by_code = HashMap::new();
        let mut to_url = HashMap::new();
        let mut from_url = HashMap::new();

        for (index, locale) in self.config.locales.iter().enumerate() {
            by_code.insert(locale.code.clone(), index);

            let url = self
                .config
                .locales_mapping
                .get(&locale.code)
                .unwrap_or(&locale.code)
                .clone();

            to_url.insert(locale.code.clone(), url.clone());
            from_url.insert(url, locale.code.clone());
        }

        Ok(Localization {
            inner: Arc::new(Inner {
                config: self.config,
                by_code,
                to_url,
                from_url,
                translator: self.translator,
                hook: self.hook,
                routes: RwLock::default(),
                patterns: RwLock::default(),
            }),
        })
    }
}

impl Localization {
    /// Starts building a service from the configuration.
    pub fn builder(config: Config) -> LocalizationBuilder {
        LocalizationBuilder {
            config,
            translator: None,
            hook: None,
        }
    }

    /// Validates the configuration and builds a service without translated routes.
    ///
    /// # Errors
    ///
    /// See [`LocalizationBuilder::build`].
    pub fn new(config: Config) -> Result<Self> {
        Self::builder(config).build()
    }

    /// The settings that the builder validated.
    #[must_use]
    pub fn config(&self) -> &Config {
        &self.inner.config
    }

    /// The default locale code.
    #[must_use]
    pub fn default_locale(&self) -> &str {
        &self.inner.config.default_locale
    }

    /// The supported locales in configuration order (`getSupportedLocales`).
    #[must_use]
    pub fn locales(&self) -> &[Locale] {
        &self.inner.config.locales
    }

    /// The supported locale codes in configuration order (`getSupportedLanguagesKeys`).
    #[must_use]
    pub fn codes(&self) -> Vec<&str> {
        self.locales().iter().map(|locale| locale.code.as_str()).collect()
    }

    /// The supported locales in the order of [`Config::locales_order`], the listed ones first and the rest in
    /// configuration order (`getLocalesOrder`).
    #[must_use]
    pub fn ordered(&self) -> Vec<&Locale> {
        let order = &self.inner.config.locales_order;
        let rank = |code: &str| order.iter().position(|listed| listed == code).unwrap_or(order.len());

        let mut locales: Vec<&Locale> = self.locales().iter().collect();
        locales.sort_by_key(|locale| rank(&locale.code));

        locales
    }

    /// The supported locale with the code.
    #[must_use]
    pub fn locale(&self, code: &str) -> Option<&Locale> {
        self.inner
            .by_code
            .get(code)
            .map(|&index| &self.inner.config.locales[index])
    }

    /// Whether the default locale has no URL prefix (`hideDefaultLocaleInURL`).
    #[must_use]
    pub fn hide_default(&self) -> bool {
        self.inner.config.hide_default_locale_in_url
    }

    /// Whether the `Accept-Language` header is negotiated (`useAcceptLanguageHeader`).
    #[must_use]
    pub fn use_accept_language(&self) -> bool {
        self.inner.config.use_accept_language_header
    }

    /// Whether the default locale is hidden and the header is negotiated (`hideUrlAndAcceptHeader`).
    #[must_use]
    pub fn hide_url_and_accept_header(&self) -> bool {
        self.hide_default() && self.use_accept_language()
    }

    /// Whether `locale` is the default locale and the default locale is hidden from URLs.
    #[must_use]
    pub fn is_hidden_default(&self, locale: &str) -> bool {
        locale == self.default_locale() && self.hide_default()
    }

    /// Whether `code` names a supported locale, either by its locale code or by its URL alias
    /// (`checkLocaleInSupportedLocales`).
    #[must_use]
    pub fn is_supported(&self, code: &str) -> bool {
        !code.is_empty() && (self.inner.by_code.contains_key(code) || self.inner.from_url.contains_key(code))
    }

    /// The code that `locale` has in URLs: its [`Config::locales_mapping`] alias, or the locale itself
    /// (`getLocaleFromMapping`).
    #[must_use]
    pub fn url_code<'a>(&'a self, locale: &'a str) -> &'a str {
        self.inner.to_url.get(locale).map_or(locale, String::as_str)
    }

    /// The locale that a URL segment stands for, the inverse of [`url_code`](Self::url_code)
    /// (`getInversedLocaleFromMapping`). An unknown segment is returned unchanged.
    #[must_use]
    pub fn from_url_code<'a>(&'a self, segment: &'a str) -> &'a str {
        self.inner.from_url.get(segment).map_or(segment, String::as_str)
    }

    /// The supported locale that the URL segment names, if any. This is what `setLocale` does with the first URL
    /// segment.
    #[must_use]
    pub fn resolve(&self, segment: &str) -> Option<&str> {
        self.inner.from_url.get(segment).map(String::as_str)
    }

    /// The URL prefix, without slashes, under which routes of `locale` are registered: empty for a hidden default
    /// locale, the URL code otherwise.
    #[must_use]
    pub fn prefix<'a>(&'a self, locale: &'a str) -> &'a str {
        if self.is_hidden_default(locale) {
            ""
        } else {
            self.url_code(locale)
        }
    }

    /// Whether a request is excluded from localization: its method is in [`Config::http_methods_ignored`] or its
    /// path matches [`Config::urls_ignored`].
    #[must_use]
    pub fn ignored(&self, method: &str, path: &str) -> bool {
        let config = &self.inner.config;

        if config
            .http_methods_ignored
            .iter()
            .any(|ignored| ignored.eq_ignore_ascii_case(method))
        {
            return true;
        }

        let trimmed = path.trim_matches('/');
        let path = if trimmed.is_empty() { "/" } else { trimmed };

        config.urls_ignored.iter().any(|pattern| {
            let pattern = if pattern == "/" {
                pattern.as_str()
            } else {
                pattern.trim_matches('/')
            };

            wildcard(pattern, path)
        })
    }

    /// Registers a route URI (`/post/{id}`) so attributes of URLs that are not the current one can be recovered
    /// from it. The route group helper does this for every route it registers.
    pub fn register_pattern(&self, pattern: &str) {
        let mut patterns = self.inner.patterns.write().unwrap_or_else(PoisonError::into_inner);

        if !patterns.iter().any(|known| known == pattern) {
            patterns.push(pattern.to_owned());
        }
    }

    /// Registers `key` as a translated route and returns its segment in `locale` (`transRoute`). Registered keys are
    /// found again when a URL of such a route is localized. An untranslated key returns the key.
    #[must_use]
    pub fn trans(&self, key: &str, locale: &str) -> String {
        {
            let mut routes = self.inner.routes.write().unwrap_or_else(PoisonError::into_inner);

            if !routes.iter().any(|known| known == key) {
                routes.push(key.to_owned());
            }
        }

        self.inner
            .translator
            .as_ref()
            .map_or_else(|| key.to_owned(), |translator| translator.get(key, locale))
    }

    /// The registered route keys in registration order.
    #[must_use]
    pub fn translated_routes(&self) -> Vec<String> {
        self.inner.routes.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The translated segment of `key` in `locale`, or `None` without a translator or translation.
    #[must_use]
    pub fn segment(&self, key: &str, locale: &str) -> Option<String> {
        let translator = self.inner.translator.as_ref()?;

        translator.has(key, locale).then(|| translator.get(key, locale))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Config, Error, Locale, Localization, MapTranslator, known, pick};

    type Check = fn(&Error) -> bool;

    fn config(hide: bool) -> Config {
        let (locales, _) = pick(&["en", "es"]);

        Config::new(locales).hide_default_locale_in_url(hide)
    }

    fn localization(hide: bool) -> Localization {
        Localization::new(config(hide)).unwrap()
    }

    #[test]
    fn the_configuration_is_validated() {
        let en = known("en").unwrap();
        let es = known("es").unwrap();
        let both = || vec![en.clone(), es.clone()];

        let cases: [(&str, Config, Check); 8] = [
            ("no locales", Config::new(vec![]), |e| {
                matches!(e, Error::NoSupportedLocales)
            }),
            (
                "default missing",
                Config::new(vec![en.clone()]).default_locale("tr"),
                |e| matches!(e, Error::UnsupportedLocale(_)),
            ),
            ("duplicate", Config::new(vec![en.clone(), en.clone()]), |e| {
                matches!(e, Error::InvalidConfig(_))
            }),
            (
                "bad code",
                Config::new(vec![Locale::new("a/b", "A")]).default_locale("a/b"),
                |e| matches!(e, Error::InvalidConfig(_)),
            ),
            (
                "order unknown",
                Config::new(vec![en.clone()]).locales_order(["xx"]),
                |e| matches!(e, Error::InvalidConfig(_)),
            ),
            ("mapping clash", Config::new(both()).map_locale("en", "es"), |e| {
                matches!(e, Error::InvalidConfig(_))
            }),
            (
                "mapping shared",
                Config::new(both()).map_locale("en", "x").map_locale("es", "x"),
                |e| matches!(e, Error::InvalidConfig(_)),
            ),
            (
                "alias to none",
                Config::new(vec![en.clone()]).map_locale("a", "b"),
                |e| matches!(e, Error::InvalidConfig(_)),
            ),
        ];

        for (name, config, expected) in cases {
            let error = Localization::new(config).unwrap_err();
            assert!(expected(&error), "{name}: {error}");
        }
    }

    #[test]
    fn locales_are_ordered_by_the_configuration() {
        let localization = Localization::new(config(false).locales_order(["es"])).unwrap();

        assert_eq!(localization.default_locale(), "en");
        assert_eq!(localization.codes(), ["en", "es"]);
        assert_eq!(
            localization
                .ordered()
                .iter()
                .map(|l| l.code.as_str())
                .collect::<Vec<_>>(),
            ["es", "en"]
        );
        assert_eq!(localization.locale("es").unwrap().native, "español");
        assert!(localization.locale("de").is_none());
    }

    #[test]
    fn mapping_gives_locales_a_url_alias() {
        let localization = Localization::new(config(false).map_locale("en", "custom")).unwrap();

        assert!(localization.is_supported("en"));
        assert!(localization.is_supported("custom"));
        assert!(!localization.is_supported(""));
        assert!(!localization.is_supported("de"));
        assert_eq!(localization.url_code("en"), "custom");
        assert_eq!(localization.url_code("es"), "es");
        assert_eq!(localization.from_url_code("custom"), "en");
        assert_eq!(localization.from_url_code("zz"), "zz");
        assert_eq!(localization.resolve("custom"), Some("en"));
        assert_eq!(
            localization.resolve("en"),
            None,
            "the plain code of a mapped locale is not a URL segment"
        );
    }

    #[test]
    fn prefix_is_empty_for_a_hidden_default() {
        let hidden = localization(true);
        assert_eq!((hidden.prefix("en"), hidden.prefix("es")), ("", "es"));
        assert!(hidden.is_hidden_default("en") && !hidden.is_hidden_default("es"));

        let shown = localization(false);
        assert_eq!(shown.prefix("en"), "en");
        assert!(!shown.is_hidden_default("en"));

        assert!(hidden.hide_url_and_accept_header());
        assert!(
            !Localization::new(config(true).use_accept_language_header(false))
                .unwrap()
                .hide_url_and_accept_header()
        );
    }

    #[test]
    fn ignored_paths_and_methods() {
        let localization = Localization::new(config(false).urls_ignored(["/skipped", "/api/*", "/"])).unwrap();

        for (method, path, expected) in [
            ("GET", "/skipped", true),
            ("GET", "/skipped/", true),
            ("GET", "/skipped/more", false),
            ("GET", "/api/v1/users", true),
            ("GET", "/", true),
            ("GET", "/about", false),
            ("POST", "/about", true),
            ("delete", "/about", true),
            ("GET", "/apix", false),
        ] {
            assert_eq!(localization.ignored(method, path), expected, "{method} {path}");
        }
    }

    #[test]
    fn trans_registers_a_key_once() {
        let (locales, _) = pick(&["en"]);
        let translator = MapTranslator::new().with("es", "routes.about", "acerca");
        let localization = Localization::builder(Config::new(locales.clone()))
            .translator(translator)
            .build()
            .unwrap();

        assert_eq!(localization.trans("routes.about", "es"), "acerca");
        let _ = localization.trans("routes.about", "en");
        assert_eq!(localization.translated_routes(), ["routes.about"]);
        assert_eq!(localization.segment("routes.about", "es").as_deref(), Some("acerca"));
        assert_eq!(localization.segment("routes.about", "en"), None);

        let bare = Localization::new(Config::new(locales)).unwrap();
        assert_eq!(bare.trans("k", "en"), "k", "without a translator the key comes back");
    }
}
