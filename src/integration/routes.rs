use ::laravel::http::{Method, MiddlewareGroup};
use ::laravel::routing::{Handler, Route, Router};

use crate::Localization;
use crate::integration::middleware::{locale_route, set_locale};

/// The routes of one locale: the router of the group, its locale and the helpers that register translated routes.
///
/// [`localized_routes`] calls your function once per supported locale with one of these. Plain routes
/// (`routes.get("/", home)`) are registered under the locale's prefix; translated routes
/// (`routes.get_t("routes.about", about)`) get the translated segment of that locale.
pub struct LocaleRoutes<'a> {
    router: &'a mut Router,
    localization: &'a Localization,
    locale: &'a str,
    redirecting: bool,
}

impl LocaleRoutes<'_> {
    /// The locale of the routes being registered.
    #[must_use]
    pub const fn locale(&self) -> &str {
        self.locale
    }

    /// `true` for the extra copy of the default locale's routes that exists only so the redirect middleware can run:
    ///
    /// - A hidden default locale is also registered under its prefix, so that
    ///   [`localization_redirect`](crate::integration::localization_redirect) can redirect `/en/page` to `/page`.
    /// - A visible default locale is also registered without a prefix, so that the session and cookie redirects can
    ///   send `/page` to `/en/page`, as the PHP package does (its route group prefix is empty when the URL has no
    ///   locale).
    #[must_use]
    pub const fn redirecting(&self) -> bool {
        self.redirecting
    }

    /// The service.
    #[must_use]
    pub const fn localization(&self) -> &Localization {
        self.localization
    }

    /// The router of the group, for anything the helpers do not cover (route groups, resources). Routes registered
    /// this way do not take part in recovering route parameters for other URLs: register their patterns with
    /// [`Localization::register_pattern`].
    pub fn router(&mut self) -> &mut Router {
        self.router
    }

    /// Registers `key` as a translated route and returns `/` plus its segment in this group's locale
    /// (`transRoute`), for use as a route URI.
    #[must_use]
    pub fn path(&self, key: &str) -> String {
        format!("/{}", self.localization.trans(key, self.locale))
    }

    /// Registers a route for the given methods under this locale's prefix.
    pub fn on<H, T>(&mut self, methods: &[Method], uri: &str, handler: H) -> &mut Route
    where
        H: Handler<T>,
        T: 'static,
    {
        self.localization.register_pattern(uri);

        self.router.on(methods, uri, handler)
    }

    /// Registers a route for every method under this locale's prefix.
    pub fn any<H, T>(&mut self, uri: &str, handler: H) -> &mut Route
    where
        H: Handler<T>,
        T: 'static,
    {
        self.localization.register_pattern(uri);

        self.router.any(uri, handler)
    }

    /// Registers a translated route for the given methods: the URI is the translated segment of `key`, and the route
    /// knows its key, so the current page can be linked in other languages.
    pub fn on_t<H, T>(&mut self, methods: &[Method], key: &str, handler: H) -> &mut Route
    where
        H: Handler<T>,
        T: 'static,
    {
        let path = self.path(key);
        self.localization.register_pattern(&path);

        self.router
            .on(methods, &path, handler)
            .middleware(locale_route(key.to_owned()))
    }
}

macro_rules! verbs {
    ($($plain:ident, $translated:ident, $method:ident;)*) => {
        impl LocaleRoutes<'_> {
            $(
                #[doc = concat!("Registers a `", stringify!($method), "` route under this locale's prefix.")]
                pub fn $plain<H, T>(&mut self, uri: &str, handler: H) -> &mut Route
                where
                    H: Handler<T>,
                    T: 'static,
                {
                    self.on(&[Method::$method], uri, handler)
                }

                #[doc = concat!("Registers a translated `", stringify!($method), "` route: see [`on_t`](Self::on_t).")]
                pub fn $translated<H, T>(&mut self, key: &str, handler: H) -> &mut Route
                where
                    H: Handler<T>,
                    T: 'static,
                {
                    self.on_t(&[Method::$method], key, handler)
                }
            )*
        }
    };
}

verbs! {
    get, get_t, GET;
    post, post_t, POST;
    put, put_t, PUT;
    patch, patch_t, PATCH;
    delete, delete_t, DELETE;
}

/// Calls `routes` once per supported locale, with the router of a group that is prefixed with the locale's URL code
/// (no prefix for a hidden default locale).
///
/// The first middleware of every group is [`set_locale`]; `middleware` follows, for example
/// [`localization_redirect`](crate::integration::localization_redirect) and
/// [`locale_session_redirect`](crate::integration::locale_session_redirect). The default locale gets one extra copy of
/// the routes, with [`LocaleRoutes::redirecting`] set, so the redirect middleware can run: under its prefix when it is
/// hidden (`/en/page` goes to `/page`), without a prefix when it is visible (`/page` goes to `/en/page`).
///
/// The middleware read the [`Localization`] from the container, so the service provider must be registered.
/// [`LocalizationServiceProvider::routes`](crate::integration::LocalizationServiceProvider::routes) calls this for
/// you on the `web` group.
pub fn localized_routes(
    router: &mut Router,
    localization: &Localization,
    middleware: &MiddlewareGroup,
    routes: impl Fn(&mut LocaleRoutes<'_>),
) {
    for locale in localization.locales() {
        let prefix = localization.prefix(&locale.code);

        register(router, localization, &locale.code, prefix, middleware, false, &routes);

        if prefix.is_empty() {
            let url_code = localization.url_code(&locale.code);

            register(router, localization, &locale.code, url_code, middleware, true, &routes);
        }
    }

    if !localization.hide_default() {
        register(
            router,
            localization,
            localization.default_locale(),
            "",
            middleware,
            true,
            &routes,
        );
    }
}

fn register(
    router: &mut Router,
    localization: &Localization,
    locale: &str,
    prefix: &str,
    middleware: &MiddlewareGroup,
    redirecting: bool,
    routes: &impl Fn(&mut LocaleRoutes<'_>),
) {
    let group = router.middleware(set_locale).middleware(middleware.clone());
    let group = if prefix.is_empty() {
        group
    } else {
        group.prefix(&format!("/{prefix}"))
    };

    group.group(|router| {
        routes(&mut LocaleRoutes {
            router,
            localization,
            locale,
            redirecting,
        });
    });
}
