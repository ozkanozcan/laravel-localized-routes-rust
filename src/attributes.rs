use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use crate::localization::Localization;
use crate::text::{split, unescape};
use crate::url::Context;

/// Implemented by values that have a translated route key per locale, for example a model with a slug in each
/// language (`LocalizedUrlRoutable` in the PHP package).
///
/// ```
/// use laravel_localized_routes::LocalizedRoutable;
///
/// struct Article { slug_en: String, slug_es: String }
///
/// impl LocalizedRoutable for Article {
///     fn localized_route_key(&self, locale: &str) -> String {
///         if locale == "es" { self.slug_es.clone() } else { self.slug_en.clone() }
///     }
/// }
/// ```
pub trait LocalizedRoutable: Send + Sync + 'static {
    /// The route key (slug) for the locale.
    fn localized_route_key(&self, locale: &str) -> String;
}

/// The value of one route parameter, such as the `{article}` of `article/{article}`.
#[derive(Clone, Default)]
pub enum Attribute {
    /// No value. An optional segment with a null value is left out of the URL.
    #[default]
    Null,
    /// A plain value, escaped when it goes into a URL.
    Text(String),
    /// A value with a route key per locale.
    Localized(Arc<dyn LocalizedRoutable>),
}

impl Attribute {
    /// A value with a route key per locale.
    pub fn localized(value: impl LocalizedRoutable) -> Self {
        Self::Localized(Arc::new(value))
    }

    /// The text the value has in `locale`. [`Attribute::Null`] is empty.
    #[must_use]
    pub fn text(&self, locale: &str) -> String {
        match self {
            Self::Null => String::new(),
            Self::Text(text) => text.clone(),
            Self::Localized(value) => value.localized_route_key(locale),
        }
    }
}

impl fmt::Debug for Attribute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Null => f.write_str("Null"),
            Self::Text(text) => f.debug_tuple("Text").field(text).finish(),
            Self::Localized(_) => f.write_str("Localized(..)"),
        }
    }
}

