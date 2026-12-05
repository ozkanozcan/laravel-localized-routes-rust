use crate::locale::Locale;
use crate::localization::Localization;
use crate::url::{Context, UrlOptions};

/// The answer of the redirect rules of the session and cookie middlewares: see [`Localization::remember`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Decision {
    /// The locale the rules settled on (empty when nothing applied).
    pub locale: String,
    /// Whether [`locale`](Self::locale) must be remembered (put in the session or the cookie) even though the
    /// request is not redirected.
    pub store: bool,
    /// The URL to answer with, status 302 and the header `Vary: Accept-Language`. `None` lets the request through.
    pub redirect: Option<String>,
}

/// One entry of a language selector: see [`Localization::alternates`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alternate {
    /// The supported locale.
    pub locale: Locale,
    /// The current page in that locale.
    pub url: String,
    /// Whether this is the current locale.
    pub current: bool,
}

/// The first segment of a request path.
fn first_segment(path: &str) -> &str {
    path.trim_start_matches('/').split('/').next().unwrap_or_default()
}

impl Localization {
    /// The work of the redirect filter middleware (`LaravelLocalizationRedirectFilter`): a URL that starts with the
    /// hidden default locale is redirected to the same URL without it. Ignored requests (see
    /// [`ignored`](Self::ignored)) are not redirected. It returns the target when the request must be redirected
    /// (status 302).
    #[must_use]
    pub fn filter_redirect(&self, context: &Context, method: &str, path: &str) -> Option<String> {
        if self.ignored(method, path) {
            return None;
        }

        let segment = first_segment(path);

        (self.is_supported(segment) && self.is_hidden_default(self.from_url_code(segment)))
            .then(|| self.non_localized_url(context, None))
    }

    /// The work of the session and cookie redirect middlewares (`LocaleSessionRedirect`, `LocaleCookieRedirect`).
    /// `stored` is the locale that the session or the cookie holds. The rules:
    ///
    /// 1. A URL that starts with a supported locale stores that locale (the value is the URL segment, as the PHP
    ///    package stores it) and passes.
    /// 2. Without a stored locale, when the default locale is hidden and `Accept-Language` is used, the negotiated
    ///    locale is stored.
    /// 3. The stored locale, or else the current one, is redirected to its localized URL unless it is the hidden
    ///    default locale.
    ///
    /// Ignored requests pass. The locale is only used when it is supported.
    #[must_use]
    pub fn remember(&self, context: &Context, method: &str, path: &str, stored: Option<&str>) -> Decision {
        if self.ignored(method, path) {
            return Decision::default();
        }

        let segment = first_segment(path);
        if self.is_supported(segment) {
            return Decision {
                locale: segment.to_owned(),
                store: true,
                redirect: None,
            };
        }

        let mut locale = stored.unwrap_or_default().to_owned();
        let mut store = false;

        if locale.is_empty() && self.hide_url_and_accept_header() {
            locale = self.negotiate(&context.accept_language, &context.remote_host);
            store = true;
        }

        if locale.is_empty() {
            locale = self.current(context);
        }

        if !locale.is_empty() && self.is_supported(&locale) && !self.is_hidden_default(self.from_url_code(&locale)) {
            let redirect = self.localized_url(context, &locale, None).ok();

            return Decision {
                locale,
                store,
                redirect,
            };
        }

        Decision {
            locale,
            store,
            redirect: None,
        }
    }

    /// The current page in every supported locale, in the order of [`Config::locales_order`](crate::Config): the
    /// data of a language selector and of `hreflang` links. A locale whose URL cannot be built is left out.
    #[must_use]
    pub fn alternates(&self, context: &Context) -> Vec<Alternate> {
        self.alternates_with(context, &UrlOptions::default())
    }

