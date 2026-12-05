//! The redirect filter and the session and cookie redirects, through real requests.
#![cfg(feature = "laravel")]

mod common;

use common::{Redirects, app};
use laravel::testing::prelude::*;

const HIDDEN: &[(&str, &str)] = &[("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true")];

// LaravelLocalizationRedirectFilter

#[tokio::test]
async fn the_filter_redirects_a_hidden_default_prefix_with_a_302() {
    let app = app(Redirects::Filter, HIDDEN);

    app.get("/en/about")
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/about")
        .assert_header("vary", "Accept-Language");
    app.get("/en")
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/");
}

#[tokio::test]
async fn the_filter_keeps_the_query_string() {
    let app = app(Redirects::Filter, HIDDEN);

    app.get("/en/view/3?tab=a&x=1")
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/view/3?tab=a&x=1");
}

#[tokio::test]
async fn the_filter_leaves_other_urls_alone() {
    let app = app(Redirects::Filter, HIDDEN);

    app.get("/about").await.assert_ok();
    app.get("/").await.assert_ok();
    app.get("/es/acerca").await.assert_ok();
}

#[tokio::test]
async fn the_filter_does_nothing_while_the_default_locale_is_visible() {
    let app = app(Redirects::Filter, &[]);

    app.get("/en/about").await.assert_ok();
}

#[tokio::test]
async fn ignored_urls_are_not_redirected_by_the_filter() {
    let app = app(
        Redirects::Filter,
        &[
            ("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true"),
            ("LOCALIZATION_URLS_IGNORED", "/en/skipped,/api/*"),
        ],
    );

    app.get("/en/skipped").await.assert_ok();
    app.get("/en/about").await.assert_status(302);
}

#[tokio::test]
async fn ignored_methods_are_not_redirected_by_the_filter() {
    let app = app(Redirects::Filter, HIDDEN);

    app.post("/en/form").await.assert_ok().assert_see("posted");
    app.post("/form").await.assert_ok();
}

#[tokio::test]
async fn the_filter_redirects_every_method_that_is_not_ignored() {
    let app = app(
        Redirects::Filter,
        &[
            ("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true"),
            ("LOCALIZATION_HTTP_METHODS_IGNORED", "PUT"),
        ],
    );

    app.post("/en/form")
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/form");
}

// LocaleSessionRedirect

#[tokio::test]
async fn the_session_remembers_the_locale_of_the_url_and_redirects_to_it() {
    let app = app(Redirects::Session, HIDDEN);

    let visit = app.get("/es/acerca").await;
    visit.assert_ok().assert_session_has("locale", "es");

    app.get("/")
        .with_cookies_from(&visit)
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/es")
        .assert_header("vary", "Accept-Language");
}

#[tokio::test]
async fn the_session_redirect_translates_the_current_page() {
    let app = app(Redirects::Session, HIDDEN);

    let visit = app.get("/tr/hakkinda").await;

    app.get("/about")
        .with_cookies_from(&visit)
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/tr/hakkinda");
    app.get("/view/9?x=1")
        .with_cookies_from(&visit)
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/tr/goster/9?x=1");
}

#[tokio::test]
async fn the_session_does_not_redirect_a_stored_hidden_default() {
    let app = app(Redirects::Session, HIDDEN);

    let visit = app.get("/en/about").await;
    visit.assert_ok().assert_session_has("locale", "en");

    app.get("/about").with_cookies_from(&visit).await.assert_ok();
}

#[tokio::test]
async fn without_a_stored_locale_the_accept_language_header_is_negotiated_and_stored() {
    let app = app(Redirects::Session, HIDDEN);

    let first = app.get("/").header("accept-language", "es-ES,es;q=0.9").await;
    first
        .assert_status(302)
        .assert_header("location", "http://localhost/es")
        .assert_session_has("locale", "es");

    // The stored locale wins over a later header.
    app.get("/")
        .with_cookies_from(&first)
        .header("accept-language", "tr")
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/es");
}

#[tokio::test]
async fn a_negotiated_default_locale_stays_put() {
    let app = app(Redirects::Session, HIDDEN);

    app.get("/")
        .header("accept-language", "en")
        .await
        .assert_ok()
        .assert_see("home en ltr")
        .assert_session_has("locale", "en");
    app.get("/")
        .header("accept-language", "de")
        .await
        .assert_ok()
        .assert_see("home en ltr");
}

