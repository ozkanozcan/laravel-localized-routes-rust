//! The service provider, the configuration section, the request helpers and the console commands.
#![cfg(feature = "laravel")]

mod common;

use common::{Redirects, app, builder, provider};
use laravel::Application;
use laravel::testing::prelude::*;
use laravel_localized_routes::integration::{
    LocaleRoutes, LocalizationConfig, LocalizationServiceProvider, Localized, LocalizedRequest,
};
use laravel_localized_routes::{Attribute, Attributes, Error, Locale, Localization, MapTranslator, Translator};

fn section() -> LocalizationConfig {
    LocalizationConfig {
        locales: vec![],
        default_locale: None,
        use_accept_language_header: true,
        hide_default_locale_in_url: false,
        locales_order: vec![],
        locales_mapping: vec![],
        urls_ignored: vec![],
        http_methods_ignored: vec![],
        cookie_name: "locale".to_owned(),
        session_key: "locale".to_owned(),
        translations_path: "lang".to_owned(),
    }
}

// The configuration section

#[test]
fn the_section_builds_the_core_settings() {
    let config = LocalizationConfig {
        locales: vec!["en".into(), "es".into()],
        default_locale: Some("es".into()),
        hide_default_locale_in_url: true,
        use_accept_language_header: false,
        locales_order: vec!["es".into(), "en".into()],
        locales_mapping: vec!["en:english".into()],
        urls_ignored: vec!["/skipped".into(), " ".into()],
        http_methods_ignored: vec!["post".into()],
        ..section()
    }
    .to_config(None)
    .unwrap();

    assert_eq!(config.locales.len(), 2);
    assert_eq!(config.default_locale, "es");
    assert!(config.hide_default_locale_in_url && !config.use_accept_language_header);
    assert_eq!(config.locales_order, ["es", "en"]);
    assert_eq!(config.locales_mapping["en"], "english");
    assert_eq!(config.urls_ignored, ["/skipped"]);
    assert_eq!(config.http_methods_ignored, ["post"]);
}

#[test]
fn the_section_defaults_follow_the_php_package() {
    let config = LocalizationConfig {
        http_methods_ignored: vec![],
        ..section()
    }
    .to_config(None)
    .unwrap();

    assert_eq!(config.default_locale, "en");
    assert_eq!(config.locales.len(), 1);
    assert_eq!(config.http_methods_ignored, ["POST", "PUT", "PATCH", "DELETE"]);
    assert!(config.use_accept_language_header && !config.hide_default_locale_in_url);
}

#[test]
fn the_section_reports_bad_values() {
    let unknown = LocalizationConfig {
        locales: vec!["en".into(), "xx".into()],
        ..section()
    };
    assert!(matches!(unknown.to_config(None), Err(Error::InvalidConfig(message)) if message.contains("xx")));

    let mapping = LocalizationConfig {
        locales_mapping: vec!["en".into()],
        ..section()
    };
    assert!(
        matches!(mapping.to_config(None), Err(Error::InvalidConfig(message)) if message.contains("locale:urlcode"))
    );

    let default = LocalizationConfig {
        default_locale: Some("xx".into()),
        ..section()
    };
    assert!(matches!(default.to_config(None), Err(Error::InvalidConfig(_))));

    let custom = Locale::new("xx", "Custom");
    assert!(default.to_config(Some(vec![custom])).is_ok());
}

// Booting

#[tokio::test]
#[should_panic(expected = "locale \"tr\" is not in the list of supported locales")]
async fn booting_fails_when_the_default_locale_is_not_supported() {
    let app = app(
        Redirects::None,
        &[("LOCALIZATION_DEFAULT_LOCALE", "tr"), ("LOCALIZATION_LOCALES", "en,es")],
    );

    app.get("/en").await;
}

#[tokio::test]
#[should_panic(expected = "LOCALIZATION_LOCALES names xx")]
async fn booting_fails_for_a_locale_the_table_does_not_have() {
    let app = app(Redirects::None, &[("LOCALIZATION_LOCALES", "en,xx")]);

    app.get("/en").await;
}

#[tokio::test]
#[should_panic(expected = "must be locale:urlcode")]
async fn booting_fails_for_a_malformed_mapping() {
    let app = app(Redirects::None, &[("LOCALIZATION_LOCALES_MAPPING", "es")]);

    app.get("/en").await;
}

#[tokio::test]
async fn the_service_is_in_the_container() {
    let app = app(Redirects::None, &[("LOCALIZATION_LOCALES_MAPPING", "es:espanol")]);
    let localization = app.resolve::<Localization>().await;

    assert_eq!(localization.codes(), ["en", "es", "tr"]);
    assert_eq!(localization.url_code("es"), "espanol");
    assert_eq!(
        localization.translated_routes(),
        ["routes.about", "routes.view", "routes.article"]
    );
}

