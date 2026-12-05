//! A tiny Laravel Rust application with localized routes, driven in-process.
//!
//! ```shell
//! cargo run --example app
//! ```
//!
//! In a real application you register the provider in `src/app.rs` and set the `LOCALIZATION_*` variables in `.env`.
//! Translations can also live in `lang/<locale>/routes.json`.

use laravel::Application;
use laravel::http::MiddlewareGroup;
use laravel::testing::prelude::*;
use laravel_localized_routes::MapTranslator;
use laravel_localized_routes::integration::{
    LocaleRoutes, LocalizationServiceProvider, Localized, locale_session_redirect, localization_redirect,
};

async fn home(localized: Localized) -> String {
    format!("Home ({}, {})", localized.native(), localized.direction())
}

async fn about(localized: Localized) -> String {
    let links: Vec<String> = localized
        .alternates()
        .into_iter()
        .map(|alternate| format!("{}: {}", alternate.locale.native, alternate.url))
        .collect();

    format!("About\n{}", links.join("\n"))
}

fn routes(routes: &mut LocaleRoutes<'_>) {
    routes.get("/", home);
    routes.get_t("routes.about", about);
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("LOCALIZATION_LOCALES", "en,es,tr")
        .with_env("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true")
        .with_providers(|providers| {
            providers.add(
                LocalizationServiceProvider::new()
                    .translations(
                        MapTranslator::new()
                            .with("en", "routes.about", "about")
                            .with("es", "routes.about", "acerca")
                            .with("tr", "routes.about", "hakkinda"),
                    )
                    .middleware(
                        MiddlewareGroup::new()
                            .with(locale_session_redirect)
                            .with(localization_redirect),
                    )
                    .routes(routes),
            );
        })
        .create();

    for (path, accept_language) in [
        ("/", ""),
        ("/about", ""),
        ("/es/acerca", ""),
        ("/en/about", ""),
        ("/", "tr-TR,tr;q=0.9"),
    ] {
        let mut request = app.get(path);

        if !accept_language.is_empty() {
            request = request.header("accept-language", accept_language);
        }

        let response = request.await;
        let location = response
            .header("location")
            .map(|value| format!(" -> {value}"))
            .unwrap_or_default();

        println!("GET {path} [{accept_language}] => {}{location}", response.status());
    }
}