#[tokio::test]
async fn the_session_redirect_ignores_the_header_when_it_is_switched_off() {
    let app = app(
        Redirects::Session,
        &[
            ("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true"),
            ("LOCALIZATION_USE_ACCEPT_LANGUAGE_HEADER", "false"),
        ],
    );

    app.get("/")
        .header("accept-language", "es")
        .await
        .assert_ok()
        .assert_see("home en ltr");
}

#[tokio::test]
async fn a_visible_default_locale_redirects_unprefixed_urls_to_the_current_locale() {
    let app = app(Redirects::Session, &[]);

    app.get("/about")
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/en/about")
        .assert_header("vary", "Accept-Language");
    app.get("/")
        .header("accept-language", "tr")
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/tr");
    app.get("/en/about").await.assert_ok();
}

#[tokio::test]
async fn the_session_redirect_skips_ignored_requests() {
    let app = app(
        Redirects::Session,
        &[
            ("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true"),
            ("LOCALIZATION_URLS_IGNORED", "/skipped"),
        ],
    );

    let visit = app.get("/es/acerca").await;

    app.get("/skipped").with_cookies_from(&visit).await.assert_ok();
    app.get("/").with_cookies_from(&visit).await.assert_status(302);
    app.post("/form")
        .with_cookies_from(&visit)
        .await
        .assert_ok()
        .assert_see("posted");
}

#[tokio::test]
async fn the_session_key_can_be_renamed() {
    let app = app(
        Redirects::Session,
        &[
            ("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true"),
            ("LOCALIZATION_SESSION_KEY", "app_locale"),
        ],
    );

    app.get("/es")
        .await
        .assert_session_has("app_locale", "es")
        .assert_session_missing("locale");
}

#[tokio::test]
async fn a_url_alias_is_stored_and_redirected_as_given() {
    let app = app(
        Redirects::Session,
        &[
            ("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true"),
            ("LOCALIZATION_LOCALES_MAPPING", "es:espanol"),
        ],
    );

    let visit = app.get("/espanol/acerca").await;
    visit.assert_ok().assert_session_has("locale", "espanol");

    app.get("/")
        .with_cookies_from(&visit)
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/espanol");
}

// LocaleCookieRedirect

#[tokio::test]
async fn the_cookie_remembers_the_locale_of_the_url_and_redirects_to_it() {
    let app = app(Redirects::Cookie, HIDDEN);

    let visit = app.get("/es/acerca").await;
    visit.assert_ok().assert_cookie("locale", "es");

    app.get("/")
        .with_cookies_from(&visit)
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/es")
        .assert_header("vary", "Accept-Language");
}

#[tokio::test]
async fn a_cookie_sent_by_the_client_redirects() {
    let app = app(Redirects::Cookie, HIDDEN);

    app.get("/")
        .cookie("locale", "es")
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/es");
    app.get("/").cookie("locale", "en").await.assert_ok();
    app.get("/").cookie("locale", "xx").await.assert_ok();
}

#[tokio::test]
async fn the_cookie_redirect_negotiates_when_nothing_is_stored() {
    let app = app(Redirects::Cookie, HIDDEN);

    let first = app.get("/").header("accept-language", "tr").await;
    first
        .assert_status(302)
        .assert_header("location", "http://localhost/tr")
        .assert_cookie("locale", "tr");

    let english = app.get("/").header("accept-language", "en").await;
    english.assert_ok().assert_cookie("locale", "en");
}

#[tokio::test]
async fn the_cookie_name_can_be_changed() {
    let app = app(
        Redirects::Cookie,
        &[
            ("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", "true"),
            ("LOCALIZATION_COOKIE_NAME", "lang"),
        ],
    );

    app.get("/es")
        .await
        .assert_cookie("lang", "es")
        .assert_cookie_missing("locale");
    app.get("/")
        .cookie("lang", "tr")
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/tr");
}

#[tokio::test]
async fn the_cookie_redirect_skips_ignored_requests() {
    let app = app(Redirects::Cookie, HIDDEN);

    app.post("/form")
        .cookie("locale", "es")
        .await
        .assert_ok()
        .assert_see("posted");
}

// Both together, as an application usually stacks them.

#[tokio::test]
async fn the_session_redirect_and_the_filter_work_together() {
    let app = app(Redirects::SessionAndFilter, HIDDEN);

    let visit = app.get("/es/acerca").await;
    visit.assert_ok();

    app.get("/")
        .with_cookies_from(&visit)
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/es");
    app.get("/en/about")
        .await
        .assert_status(302)
        .assert_header("location", "http://localhost/about");
}
