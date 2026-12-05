use crate::attributes::{Attribute, Attributes, remove_optional_segments};
use crate::error::{Error, Result};
use crate::localization::Localization;
use crate::text::{escape_segment, split, unescape, with_tail};

/// What the URL builders need to know about the current request. The default value works: relative URLs are then
/// built without a host.
///
/// ```
/// use laravel_localized_routes::Context;
///
/// let context = Context::new()
///     .locale("en")
///     .root("https://example.com")
///     .url("https://example.com/en/about?page=2")
///     .route_key("routes.about");
/// assert_eq!(context.locale, "en");
/// ```
#[derive(Debug, Clone, Default)]
pub struct Context {
    /// The current locale code, as set by the locale middleware. Empty means "not detected yet": see
    /// [`Localization::current`].
    pub locale: String,
    /// The scheme and host of generated absolute URLs, such as `https://example.com`, without a trailing slash. Empty
    /// builds paths.
    pub root: String,
    /// The path the application is mounted under, such as `/app`.
    pub base_path: String,
    /// The full URL of the current request, with its query. It is used when a method is given no URL.
    pub url: String,
    /// The translation key (`routes.about`) of the route that matched the current request, or empty.
    pub route_key: String,
    /// The route parameters of the current request.
    pub attributes: Attributes,
    /// URI patterns of the application's routes (`/{locale}/post/{id}`), only used to recover route attributes from
    /// a URL that is not the current one. Patterns registered with [`Localization::register_pattern`] are used too.
    pub patterns: Vec<String>,
    /// The `Accept-Language` header, for [`Localization::current`].
    pub accept_language: String,
    /// The `REMOTE_HOST` of the request, for [`Localization::current`].
    pub remote_host: String,
}

impl Context {
    /// An empty context.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the current locale.
    #[must_use]
    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        self.locale = locale.into();
        self
    }

    /// Sets the root (scheme and host).
    #[must_use]
    pub fn root(mut self, root: impl Into<String>) -> Self {
        self.root = root.into();
        self
    }

    /// Sets the base path the application is mounted under.
    #[must_use]
    pub fn base_path(mut self, base_path: impl Into<String>) -> Self {
        self.base_path = base_path.into();
        self
    }

    /// Sets the full URL of the current request.
    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = url.into();
        self
    }

    /// Sets the translation key of the current route.
    #[must_use]
    pub fn route_key(mut self, key: impl Into<String>) -> Self {
        self.route_key = key.into();
        self
    }

    /// Adds one route parameter of the current request.
    #[must_use]
    pub fn attribute(mut self, name: impl Into<String>, value: impl Into<Attribute>) -> Self {
        self.attributes.insert(name.into(), value.into());
        self
    }

    /// Sets the route patterns.
    #[must_use]
    pub fn patterns<S: Into<String>>(mut self, patterns: impl IntoIterator<Item = S>) -> Self {
        self.patterns = patterns.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the `Accept-Language` header.
    #[must_use]
    pub fn accept_language(mut self, header: impl Into<String>) -> Self {
        self.accept_language = header.into();
        self
    }

    /// Sets the `REMOTE_HOST`.
    #[must_use]
    pub fn remote_host(mut self, host: impl Into<String>) -> Self {
        self.remote_host = host.into();
        self
    }
}

/// Options of [`Localization::localized_url_with`].
#[derive(Debug, Clone, Default)]
pub struct UrlOptions {
    /// The route attributes to substitute into translated routes. Without them they are taken from the URL, or the
    /// [`Context`].
    pub attributes: Option<Attributes>,
    /// Keeps the locale prefix even when it is the hidden default locale (`forceDefaultLocation`).
    pub force_default_location: bool,
}

impl UrlOptions {
    /// Default options.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Gives the route attributes to substitute into translated routes.
    #[must_use]
    pub fn attributes(mut self, attributes: Attributes) -> Self {
        self.attributes = Some(attributes);
        self
    }

    /// Keeps the locale prefix even when it is the hidden default locale.
    #[must_use]
    pub const fn force_default_location(mut self, force: bool) -> Self {
        self.force_default_location = force;
        self
    }
}