// Builder options

#[tokio::test]
async fn locales_can_be_given_in_code() {
    let custom = Locale::new("cu", "Custom").native("Kasutaja").script("Latn");
    let app = builder(
        LocalizationServiceProvider::new()
            .locales([laravel_localized_routes::known("en").unwrap(), custom])
            .routes(|routes| {
                routes.get("/", common::home);
            }),
        &[],
    )
    .create();

    app.get("/cu").await.assert_ok().assert_see("home cu ltr");
    app.get("/en").await.assert_ok();
    app.get("/es").await.assert_not_found();
}

#[tokio::test]
async fn the_core_settings_can_be_tweaked_in_code() {
    let app = builder(
        provider(Redirects::None).configure(|config| {
            config.hide_default_locale_in_url = true;
            config.locales_order = vec!["tr".to_owned()];
        }),
        &[],
    )
    .create();

    app.get("/about").await.assert_ok();
    app.get("/es/selector")
        .await
        .assert_see("tr=http://localhost/tr/selector;");
}

#[tokio::test]
async fn a_custom_translator_replaces_the_translations() {
    async fn english(localized: Localized) -> String {
        format!("en={}", localized.url("en").unwrap())
    }

    struct Shouting;

    impl Translator for Shouting {
        fn has(&self, key: &str, locale: &str) -> bool {
            key == "routes.about" && locale != "tr"
        }

        fn get(&self, _key: &str, locale: &str) -> String {
            format!("about-{locale}")
        }
    }

    let app = builder(
        LocalizationServiceProvider::new()
            .translator(Shouting)
            .routes(|routes| {
                routes.get_t("routes.about", english);
            }),
        &[("LOCALIZATION_LOCALES", "en,es")],
    )
    .create();

    app.get("/es/about-es")
        .await
        .assert_ok()
        .assert_see("en=http://localhost/en/about-en");
    app.get("/en/about-en").await.assert_ok();
    app.get("/es/about").await.assert_not_found();
}

#[tokio::test]
async fn the_attribute_hook_translates_parameters() {
    let app = builder(
        provider(Redirects::None).attribute_hook(|locale, attributes: &Attributes| {
            let mut translated = Attributes::new();

            if let Some(Attribute::Text(id)) = attributes.get("id")
                && id == "company"
                && locale == "es"
            {
                translated.insert("id".to_owned(), Attribute::from("empresa"));
            }

            translated
        }),
        &[],
    )
    .create();

    app.get("/en/view/company")
        .await
        .assert_see("es=http://localhost/es/ver/empresa");
    app.get("/en/view/other")
        .await
        .assert_see("es=http://localhost/es/ver/other");
}

#[tokio::test]
async fn translations_are_read_from_json_files() {
    let app = builder(
        LocalizationServiceProvider::new().routes(|routes| {
            routes.get_t("routes.contact", common::about);
            routes.get_t("routes.shop.cart", common::about);
        }),
        &[("LOCALIZATION_TRANSLATIONS_PATH", "tests/lang")],
    )
    .create();

    app.get("/es/contacto")
        .await
        .assert_ok()
        .assert_see("tr=http://localhost/tr/iletisim");
    app.get("/tr/magaza/sepet")
        .await
        .assert_ok()
        .assert_see("es=http://localhost/es/tienda/carrito");
    app.get("/en/shop/cart").await.assert_ok();
}

#[tokio::test]
async fn code_translations_win_over_json_files() {
    let app = builder(
        LocalizationServiceProvider::new()
            .translations(MapTranslator::new().with("es", "routes.contact", "hablanos"))
            .routes(|routes| {
                routes.get_t("routes.contact", common::about);
            }),
        &[("LOCALIZATION_TRANSLATIONS_PATH", "tests/lang")],
    )
    .create();

    app.get("/es/hablanos").await.assert_ok();
    app.get("/es/contacto").await.assert_not_found();
    app.get("/tr/iletisim").await.assert_ok();
}

// Request helpers

async fn plain(localized: Localized) -> String {
    format!("{}|{}", localized.locale(), localized.url("es").unwrap())
}

async fn through_request(request: laravel::http::Request) -> String {
    match request.localized() {
        Some(localized) => format!("has {}", localized.locale()),
        None => "none".to_owned(),
    }
}

