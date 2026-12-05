//! The MiniJinja view functions.
#![cfg(feature = "minijinja")]

mod common;

use common::{Redirects, builder, provider};
use laravel::testing::prelude::*;
use laravel::view::{View, view};
use laravel_localized_routes::MapTranslator;

async fn page() -> View {
    view("loc::page", ())
}

async fn document() -> View {
    view("loc::page", ())
}

async fn broken() -> View {
    view("loc::broken", ())
}

fn create(env: &[(&'static str, &'static str)]) -> Application {
    builder(
        provider(Redirects::None)
            .translations(
                MapTranslator::new()
                    .with("en", "routes.doc", "doc")
                    .with("es", "routes.doc", "documento"),
            )
            .routes(|routes| {
                common::register(routes);
                routes.get_t("routes.doc", document);
                routes.get("/page", page);
                routes.get("/broken", broken);
            }),
        env,
    )
    .with_views(|views, _| {
        views.namespace("loc", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/views"));
    })
    .create()
}

#[tokio::test]
async fn the_functions_describe_the_current_locale() {
    let app = create(&[]);
    let html = app.get("/es/page").await.text();

    assert!(html.contains(r#"<html lang="es" dir="ltr">"#), "{html}");
    assert!(
        html.contains("name=Spanish native=español script=Latn regional=es_ES"),
        "{html}"
    );
}

#[tokio::test]
async fn locales_lists_the_selector_with_the_current_one_marked() {
    let app = create(&[
        ("LOCALIZATION_LOCALES_ORDER", "tr,es,en"),
        ("LOCALIZATION_LOCALES_MAPPING", "tr:turkce"),
    ]);
    let html = app.get("/es/page").await.text();

    let tr = html.find("[tr|turkce|Türkçe|http://localhost/turkce/page|false]");
    let es = html.find("[es|es|español|http://localhost/es/page|true]");
    let en = html.find("[en|en|English|http://localhost/en/page|false]");

    assert!(tr.is_some() && es.is_some() && en.is_some(), "{html}");
    assert!(tr < es && es < en, "{html}");
}

#[tokio::test]
async fn url_functions_use_the_current_page_and_locale() {
    let app = create(&[]);
    let html = app.get("/en/page").await.text();

    assert!(html.contains("localized=http://localhost/es/page\n"), "{html}");
    assert!(
        html.contains("localized_other=http://localhost/tr/hakkinda\n"),
        "{html}"
    );
    assert!(html.contains("localize=http://localhost/en/logout\n"), "{html}");
    assert!(html.contains("non=http://localhost/page\n"), "{html}");
    assert!(html.contains("route=http://localhost/es/ver/5\n"), "{html}");
    assert!(html.contains("none=http://localhost/es"), "{html}");
}

#[tokio::test]
async fn a_translated_page_links_to_its_translation() {
    let app = create(&[]);
    let html = app.get("/en/doc").await.text();

    assert!(html.contains("localized=http://localhost/es/documento\n"), "{html}");
    assert!(
        html.contains("[es|es|español|http://localhost/es/documento|false]"),
        "{html}"
    );
    assert!(html.contains("non=http://localhost/doc\n"), "{html}");
}

#[tokio::test]
async fn the_hidden_default_has_no_prefix_in_selector_urls() {
    let app = create(&[("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true")]);
    let html = app.get("/es/page").await.text();

    assert!(html.contains("[en|en|English|http://localhost/page|false]"), "{html}");
    assert!(html.contains("localize=http://localhost/es/logout\n"), "{html}");
}

#[tokio::test]
async fn an_unsupported_locale_is_a_view_error() {
    let app = create(&[]);

    app.get("/en/broken").await.assert_server_error();
}
