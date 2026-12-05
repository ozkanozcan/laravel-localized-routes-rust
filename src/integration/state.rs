use std::collections::BTreeMap;

use ::laravel::context::Context as ApplicationContext;
use ::laravel::http::Request;
use serde::{Deserialize, Serialize};

use crate::{Attribute, Context, Localization};

/// Where the middleware keeps the request's state for the view functions.
const KEY: &str = "laravel_localized_routes.request";

/// What the middleware knows about the request: the service and the URL context. It lives in the request extensions.
#[derive(Debug, Clone)]
pub(crate) struct LocaleState {
    pub(crate) localization: Localization,
    pub(crate) context: Context,
}

impl LocaleState {
    /// Detects the locale of a request, as `setLocale` of the PHP package does: the first URL segment when it names a
    /// supported locale; otherwise the default locale when it is hidden, else the negotiated one.
    pub(crate) fn build(localization: &Localization, request: &Request) -> Self {
        let segment = request
            .path()
            .trim_start_matches('/')
            .split('/')
            .next()
            .unwrap_or_default();

        let mut context = Context::new()
            .root(request.origin())
            .url(request.full_url())
            .accept_language(request.header("accept-language").unwrap_or_default());

        context.locale = if let Some(locale) = localization.resolve(segment) {
            locale.to_owned()
        } else if localization.hide_default() {
            localization.default_locale().to_owned()
        } else {
            localization.current(&context)
        };

        if let Some(route) = request.current_route() {
            for (name, value) in route.params() {
                // The router already decoded the value; building the URL escapes it again.
                context.attributes.insert(name.clone(), Attribute::Text(value.clone()));
            }
        }

        Self {
            localization: localization.clone(),
            context,
        }
    }

    /// The state of the request, built and stored when no middleware did it yet.
    pub(crate) fn ensure(localization: &Localization, request: &mut Request) -> Self {
        if let Some(state) = request.extension::<Self>() {
            return state.clone();
        }

        let state = Self::build(localization, request);
        state.publish(request);

        state
    }

    /// Stores the state in the request and for the view functions.
    pub(crate) fn publish(&self, request: &mut Request) {
        request.extensions_mut().insert(self.clone());
        self.remember();
    }

    /// Keeps what the view functions need. A view function cannot see the request.
    pub(crate) fn remember(&self) {
        if ApplicationContext::current().is_none() {
            return;
        }

        ::laravel::context::add_hidden(
            KEY,
            Stored {
                locale: self.context.locale.clone(),
                root: self.context.root.clone(),
                url: self.context.url.clone(),
                route_key: self.context.route_key.clone(),
                accept_language: self.context.accept_language.clone(),
                attributes: self
                    .context
                    .attributes
                    .iter()
                    .map(|(name, value)| (name.clone(), value.text(&self.context.locale)))
                    .collect(),
            },
        );
    }
}

/// The serializable part of the state.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Stored {
    locale: String,
    root: String,
    url: String,
    route_key: String,
    accept_language: String,
    attributes: BTreeMap<String, String>,
}

/// The context the middleware kept for the rest of this request, if there is one.
#[cfg_attr(not(feature = "minijinja"), allow(dead_code))]
pub(crate) fn recall() -> Option<Context> {
    ApplicationContext::current()?;

    let stored = ::laravel::context::get_hidden::<Stored>(KEY)?;
    let mut context = Context::new()
        .locale(stored.locale)
        .root(stored.root)
        .url(stored.url)
        .route_key(stored.route_key)
        .accept_language(stored.accept_language);

    for (name, value) in stored.attributes {
        context.attributes.insert(name, Attribute::Text(value));
    }

    Some(context)
}
