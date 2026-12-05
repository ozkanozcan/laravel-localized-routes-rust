//! Locale prefixes, hidden default locale, translated routes and the language selector, through real requests.
#![cfg(feature = "laravel")]

mod common;

use common::{Redirects, app};
use laravel::testing::prelude::*;

const HIDDEN: &[(&str, &str)] = &[("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true")];

#[tokio::test]
async fn every_locale_has_its_own_prefix() {
    let app = app(Redirects::None, &[]);

    app.get("/en").await.assert_ok().assert_see("home en ltr");
    app.get("/es").await.assert_ok().assert_see("home es ltr");
    app.get("/tr").await.assert_ok().assert_see("home tr ltr");
    app.get("/de").await.assert_not_found();
    app.get("/en/missing").await.assert_not_found();
}

#[tokio::test]
async fn translated_routes_use_the_segment_of_their_locale() {
    let app = app(Redirects::None, &[]);

    app.get("/en/about").await.assert_ok();
    app.get("/es/acerca").await.assert_ok();
    app.get("/tr/hakkinda").await.assert_ok();
    app.get("/es/about").await.assert_not_found();
    app.get("/en/acerca").await.assert_not_found();
}

#[tokio::test]
async fn the_current_page_links_to_its_translation_in_every_language() {
    let app = app(Redirects::None, &[]);

    app.get("/en/about")
        .await
        .assert_see("es=http://localhost/es/acerca")
        .assert_see("tr=http://localhost/tr/hakkinda");
    app.get("/es/acerca")
        .await
        .assert_see("es=http://localhost/es/acerca")
        .assert_see("tr=http://localhost/tr/hakkinda");
}

#[tokio::test]
async fn route_parameters_carry_over_to_the_translated_url() {
    let app = app(Redirects::None, &[]);

    app.get("/en/view/7")
        .await
        .assert_ok()
        .assert_see("es=http://localhost/es/ver/7");
    app.get("/tr/goster/42")
        .await
        .assert_ok()
        .assert_see("es=http://localhost/es/ver/42");
    // The router decodes the parameter; the URL escapes it again.
    app.get("/en/view/a%20b")
        .await
        .assert_see("es=http://localhost/es/ver/a%20b");
    app.get("/en/view/a%2520b")
        .await
        .assert_see("es=http://localhost/es/ver/a%2520b");
    app.get("/en/view/c%C3%A7")
        .await
        .assert_see("es=http://localhost/es/ver/c%C3%A7");
}

#[tokio::test]
async fn a_model_with_a_slug_per_locale_links_each_language_to_its_own_slug() {
    let app = app(Redirects::None, &[]);

    let page = app.get("/en/article/important-change").await;
    page.assert_ok()
        .assert_see("en=http://localhost/en/article/important-change")
        .assert_see("es=http://localhost/es/articulo/cambio-importante")
        .assert_see("tr=http://localhost/tr/makale/onemli-degisiklik");
}

#[tokio::test]
async fn the_default_locale_can_be_hidden() {
    let app = app(Redirects::None, HIDDEN);

    app.get("/").await.assert_ok().assert_see("home en ltr");
    app.get("/about").await.assert_ok();
    app.get("/view/3")
        .await
        .assert_ok()
        .assert_see("es=http://localhost/es/ver/3");
    app.get("/es").await.assert_ok().assert_see("home es ltr");
    app.get("/es/acerca").await.assert_ok();
    app.get("/tr/hakkinda")
        .await
        .assert_ok()
        .assert_see("tr=http://localhost/tr/hakkinda");
}

#[tokio::test]
async fn the_prefixed_default_locale_is_still_served_without_the_redirect_filter() {
    let app = app(Redirects::None, HIDDEN);

    app.get("/en/about").await.assert_ok();
    app.get("/en").await.assert_ok().assert_see("home en ltr");
}