impl Localization {
    /// The current locale of `context`: its locale when set; else, when `Accept-Language` is used, the negotiated
    /// locale; else the default locale.
    #[must_use]
    pub fn current(&self, context: &Context) -> String {
        if !context.locale.is_empty() {
            return context.locale.clone();
        }

        if self.use_accept_language() && !context.accept_language.is_empty() {
            return self.negotiate(&context.accept_language, &context.remote_host);
        }

        self.default_locale().to_owned()
    }

    /// `url` (the current URL for `None`) in `locale` (`getLocalizedURL`). It replaces or adds the locale prefix,
    /// respects the hidden default locale and the URL aliases, keeps the query string and the fragment, and, when the
    /// path is a translated route, translates its segments.
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedLocale`] for a locale that is not supported.
    pub fn localized_url(&self, context: &Context, locale: &str, url: Option<&str>) -> Result<String> {
        self.localized_url_with(context, locale, url, &UrlOptions::default())
    }

    /// Like [`localized_url`](Self::localized_url) with options.
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedLocale`] for a locale that is not supported.
    pub fn localized_url_with(
        &self,
        context: &Context,
        locale: &str,
        url: Option<&str>,
        options: &UrlOptions,
    ) -> Result<String> {
        if !self.is_supported(locale) {
            return Err(Error::UnsupportedLocale(locale.to_owned()));
        }

        Ok(self.localize(
            context,
            self.from_url_code(locale),
            url.unwrap_or_default(),
            false,
            options,
        ))
    }

    /// `url` (the current URL for `None`) in the current locale of the context: `localizeURL` of the PHP package.
    #[must_use]
    pub fn localize_url(&self, context: &Context, url: Option<&str>) -> String {
        let locale = self.current(context);

        self.localize(context, &locale, url.unwrap_or_default(), false, &UrlOptions::default())
    }

    /// `url` (the current URL for `None`) without a locale prefix (`getNonLocalizedURL`).
    #[must_use]
    pub fn non_localized_url(&self, context: &Context, url: Option<&str>) -> String {
        self.localize(context, "", url.unwrap_or_default(), true, &UrlOptions::default())
    }

    fn localize(&self, context: &Context, locale: &str, url: &str, strip: bool, options: &UrlOptions) -> String {
        let force = options.force_default_location;
        let current = self.current(context);

        let attributes = match &options.attributes {
            Some(attributes) if !attributes.is_empty() => attributes.clone(),
            _ if strip => Attributes::new(),
            _ => self.extract_attributes(context, url, locale),
        };

        let absolute;
        let (query, fragment);

        if url.is_empty() {
            let current_url = if context.url.is_empty() {
                "/"
            } else {
                context.url.as_str()
            };
            absolute = self.absolute(context, current_url);
            let parts = split(&absolute);
            (query, fragment) = (parts.query, parts.fragment);

            if !strip
                && !context.route_key.is_empty()
                && let Some(route) = self.route_url(context, locale, &context.route_key, &attributes, force)
            {
                return with_tail(route, query, fragment);
            }
        } else {
            absolute = self.absolute(context, url);
            let parts = split(&absolute);
            (query, fragment) = (parts.query, parts.fragment);
        }

        let parts = split(&absolute);

        if !strip
            && let Some(key) = self.find_translated_route_by_url(context, &current, parts.path, &attributes)
            && let Some(route) = self.route_url(context, locale, &key, &attributes, force)
        {
            return with_tail(route, query, fragment);
        }

        let had_leading_slash = parts.path.starts_with('/');
        let mut path = format!("/{}", parts.path.trim_start_matches('/'));

        let base = context.base_path.trim_matches('/');
        if !base.is_empty()
            && let Some(rest) = cut_base(&path, &format!("/{base}"))
        {
            path = rest;
        }

        let (rest, url_locale, _) = self.strip_locale(&path);
        let url_locale = if url_locale.is_empty() {
            self.default_locale().to_owned()
        } else {
            url_locale
        };
        let mut rest = rest.trim_start_matches('/').to_owned();

        if !strip {
            if let Some(key) = self.find_translated_route_by_path(&rest, &url_locale)
                && let Some(route) = self.route_url(context, locale, &key, &attributes, force)
            {
                return with_tail(route, query, fragment);
            }

            if force || locale != self.default_locale() || !self.hide_default() {
                rest = format!("{}/{rest}", self.url_code(locale));
            }
        }

        if !base.is_empty() {
            rest = format!("{base}/{rest}");
        }

        let mut rest = rest.trim_end_matches('/').to_owned();

        if had_leading_slash || parts.has_host {
            rest.insert(0, '/');
        }

        if parts.has_host || !parts.scheme.is_empty() {
            if rest.is_empty() {
                rest.push('/');
            }

            return with_tail(format!("{}{rest}", parts.prefix), query, fragment);
        }

        with_tail(rest, query, fragment)
    }

    /// The URL of the translated route `key` in `locale` (`getURLFromRouteNameTranslated`): the locale prefix, then
    /// the translated segment with `attributes` substituted for `{name}` and `{name?}`. It is `None` when there is
    /// nothing to build: the default locale is hidden and the key has no translation. A locale that is not supported
    /// builds the URL with the default locale. `force` keeps the prefix of a hidden default locale.
    #[must_use]
    pub fn route_url(
        &self,
        context: &Context,
        locale: &str,
        key: &str,
        attributes: &Attributes,
        force: bool,
    ) -> Option<String> {
        let locale = if self.is_supported(locale) {
            locale
        } else {
            self.default_locale()
        };
        let locale = self.from_url_code(locale);

        let mut route = String::new();

        if force || !self.is_hidden_default(locale) {
            route = format!("/{}", self.url_code(locale));
        }

        if let Some(segment) = self.segment(key, locale) {
            route.push('/');
            route.push_str(&segment);
            route = self.substitute(attributes, &route, locale);
        }

        if route.is_empty() {
            return None;
        }

        Some(self.absolute(context, &route).trim_end_matches('/').to_owned())
    }

    /// The registered route key whose translated segment, with the attributes substituted, equals the path in the
    /// current locale (`getRouteNameFromAPath`). The path may be a full URL.
    #[must_use]
    pub fn route_key_from_path(&self, context: &Context, url: &str) -> Option<String> {
        let translator = self.inner.translator.as_ref()?;
        let attributes = self.extract_attributes(context, url, "");
        let path = unescape(split(url).path);
        let current = self.current(context);
        let path = path.replacen(&format!("/{}/", self.url_code(&current)), "", 1);
        let path = path.trim_matches('/');

        self.translated_routes().into_iter().find(|key| {
            let segment = self.substitute(&attributes, &translator.get(key, &current), &current);

            segment.trim_matches('/') == path
        })
    }

    fn find_translated_route_by_path(&self, path: &str, locale: &str) -> Option<String> {
        self.inner.translator.as_ref()?;
        let decoded = unescape(path);

        self.translated_routes()
            .into_iter()
            .find(|key| self.segment(key, locale).is_some_and(|segment| segment == decoded))
    }

    fn find_translated_route_by_url(
        &self,
        context: &Context,
        current: &str,
        path: &str,
        attributes: &Attributes,
    ) -> Option<String> {
        self.inner.translator.as_ref()?;

        let target = self.stripped_path(&unescape(path));
        if target.is_empty() {
            return None;
        }

        self.translated_routes().into_iter().find(|key| {
            self.route_url(context, current, key, attributes, false)
                .is_some_and(|route| self.stripped_path(&unescape(split(&route).path)) == target)
        })
    }

    /// Removes the locale prefix of a decoded path and the slashes around it.
    fn stripped_path(&self, path: &str) -> String {
        let (rest, _, _) = self.strip_locale(&format!("/{}", path.trim_start_matches('/')));

        rest.trim_matches('/').to_owned()
    }

    /// Removes a leading `/<locale>` segment of a path. It returns the rest, which starts with `/` unless the path
    /// was just the locale, the locale it found (not its URL code, empty when none) and whether there was one.
    pub(crate) fn strip_locale(&self, path: &str) -> (String, String, bool) {
        let trimmed = path.trim_start_matches('/');
        let (segment, tail) = trimmed
            .split_once('/')
            .map_or((trimmed, None), |(segment, tail)| (segment, Some(tail)));

        match self.inner.from_url.get(segment) {
            Some(locale) => (
                tail.map_or_else(String::new, |tail| format!("/{tail}")),
                locale.clone(),
                true,
            ),
            None => (path.to_owned(), String::new(), false),
        }
    }

    /// `uri` made absolute with the context's root and base path.
    pub(crate) fn absolute(&self, context: &Context, uri: &str) -> String {
        let parts = split(uri);
        if !parts.scheme.is_empty() && parts.has_host {
            return uri.to_owned();
        }

        let uri = if uri.starts_with('/') {
            uri.to_owned()
        } else {
            format!("/{uri}")
        };
        let mut root = context.root.trim_end_matches('/').to_owned();
        let base = context.base_path.trim_matches('/');
        let trimmed = uri.trim_start_matches('/');

        if !root.is_empty() && !base.is_empty() && !trimmed.starts_with(&format!("{base}/")) && trimmed != base {
            root.push('/');
            root.push_str(base);
        }

        root + &uri
    }

    fn substitute(&self, attributes: &Attributes, route: &str, locale: &str) -> String {
        let mut route = route.to_owned();

        for (key, value) in attributes {
            let text = value.text(locale);

            if text.is_empty() {
                route = route.replace(&format!("/{{{key}?}}"), "");
            }

            let escaped = escape_segment(&text);
            route = route.replace(&format!("{{{key}}}"), &escaped);
            route = route.replace(&format!("{{{key}?}}"), &escaped);
        }

        remove_optional_segments(&route)
    }
}