async fn helpers(localized: Localized) -> String {
    let attributes = Attributes::from([("id".to_owned(), Attribute::from(11))]);

    [
        format!(
            "name={} native={} script={} regional={} dir={}",
            localized.name(),
            localized.native(),
            localized.script(),
            localized.regional(),
            localized.direction()
        ),
        format!(
            "locales={}",
            localized
                .locales()
                .iter()
                .map(|l| l.code.as_str())
                .collect::<Vec<_>>()
                .join(",")
        ),
        format!("localize={}", localized.localize_url(Some("/logout"))),
        format!("non={}", localized.non_localized_url(None)),
        format!(
            "localized={}",
            localized
                .localized_url("tr", Some("http://localhost/en/about"))
                .unwrap()
        ),
        format!(
            "forced={}",
            localized
                .localized_url_with(
                    "en",
                    Some("/x"),
                    &laravel_localized_routes::UrlOptions::new().force_default_location(true)
                )
                .unwrap()
        ),
        format!(
            "route={}",
            localized.route_url("tr", "routes.view", &attributes).unwrap()
        ),
        format!(
            "key={}",
            localized
                .route_key_from_path("http://localhost/es/acerca")
                .unwrap_or_default()
        ),
        format!("unsupported={}", localized.url("zz").is_err()),
    ]
    .join("\n")
}

fn with_plain_routes(env: &[(&'static str, &'static str)]) -> Application {
    builder(provider(Redirects::None), env)
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/plain", plain);
                route.get("/through-request", through_request);
            });
        })
        .create()
}

#[tokio::test]
async fn the_helpers_work_outside_a_localized_group_with_the_default_locale() {
    let app = with_plain_routes(&[]);

    app.get("/plain").await.assert_ok().assert_see("en|/es/plain");
}

#[tokio::test]
async fn the_request_helper_is_none_without_the_middleware() {
    let app = with_plain_routes(&[]);

    app.get("/through-request").await.assert_see("none");
}

#[tokio::test]
async fn the_request_helper_finds_the_state_inside_a_localized_group() {
    let app = builder(
        provider(Redirects::None).routes(|routes: &mut LocaleRoutes<'_>| {
            routes.get("/through-request", through_request);
        }),
        &[],
    )
    .create();

    app.get("/es/through-request").await.assert_see("has es");
}

#[tokio::test]
async fn every_helper_of_the_request_is_available() {
    let app = builder(
        provider(Redirects::None).routes(|routes| {
            common::register(routes);
            routes.get("/helpers", helpers);
        }),
        &[],
    )
    .create();

    let page = app.get("/es/helpers").await;

    page.assert_ok()
        .assert_see("name=Spanish native=español script=Latn regional=es_ES dir=ltr")
        .assert_see("locales=en,es,tr")
        .assert_see("localize=http://localhost/es/logout")
        .assert_see("non=http://localhost/helpers")
        .assert_see("localized=http://localhost/tr/hakkinda")
        .assert_see("forced=http://localhost/en/x")
        .assert_see("route=http://localhost/tr/goster/11")
        .assert_see("key=routes.about")
        .assert_see("unsupported=true");
}

#[tokio::test]
async fn the_redirecting_copy_is_marked() {
    use std::sync::{Arc, Mutex};

    let seen: Arc<Mutex<Vec<(String, bool)>>> = Arc::default();
    let record = Arc::clone(&seen);

    let app = builder(
        LocalizationServiceProvider::new().routes(move |routes| {
            record
                .lock()
                .unwrap()
                .push((routes.locale().to_owned(), routes.redirecting()));
            routes.get("/", common::home);
        }),
        &[
            ("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true"),
            ("LOCALIZATION_LOCALES", "en,es"),
        ],
    )
    .create();
    app.get("/").await.assert_ok();

    let seen = seen.lock().unwrap().clone();
    assert_eq!(
        seen,
        [
            ("en".to_owned(), false),
            ("en".to_owned(), true),
            ("es".to_owned(), false)
        ]
    );
}

// Console commands

#[tokio::test]
async fn the_locales_command_lists_the_supported_locales() {
    let app = app(
        Redirects::None,
        &[
            ("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true"),
            ("LOCALIZATION_LOCALES_MAPPING", "es:espanol"),
        ],
    );

    app.command("localization:locales")
        .await
        .assert_successful()
        .assert_output_contains("default, hidden")
        .assert_output_contains("español")
        .assert_output_contains("espanol");
}

#[tokio::test]
async fn the_routes_command_lists_translated_segments() {
    let app = app(Redirects::None, &[]);

    app.command("localization:routes es")
        .await
        .assert_successful()
        .assert_output_contains("routes.about")
        .assert_output_contains("acerca")
        .assert_output_contains("/es/acerca");
}

#[tokio::test]
async fn the_routes_command_rejects_an_unsupported_locale() {
    let app = app(Redirects::None, &[]);

    app.command("localization:routes de").await.assert_failed();
}