impl PartialEq for Attribute {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Text(a), Self::Text(b)) => a == b,
            (Self::Localized(a), Self::Localized(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl From<&str> for Attribute {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<String> for Attribute {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<&String> for Attribute {
    fn from(value: &String) -> Self {
        Self::Text(value.clone())
    }
}

impl<T: Into<Self>> From<Option<T>> for Attribute {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

macro_rules! attribute_from_display {
    ($($type:ty),*) => {
        $(impl From<$type> for Attribute {
            fn from(value: $type) -> Self {
                Self::Text(value.to_string())
            }
        })*
    };
}

attribute_from_display!(
    i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, bool, char
);

/// Route parameters by name.
pub type Attributes = BTreeMap<String, Attribute>;

/// Changes or adds the route attributes of a URL for a target locale: the counterpart of the `routes.translation`
/// event of the PHP package. It receives the target locale and the current attributes and returns the attributes to
/// merge over them, for example the translated slug.
pub type AttributeHook = Arc<dyn Fn(&str, &Attributes) -> Attributes + Send + Sync>;

/// The name and optionality of a `{name}`, `{name?}` or `{name:binding}` parameter at the start of `input`, and how
/// many bytes it takes.
pub(crate) fn parameter_at(input: &str) -> Option<(&str, bool, usize)> {
    let rest = input.strip_prefix('{')?;
    let word = |text: &str| {
        text.bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count()
    };

    let name_length = word(rest);
    if name_length == 0 {
        return None;
    }

    let name = &rest[..name_length];
    let mut tail = &rest[name_length..];

    if let Some(binding) = tail.strip_prefix(':') {
        let length = word(binding);
        if length == 0 {
            return None;
        }

        tail = &binding[length..];
    }

    let (optional, tail) = tail.strip_prefix('?').map_or((false, tail), |tail| (true, tail));
    tail.strip_prefix('}')?;

    Some((name, optional, input.len() - tail.len() + 1))
}

/// Whether a route pattern holds at least one parameter.
fn has_parameter(pattern: &str) -> bool {
    pattern
        .match_indices('{')
        .any(|(at, _)| parameter_at(&pattern[at..]).is_some())
}

/// A pattern segment that is exactly one parameter.
fn whole_parameter(segment: &str) -> Option<(&str, bool)> {
    parameter_at(segment)
        .filter(|(_, _, length)| *length == segment.len())
        .map(|(name, optional, _)| (name, optional))
}

pub(crate) fn match_segments(parts: &[&str], segments: &[&str]) -> Option<Attributes> {
    let mut attributes = Attributes::new();
    let mut consumed = 0;

    for (index, part) in parts.iter().enumerate() {
        if let Some(segment) = segments.get(consumed) {
            if part == segment {
                consumed += 1;
            } else if let Some((name, optional)) = whole_parameter(part) {
                if optional && parts.get(index + 1).is_some_and(|next| next == segment) {
                    return None;
                }

                attributes.insert(name.to_owned(), Attribute::Text(unescape(segment)));
                consumed += 1;
            } else {
                return None;
            }
        } else if let Some((name, true)) = whole_parameter(part) {
            attributes.insert(name.to_owned(), Attribute::Null);
            consumed += 1;
        } else {
            return None;
        }
    }

    (consumed >= segments.len()).then_some(attributes)
}

/// The length of a simple optional parameter, `{name?}`, at the start of `input`.
fn simple_optional_len(input: &str) -> Option<usize> {
    let rest = input.strip_prefix('{')?;
    let name = rest
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count();

    (name > 0 && rest[name..].starts_with("?}")).then_some(name + 3)
}

/// Removes every `/{name?}` segment that is still in a route.
pub(crate) fn remove_optional_segments(route: &str) -> String {
    let mut out = String::with_capacity(route.len());
    let mut rest = route;

    while let Some(at) = rest.find('/') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];

        match simple_optional_len(&rest[1..]) {
            Some(length) => rest = &rest[length + 1..],
            None => {
                out.push('/');
                rest = &rest[1..];
            }
        }
    }

    out.push_str(rest);

    out
}

impl Localization {
    /// The route attributes for a URL that is about to be localized. For the current URL (`url` empty) they are the
    /// context's attributes plus what the attribute hook returns for `locale`. For another URL they are recovered by
    /// matching its path against the route patterns.
    pub(crate) fn extract_attributes(&self, context: &Context, url: &str, locale: &str) -> Attributes {
        if !url.is_empty() {
            return self.match_patterns(context, url);
        }

        let mut attributes = context.attributes.clone();

        if let Some(hook) = &self.inner.hook
            && !locale.is_empty()
        {
            let extra = hook(locale, &attributes);
            attributes.extend(extra);
        }

        attributes
    }

    /// Recovers the route attributes of `url` by matching its path against the route patterns of the context
    /// (`/post/{id}`) and the ones registered with [`Localization::register_pattern`], like the router scan of the
    /// PHP package. Values are URL-decoded. An optional parameter that the URL does not have is present as
    /// [`Attribute::Null`]. It returns an empty map when no pattern with parameters fits.
    #[must_use]
    pub fn attributes(&self, context: &Context, url: &str) -> Attributes {
        self.match_patterns(context, url)
    }

    fn match_patterns(&self, context: &Context, url: &str) -> Attributes {
        let parts = split(url);
        let mut path = parts.path.trim_matches('/').to_owned();

        let base = context.base_path.trim_matches('/');
        if !base.is_empty() {
            let prefixed = format!("/{path}");

            if let Some(rest) = crate::url::cut_base(&prefixed, &format!("/{base}")) {
                path = rest.trim_matches('/').to_owned();
            }
        }

        let (rest, _, _) = self.strip_locale(&format!("/{path}"));
        let path = rest.trim_matches('/');
        let segments: Vec<&str> = if path.is_empty() {
            Vec::new()
        } else {
            path.split('/').collect()
        };

        let registered = self
            .inner
            .patterns
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();

        for pattern in context.patterns.iter().chain(registered.iter()) {
            let pattern = pattern.trim_matches('/');

            if !has_parameter(pattern) {
                continue;
            }

            let pattern_parts: Vec<&str> = pattern.split('/').collect();

            if pattern_parts.len() < segments.len() {
                continue;
            }

            if let Some(attributes) = match_segments(&pattern_parts, &segments) {
                return attributes;
            }
        }

        Attributes::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameter_at_reads_the_three_shapes() {
        assert_eq!(parameter_at("{id}"), Some(("id", false, 4)));
        assert_eq!(parameter_at("{id?}"), Some(("id", true, 5)));
        assert_eq!(parameter_at("{post:slug}"), Some(("post", false, 11)));
        assert_eq!(parameter_at("{post:slug?}x"), Some(("post", true, 12)));
        assert_eq!(parameter_at("{}"), None);
        assert_eq!(parameter_at("{a:}"), None);
        assert_eq!(parameter_at("id}"), None);
        assert_eq!(parameter_at("{*path}"), None);
    }

    #[test]
    fn remove_optional_segments_keeps_required_ones() {
        assert_eq!(
            remove_optional_segments("/es/ver/{id}/proyecto/{project_id?}"),
            "/es/ver/{id}/proyecto"
        );
        assert_eq!(
            remove_optional_segments("/es/administrar/{file_id?}"),
            "/es/administrar"
        );
        assert_eq!(remove_optional_segments("/es/a/{b?}/{c?}"), "/es/a");
        assert_eq!(remove_optional_segments("/es/plain"), "/es/plain");
    }

    #[test]
    fn match_segments_fills_optional_parameters_with_null() {
        let parts = ["view", "{id}", "project", "{project_id?}"];

        let found = match_segments(&parts, &["view", "1", "project"]).unwrap();
        assert_eq!(found["id"], Attribute::from("1"));
        assert_eq!(found["project_id"], Attribute::Null);

        let full = match_segments(&parts, &["view", "a%20b", "project", "3"]).unwrap();
        assert_eq!(full["id"], Attribute::from("a b"));
        assert_eq!(full["project_id"], Attribute::from("3"));

        assert!(match_segments(&parts, &["view"]).is_none());
        assert!(match_segments(&parts, &["nothing", "here"]).is_none());
    }

    #[test]
    fn attribute_conversions() {
        assert_eq!(Attribute::from(7).text("en"), "7");
        assert_eq!(Attribute::from(None::<&str>), Attribute::Null);
        assert_eq!(Attribute::from(Some("x")).text("en"), "x");
        assert_eq!(Attribute::Null.text("en"), "");
    }
}
