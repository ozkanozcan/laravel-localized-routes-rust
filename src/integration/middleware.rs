use ::laravel::config::Section;
use ::laravel::container::Inject;
use ::laravel::cookie::Cookie;
use ::laravel::http::{Next, Redirect, Request, Response, middleware};

use crate::Localization;
use crate::integration::config::LocalizationConfig;
use crate::integration::state::LocaleState;

/// A `302` to `target` with `Vary: Accept-Language`, as the PHP middleware answers.
fn redirect(target: String) -> Response {
    Response::new(Redirect::to(target)).with_header("vary", "Accept-Language")
}

/// Detects the locale of the request from its first URL segment and keeps it for the request: `setLocale` of the PHP
/// package, the `localize` middleware (`LaravelLocalizationRoutes`).
///
/// Without a prefix the default locale is used when it is hidden, otherwise the one negotiated from
/// `Accept-Language`. The route group helper adds this middleware first to every locale group; it also reads the
/// route parameters into the request's attributes, so [`Localized`](crate::integration::Localized) can translate the
/// current page.
#[middleware]
pub async fn set_locale(localization: Inject<Localization>, mut request: Request, next: Next) -> Response {
    LocaleState::ensure(&localization, &mut request);

    next.run(request).await
}

/// Marks the route as the translated route `key`, so the current page can be linked in other languages. The
/// translated route helpers (`get_t` and friends) add it. It must run after [`set_locale`].
#[middleware]
pub async fn locale_route(mut request: Request, next: Next, key: String) -> Response {
    if let Some(mut state) = request.extension::<LocaleState>().cloned() {
        state.context.route_key = key;
        state.publish(&mut request);
    }

    next.run(request).await
}

/// Redirects a URL that starts with the hidden default locale to the same URL without it, with status `302` and
/// `Vary: Accept-Language`: `LaravelLocalizationRedirectFilter`. Ignored requests (`urls_ignored`,
/// `http_methods_ignored`) are not redirected.
///
/// For example, with `en` as the hidden default locale, `/en/test` is redirected to `/test`.
#[middleware]
pub async fn localization_redirect(localization: Inject<Localization>, mut request: Request, next: Next) -> Response {
    let state = LocaleState::ensure(&localization, &mut request);

    if let Some(target) = localization.filter_redirect(&state.context, request.method().as_str(), request.path()) {
        if let Ok(session) = request.session() {
            session.reflash();
        }

        return redirect(target);
    }

    next.run(request).await
}

/// Remembers the locale in the session and redirects to it: `LocaleSessionRedirect`. It needs the `web` group's
/// `StartSession`, which runs before route middleware.
///
/// - A locale in the URL is stored in the session.
/// - Without one, a stored locale is redirected to (unless it is the hidden default locale).
/// - With none stored, the locale is negotiated from `Accept-Language` when the default locale is hidden and the
///   header is used, stored, and redirected to.
///
/// The redirect is a `302` with `Vary: Accept-Language`. The session key is `LOCALIZATION_SESSION_KEY`.
#[middleware]
pub async fn locale_session_redirect(
    localization: Inject<Localization>,
    config: Section<LocalizationConfig>,
    mut request: Request,
    next: Next,
) -> ::laravel::Result<Response> {
    let state = LocaleState::ensure(&localization, &mut request);
    let session = request.session()?;
    let stored: Option<String> = session.get(&config.session_key);

    let decision = localization.remember(
        &state.context,
        request.method().as_str(),
        request.path(),
        stored.as_deref(),
    );

    if decision.store {
        session.put(&config.session_key, &decision.locale);
    }

    if let Some(target) = decision.redirect {
        session.reflash();

        return Ok(redirect(target));
    }

    Ok(next.run(request).await)
}

/// Remembers the locale in a long-lived cookie and redirects to it: `LocaleCookieRedirect`. The rules are those of
/// [`locale_session_redirect`], with the cookie `LOCALIZATION_COOKIE_NAME` instead of the session. The cookie
/// follows the framework's cookie rules: it is encrypted by `EncryptCookies` in the `web` group.
#[middleware]
pub async fn locale_cookie_redirect(
    localization: Inject<Localization>,
    config: Section<LocalizationConfig>,
    mut request: Request,
    next: Next,
) -> Response {
    let state = LocaleState::ensure(&localization, &mut request);
    let stored = request.cookie(&config.cookie_name);

    let decision = localization.remember(
        &state.context,
        request.method().as_str(),
        request.path(),
        stored.as_deref(),
    );
    let cookie = || Cookie::new(config.cookie_name.clone(), decision.locale.clone()).forever();

    if let Some(target) = decision.redirect.clone() {
        return redirect(target).with_cookie(cookie());
    }

    let response = next.run(request).await;

    if decision.store {
        response.with_cookie(cookie())
    } else {
        response
    }
}