/// `path` without the leading `base` segment, when it starts with it.
pub(crate) fn cut_base(path: &str, base: &str) -> Option<String> {
    if path == base {
        return Some("/".to_owned());
    }

    path.strip_prefix(base)
        .filter(|rest| rest.starts_with('/'))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Attribute, Config, LocalizedRoutable, MapTranslator, pick};

    const ROOT: &str = "http://localhost";

    fn translator() -> MapTranslator {
        MapTranslator::new()
            .with("en", "routes.about", "about")
            .with("en", "routes.view", "view/{id}")
            .with("en", "routes.view_project", "view/{id}/project/{project_id?}")
            .with("en", "routes.manage", "manage/{file_id?}")
            .with("es", "routes.about", "acerca")
            .with("es", "routes.view", "ver/{id}")
            .with("es", "routes.view_project", "ver/{id}/proyecto/{project_id?}")
            .with("es", "routes.manage", "administrar/{file_id?}")
    }

    const PATTERNS: [&str; 6] = [
        "/",
        "test",
        "about",
        "view/{id}",
        "view/{id}/project/{project_id?}",
        "manage/{file_id?}",
    ];

    fn localization(hide: bool, mutate: impl FnOnce(Config) -> Config) -> Localization {
        let (locales, missing) = pick(&["en", "es"]);
        assert!(missing.is_empty());

        let config = mutate(Config::new(locales).hide_default_locale_in_url(hide));
        let localization = Localization::builder(config).translator(translator()).build().unwrap();

        for key in ["routes.about", "routes.view", "routes.view_project", "routes.manage"] {
            let _ = localization.trans(key, "en");
        }

        localization
    }

    fn context() -> Context {
        Context::new().locale("en").root(ROOT).patterns(PATTERNS)
    }

    /// The vectors of the PHP package's `getLocalizedURL` data provider (hide default x force).
    #[test]
    fn localized_url_matches_the_php_data_provider() {
        let es_paths = [
            ("", "es"),
            ("es", "es"),
            ("en/about", "es/acerca"),
            ("ver/1", "es/ver/1"),
            ("view/1/project", "es/ver/1/proyecto"),
            ("view/1/project/1", "es/ver/1/proyecto/1"),
            ("en/view/1/project/1", "es/ver/1/proyecto/1"),
            ("manage/1", "es/administrar/1"),
            ("manage", "es/administrar"),
            ("manage/", "es/administrar"),
            ("manage/0", "es/administrar/0"),
            ("manage/0?ex=2&ex2=a", "es/administrar/0?ex=2&ex2=a"),
        ];
        let en_shown = [
            ("en", "en"),
            ("about", "en/about"),
            ("ver/1", "en/ver/1"),
            ("view/1/project", "en/view/1/project"),
            ("view/1/project/1", "en/view/1/project/1"),
            ("en/view/1/project/1", "en/view/1/project/1"),
            ("manage/1", "en/manage/1"),
            ("manage", "en/manage"),
            ("manage/", "en/manage"),
            ("manage/0", "en/manage/0"),
            ("manage/0?ex=2&ex2=a", "en/manage/0?ex=2&ex2=a"),
        ];
        let en_hidden = [
            ("en", ""),
            ("about", "about"),
            ("ver/1", "ver/1"),
            ("view/1/project", "view/1/project"),
            ("view/1/project/1", "view/1/project/1"),
            ("en/view/1/project/1", "view/1/project/1"),
            ("manage/1", "manage/1"),
            ("manage", "manage"),
            ("manage/", "manage"),
            ("manage/0", "manage/0"),
            ("manage/0?ex=2&ex2=a", "manage/0?ex=2&ex2=a"),
        ];

        for hide in [false, true] {
            for force in [false, true] {
                let localization = localization(hide, |config| config);
                let options = UrlOptions::new().force_default_location(force);

                let check = |locale: &str, rows: &[(&str, &str)]| {
                    for (input, expected) in rows {
                        let url = format!("{ROOT}/{input}");
                        let got = localization
                            .localized_url_with(&context(), locale, Some(&url), &options)
                            .unwrap();

                        assert_eq!(
                            got,
                            format!("{ROOT}/{expected}"),
                            "hide={hide} force={force} {locale} {input:?}"
                        );
                    }
                };

                check("es", &es_paths);
                check("en", if hide && !force { &en_hidden } else { &en_shown });
            }
        }
    }

    #[test]
    fn the_current_page_is_localized_with_its_query() {
        let shown = localization(false, |config| config);
        let mut current = Context::new()
            .locale("en")
            .root(ROOT)
            .url("http://localhost/en/about?q=2");

        assert_eq!(
            shown.localized_url(&current, "en", None).unwrap(),
            "http://localhost/en/about?q=2"
        );

        current = current.route_key("routes.about");
        assert_eq!(
            shown.localized_url(&current, "es", None).unwrap(),
            "http://localhost/es/acerca?q=2"
        );

        let root = Context::new().root(ROOT).url("http://localhost/");
        assert_eq!(shown.localized_url(&root, "es", None).unwrap(), "http://localhost/es");

        let hidden = localization(true, |config| config);
        let current = Context::new()
            .locale("en")
            .root(ROOT)
            .url("http://localhost/en/about?q=2");
        assert_eq!(
            hidden.localized_url(&current, "en", None).unwrap(),
            "http://localhost/about?q=2"
        );

        let fragment = shown.localized_url(&Context::new().root(ROOT), "es", Some("http://localhost/x?a=1#top"));
        assert_eq!(fragment.unwrap(), "http://localhost/es/x?a=1#top");
    }

    #[test]
    fn relative_urls_and_base_paths() {
        let localization = localization(false, |config| config);

        assert_eq!(
            localization
                .localized_url(&Context::new(), "es", Some("/page"))
                .unwrap(),
            "/es/page"
        );
        assert_eq!(
            localization.localized_url(&Context::new(), "es", Some("page")).unwrap(),
            "/es/page"
        );

        let mounted = Context::new().root(ROOT).base_path("/app");
        assert_eq!(
            localization.localized_url(&mounted, "es", Some("/page")).unwrap(),
            "http://localhost/app/es/page"
        );
        assert_eq!(
            localization
                .localized_url(&mounted, "es", Some("http://localhost/app/en/page"))
                .unwrap(),
            "http://localhost/app/es/page"
        );
        assert_eq!(
            localization.non_localized_url(&mounted, Some("http://localhost/app/es/page")),
            "http://localhost/app/page"
        );
    }

    #[test]
    fn an_unsupported_locale_is_an_error() {
        let localization = localization(false, |config| config);

        assert_eq!(
            localization.localized_url(&context(), "de", Some("/x")),
            Err(Error::UnsupportedLocale("de".to_owned()))
        );
        assert!(localization.localized_url(&context(), "", Some("/x")).is_err());
    }

    #[test]
    fn non_localized_url_removes_the_prefix() {
        let localization = localization(false, |config| config);

        for (input, expected) in [
            ("http://localhost/en", "http://localhost/"),
            ("http://localhost/es", "http://localhost/"),
            ("http://localhost/en/view/1", "http://localhost/view/1"),
            ("http://localhost/es/ver/1", "http://localhost/ver/1"),
            ("http://localhost/about?a=1", "http://localhost/about?a=1"),
            ("http://localhost/english", "http://localhost/english"),
        ] {
            assert_eq!(
                localization.non_localized_url(&context(), Some(input)),
                expected,
                "{input}"
            );
        }
    }

    #[test]
    fn localize_url_uses_the_current_locale() {
        let localization = localization(false, |config| config);
        let spanish = Context::new().locale("es").root(ROOT);

        assert_eq!(
            localization.localize_url(&spanish, Some("/page")),
            "http://localhost/es/page"
        );
    }

    #[test]
    fn route_url_substitutes_parameters() {
        let localization = localization(false, |config| config);
        let none = Attributes::new();
        let one = |name: &str, value: Attribute| Attributes::from([(name.to_owned(), value)]);

        let cases: Vec<(&str, &str, Attributes, &str)> = vec![
            ("es", "routes.about", none.clone(), "http://localhost/es/acerca"),
            ("en", "routes.about", none.clone(), "http://localhost/en/about"),
            ("en", "routes.view", one("id", 1.into()), "http://localhost/en/view/1"),
            ("es", "routes.view", one("id", 1.into()), "http://localhost/es/ver/1"),
            (
                "es",
                "routes.view_project",
                one("id", 1.into()),
                "http://localhost/es/ver/1/proyecto",
            ),
            (
                "es",
                "routes.view_project",
                Attributes::from([("id".to_owned(), "a b".into()), ("project_id".to_owned(), 2.into())]),
                "http://localhost/es/ver/a%20b/proyecto/2",
            ),
            (
                "es",
                "routes.manage",
                one("file_id", Attribute::Null),
                "http://localhost/es/administrar",
            ),
        ];

        for (locale, key, attributes, expected) in cases {
            assert_eq!(
                localization
                    .route_url(&context(), locale, key, &attributes, false)
                    .as_deref(),
                Some(expected),
                "{locale} {key}"
            );
        }
    }

    #[test]
    fn route_url_for_a_hidden_default_and_unknown_keys() {
        let hidden = localization(true, |config| config);
        let id = Attributes::from([("id".to_owned(), Attribute::from(1))]);

        assert_eq!(
            hidden.route_url(&context(), "en", "routes.view", &id, false).as_deref(),
            Some("http://localhost/view/1")
        );
        assert_eq!(
            hidden.route_url(&context(), "en", "routes.view", &id, true).as_deref(),
            Some("http://localhost/en/view/1")
        );
        assert_eq!(
            hidden.route_url(&context(), "en", "routes.unknown", &Attributes::new(), false),
            None
        );

        let shown = localization(false, |config| config);
        assert_eq!(
            shown
                .route_url(&context(), "es", "routes.unknown", &Attributes::new(), false)
                .as_deref(),
            Some("http://localhost/es")
        );
    }

    struct Model;

    impl LocalizedRoutable for Model {
        fn localized_route_key(&self, locale: &str) -> String {
            match locale {
                "es" => "empresa".to_owned(),
                _ => "company".to_owned(),
            }
        }
    }

    #[test]
    fn localized_routable_attributes_have_a_key_per_locale() {
        let localization = localization(false, |config| config);
        let id = Attributes::from([("id".to_owned(), Attribute::localized(Model))]);

        assert_eq!(
            localization
                .route_url(&context(), "en", "routes.view", &id, false)
                .as_deref(),
            Some("http://localhost/en/view/company")
        );
        assert_eq!(
            localization
                .route_url(&context(), "es", "routes.view", &id, false)
                .as_deref(),
            Some("http://localhost/es/ver/empresa")
        );

        let current = Context::new()
            .locale("en")
            .root(ROOT)
            .url("http://localhost/en/view/company")
            .route_key("routes.view")
            .attribute("id", Attribute::localized(Model));
        assert_eq!(
            localization.localized_url(&current, "es", None).unwrap(),
            "http://localhost/es/ver/empresa"
        );
    }

    #[test]
    fn the_attribute_hook_translates_parameters() {
        let (locales, _) = pick(&["en", "es"]);
        let localization = Localization::builder(Config::new(locales))
            .translator(translator())
            .attribute_hook(|locale, attributes| {
                if locale == "es" && attributes.get("id") == Some(&Attribute::from("company")) {
                    return Attributes::from([("id".to_owned(), Attribute::from("empresa"))]);
                }

                Attributes::new()
            })
            .build()
            .unwrap();
        let _ = localization.trans("routes.view", "en");

        let current = Context::new()
            .locale("en")
            .root(ROOT)
            .url("http://localhost/en/view/company")
            .route_key("routes.view")
            .attribute("id", "company");

        assert_eq!(
            localization.localized_url(&current, "es", None).unwrap(),
            "http://localhost/es/ver/empresa"
        );
        assert_eq!(
            localization.localized_url(&current, "en", None).unwrap(),
            "http://localhost/en/view/company"
        );
    }

    #[test]
    fn route_key_from_path_finds_the_translated_route() {
        let localization = localization(false, |config| config);

        for (input, expected) in [
            ("http://localhost/", None),
            ("http://localhost/es", None),
            ("http://localhost/en/about", Some("routes.about")),
            ("http://localhost/ver/1", None),
            ("http://localhost/view/1", Some("routes.view")),
            ("http://localhost/view/1/project", Some("routes.view_project")),
            ("http://localhost/view/1/project/1", Some("routes.view_project")),
            ("http://localhost/en/view/1/project/1", Some("routes.view_project")),
            ("http://localhost/manage/1", Some("routes.manage")),
            ("http://localhost/manage", Some("routes.manage")),
            ("http://localhost/manage/", Some("routes.manage")),
            ("http://localhost/manage/0", Some("routes.manage")),
            ("http://localhost/manage/0?ex=2&ex2=a", Some("routes.manage")),
        ] {
            assert_eq!(
                localization.route_key_from_path(&context(), input).as_deref(),
                expected,
                "{input}"
            );
        }
    }

    #[test]
    fn attributes_are_recovered_from_the_route_patterns() {
        let localization = localization(false, |config| config);

        let text = |value: &str| Attribute::from(value);
        let cases: Vec<(&str, Vec<(&str, Attribute)>)> = vec![
            ("http://localhost/view/1", vec![("id", text("1"))]),
            (
                "http://localhost/en/view/1/project",
                vec![("id", text("1")), ("project_id", Attribute::Null)],
            ),
            (
                "http://localhost/view/a%20b/project/3",
                vec![("id", text("a b")), ("project_id", text("3"))],
            ),
            ("http://localhost/manage", vec![("file_id", Attribute::Null)]),
            ("http://localhost/manage/0", vec![("file_id", text("0"))]),
            ("http://localhost/nothing/here", vec![]),
            ("http://localhost/view/1/extra/x/y", vec![]),
        ];

        for (input, expected) in cases {
            let expected: Attributes = expected
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect();

            assert_eq!(localization.attributes(&context(), input), expected, "{input}");
        }
    }

    #[test]
    fn registered_patterns_work_like_context_patterns() {
        let localization = localization(false, |config| config);
        localization.register_pattern("/post/{slug}");
        localization.register_pattern("/post/{slug}");

        let found = localization.attributes(&Context::new(), "http://localhost/es/post/hello");

        assert_eq!(found["slug"], Attribute::from("hello"));
    }

    #[test]
    fn a_current_locale_comes_from_the_context_the_header_or_the_default() {
        let localization = localization(false, |config| config);

        assert_eq!(localization.current(&Context::new().locale("es")), "es");
        assert_eq!(
            localization.current(&Context::new().accept_language("es-ES,es;q=0.9")),
            "es"
        );
        assert_eq!(localization.current(&Context::new()), "en");

        let off = self::localization(false, |config| config.use_accept_language_header(false));
        assert_eq!(off.current(&Context::new().accept_language("es")), "en");
    }

    #[test]
    fn an_alias_locale_is_used_in_urls() {
        let aliased = localization(false, |config| config.map_locale("en", "custom"));
        let context = Context::new().locale("en").root(ROOT);

        for locale in ["en", "custom"] {
            assert_eq!(
                aliased.localized_url(&context, locale, Some("some-route")).unwrap(),
                "http://localhost/custom/some-route"
            );
        }

        assert_eq!(
            aliased
                .localized_url(&context, "en", Some("http://localhost/custom"))
                .unwrap(),
            "http://localhost/custom"
        );
    }
}