#[tokio::test]
async fn links_to_a_hidden_default_have_no_prefix() {
    let app = app(Redirects::None, HIDDEN);

    app.get("/es/acerca")
        .await
        .assert_ok()
        .assert_see("tr=http://localhost/tr/hakkinda");
    app.get("/es/selector")
        .await
        .assert_see("en=http://localhost/selector")
        .assert_see("es=http://localhost/es/selector*")
        .assert_see("tr=http://localhost/tr/selector");
}

#[tokio::test]
async fn the_language_selector_follows_the_locale_order() {
    let app = app(Redirects::None, &[("LOCALIZATION_LOCALES_ORDER", "tr,es,en")]);

    let page = app.get("/es/selector").await;
    let text = page.text();

    assert_eq!(
        text,
        "tr=http://localhost/tr/selector;es=http://localhost/es/selector*;en=http://localhost/en/selector"
    );
}

#[tokio::test]
async fn the_query_string_is_kept_in_links() {
    let app = app(Redirects::None, &[]);

    app.get("/en/selector?page=2&q=a")
        .await
        .assert_see("es=http://localhost/es/selector?page=2&q=a");
}

#[tokio::test]
async fn a_locale_can_have_another_code_in_urls() {
    let app = app(Redirects::None, &[("LOCALIZATION_LOCALES_MAPPING", "es:espanol")]);

    app.get("/espanol/acerca")
        .await
        .assert_ok()
        .assert_see("tr=http://localhost/tr/hakkinda");
    app.get("/espanol").await.assert_ok().assert_see("home es ltr");
    app.get("/es/acerca").await.assert_not_found();
    app.get("/en/about")
        .await
        .assert_see("es=http://localhost/espanol/acerca");
}

#[tokio::test]
async fn right_to_left_locales_report_their_direction() {
    let app = app(Redirects::None, &[("LOCALIZATION_LOCALES", "en,ar,he")]);

    app.get("/en").await.assert_see("home en ltr");
    app.get("/ar").await.assert_see("home ar rtl");
    app.get("/he").await.assert_see("home he rtl");
}

#[tokio::test]
async fn without_a_prefix_the_locale_is_negotiated_from_accept_language() {
    let app = app(Redirects::None, &[]);

    // The visible default locale also answers unprefixed URLs, as the PHP package's empty route prefix does.
    app.get("/")
        .header("accept-language", "tr-TR,tr;q=0.9")
        .await
        .assert_ok()
        .assert_see("home tr ltr");
    app.get("/")
        .header("accept-language", "de")
        .await
        .assert_ok()
        .assert_see("home en ltr");
    app.get("/").await.assert_ok().assert_see("home en ltr");
}

#[tokio::test]
async fn a_hidden_default_ignores_accept_language_without_a_redirect_middleware() {
    let app = app(Redirects::None, HIDDEN);

    app.get("/")
        .header("accept-language", "es")
        .await
        .assert_ok()
        .assert_see("home en ltr");
}

#[tokio::test]
async fn accept_language_can_be_switched_off() {
    let app = app(Redirects::None, &[("LOCALIZATION_USE_ACCEPT_LANGUAGE_HEADER", "false")]);

    app.get("/")
        .header("accept-language", "tr")
        .await
        .assert_ok()
        .assert_see("home en ltr");
}

#[tokio::test]
async fn the_default_locale_comes_from_the_environment() {
    let app = app(
        Redirects::None,
        &[
            ("LOCALIZATION_DEFAULT_LOCALE", "es"),
            ("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true"),
        ],
    );

    app.get("/").await.assert_ok().assert_see("home es ltr");
    app.get("/acerca").await.assert_ok();
    app.get("/en").await.assert_ok().assert_see("home en ltr");
}

#[tokio::test]
async fn the_default_locale_falls_back_to_app_locale() {
    let app = app(
        Redirects::None,
        &[
            ("APP_LOCALE", "tr"),
            ("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true"),
        ],
    );

    app.get("/").await.assert_ok().assert_see("home tr ltr");
}