    /// Like [`alternates`](Self::alternates) with URL options.
    #[must_use]
    pub fn alternates_with(&self, context: &Context, options: &UrlOptions) -> Vec<Alternate> {
        let current = self.current(context);

        self.ordered()
            .into_iter()
            .filter_map(|locale| {
                let url = self.localized_url_with(context, &locale.code, None, options).ok()?;

                Some(Alternate {
                    current: locale.code == current,
                    locale: locale.clone(),
                    url,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Config, Context, Decision, Localization, pick};

    const ROOT: &str = "http://localhost";

    fn localization(hide: bool, mutate: impl FnOnce(Config) -> Config) -> Localization {
        let (locales, _) = pick(&["en", "es"]);

        Localization::new(mutate(Config::new(locales).hide_default_locale_in_url(hide))).unwrap()
    }

    #[test]
    fn filter_redirect_strips_a_hidden_default_prefix() {
        let hidden = localization(true, |config| config.urls_ignored(["/skipped"]));
        let context = Context::new()
            .locale("en")
            .root(ROOT)
            .url("http://localhost/en/test?a=1");

        assert_eq!(
            hidden.filter_redirect(&context, "GET", "/en/test").as_deref(),
            Some("http://localhost/test?a=1")
        );
        assert_eq!(
            hidden.filter_redirect(&context, "GET", "/es/test"),
            None,
            "other locale stays"
        );
        assert_eq!(
            hidden.filter_redirect(&context, "GET", "/test"),
            None,
            "no prefix stays"
        );
        assert_eq!(
            hidden.filter_redirect(&context, "POST", "/en/test"),
            None,
            "ignored method"
        );
        assert_eq!(
            hidden.filter_redirect(&context, "GET", "/skipped"),
            None,
            "ignored path"
        );
        assert_eq!(
            localization(false, |c| c).filter_redirect(&context, "GET", "/en/test"),
            None
        );
    }

    #[test]
    fn remember_follows_the_session_and_cookie_rules() {
        let hidden = localization(true, |config| config);
        let root = Context::new().root(ROOT).url("http://localhost/");

        // A saved locale redirects.
        let decision = hidden.remember(&root, "GET", "/", Some("es"));
        assert_eq!(decision.redirect.as_deref(), Some("http://localhost/es"));
        assert_eq!((decision.locale.as_str(), decision.store), ("es", false));

        // The hidden default stays where it is.
        assert_eq!(hidden.remember(&root, "GET", "/", Some("en")).redirect, None);

        // A locale in the URL is stored and passes.
        let decision = hidden.remember(&root, "GET", "/es/page", Some("en"));
        assert_eq!(
            (decision.redirect, decision.store, decision.locale.as_str()),
            (None, true, "es")
        );

        // Nothing saved: negotiate, store, redirect.
        let negotiated = root.clone().accept_language("es-ES,es;q=0.9");
        let decision = hidden.remember(&negotiated, "GET", "/", None);
        assert_eq!(decision.redirect.as_deref(), Some("http://localhost/es"));
        assert_eq!((decision.store, decision.locale.as_str()), (true, "es"));

        let english = root.clone().accept_language("en");
        let decision = hidden.remember(&english, "GET", "/", None);
        assert_eq!(
            (decision.redirect, decision.store, decision.locale.as_str()),
            (None, true, "en")
        );

        // Visible default and nothing saved: redirect to the current locale.
        let visible = localization(false, |config| config);
        let decision = visible.remember(&root, "GET", "/", None);
        assert_eq!(decision.redirect.as_deref(), Some("http://localhost/en"));
        assert!(!decision.store);

        // Ignored requests and unsupported stored values pass.
        assert_eq!(hidden.remember(&root, "POST", "/", Some("es")), Decision::default());
        assert_eq!(hidden.remember(&root, "GET", "/", Some("xx")).redirect, None);
    }

    #[test]
    fn remember_stores_a_url_alias_as_given() {
        let aliased = localization(true, |config| config.map_locale("es", "espanol"));
        let root = Context::new().root(ROOT).url("http://localhost/");

        let decision = aliased.remember(&root, "GET", "/espanol/x", None);
        assert_eq!((decision.locale.as_str(), decision.store), ("espanol", true));

        let decision = aliased.remember(&root, "GET", "/", Some("espanol"));
        assert_eq!(decision.redirect.as_deref(), Some("http://localhost/espanol"));
    }

    #[test]
    fn alternates_list_the_page_in_every_locale() {
        let localization = localization(true, |config| config.locales_order(["es", "en"]));
        let context = Context::new().locale("en").root(ROOT).url("http://localhost/page?x=1");

        let alternates = localization.alternates(&context);

        assert_eq!(alternates.len(), 2);
        assert_eq!(
            (
                alternates[0].locale.code.as_str(),
                alternates[0].url.as_str(),
                alternates[0].current
            ),
            ("es", "http://localhost/es/page?x=1", false)
        );
        assert_eq!(
            (
                alternates[1].locale.code.as_str(),
                alternates[1].url.as_str(),
                alternates[1].current
            ),
            ("en", "http://localhost/page?x=1", true)
        );
    }
}
