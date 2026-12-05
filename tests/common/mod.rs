#![allow(dead_code)]

use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::http::MiddlewareGroup;
use laravel_localized_routes::integration::{
    LocaleRoutes, LocalizationServiceProvider, Localized, locale_cookie_redirect, locale_session_redirect,
    localization_redirect,
};
use laravel_localized_routes::{Attribute, MapTranslator};

pub fn translations() -> MapTranslator {
    MapTranslator::new()
        .with("en", "routes.about", "about")
        .with("en", "routes.view", "view/{id}")
        .with("en", "routes.article", "article/{article}")
        .with("es", "routes.about", "acerca")
        .with("es", "routes.view", "ver/{id}")
        .with("es", "routes.article", "articulo/{article}")
        .with("tr", "routes.about", "hakkinda")
        .with("tr", "routes.view", "goster/{id}")
        .with("tr", "routes.article", "makale/{article}")
}

pub async fn home(localized: Localized) -> String {
    format!("home {} {}", localized.locale(), localized.direction())
}

pub async fn about(localized: Localized) -> String {
    format!(
        "about es={} tr={}",
        localized.url("es").unwrap(),
        localized.url("tr").unwrap()
    )
}

pub async fn view_item(localized: Localized) -> String {
    format!("view es={}", localized.url("es").unwrap())
}

pub async fn selector(localized: Localized) -> String {
    localized
        .alternates()
        .iter()
        .map(|alternate| {
            format!(
                "{}={}{}",
                alternate.locale.code,
                alternate.url,
                if alternate.current { "*" } else { "" }
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

pub async fn post_target() -> &'static str {
    "posted"
}

pub struct Article;

impl laravel_localized_routes::LocalizedRoutable for Article {
    fn localized_route_key(&self, locale: &str) -> String {
        match locale {
            "es" => "cambio-importante".to_owned(),
            "tr" => "onemli-degisiklik".to_owned(),
            _ => "important-change".to_owned(),
        }
    }
}

pub async fn article(localized: Localized) -> String {
    let localized = localized.with_attribute("article", Attribute::localized(Article));

    localized
        .alternates()
        .iter()
        .map(|alternate| format!("{}={}", alternate.locale.code, alternate.url))
        .collect::<Vec<_>>()
        .join(";")
}

pub fn register(routes: &mut LocaleRoutes<'_>) {
    routes.get("/", home);
    routes.get("/selector", selector);
    routes.get("/skipped", home);
    routes.post("/form", post_target);
    routes.get_t("routes.about", about);
    routes.get_t("routes.view", view_item);
    routes.get_t("routes.article", article);
}

pub fn provider(redirects: Redirects) -> LocalizationServiceProvider {
    let mut middleware = MiddlewareGroup::new();

    match redirects {
        Redirects::None => {}
        Redirects::Filter => middleware = middleware.with(localization_redirect),
        Redirects::Session => middleware = middleware.with(locale_session_redirect),
        Redirects::Cookie => middleware = middleware.with(locale_cookie_redirect),
        Redirects::SessionAndFilter => {
            middleware = middleware.with(locale_session_redirect).with(localization_redirect);
        }
    }

    LocalizationServiceProvider::new()
        .translations(translations())
        .middleware(middleware)
        .routes(register)
}

#[derive(Clone, Copy)]
pub enum Redirects {
    None,
    Filter,
    Session,
    Cookie,
    SessionAndFilter,
}

/// A test application with the given environment.
pub fn app(redirects: Redirects, env: &[(&'static str, &'static str)]) -> Application {
    builder(provider(redirects), env).create()
}

pub fn builder(provider: LocalizationServiceProvider, env: &[(&'static str, &'static str)]) -> ApplicationBuilder {
    let mut builder = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(move |providers| {
            providers.add(provider.clone());
        })
        .with_env("LOCALIZATION_LOCALES", "en,es,tr");

    for &(key, value) in env {
        builder = builder.with_env(key, value);
    }

    builder
}
