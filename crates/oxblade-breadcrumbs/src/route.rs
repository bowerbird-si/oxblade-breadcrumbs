//! The current route: what a route-bound call takes its name and parameters from.

use laravel::context::Context;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{Error, Result};

/// The hidden context key of the route [`capture_current_route`](crate::capture_current_route) stored.
const ROUTE_KEY: &str = "oxblade-breadcrumbs.route";

/// The hidden context key of [`Breadcrumbs::set_current_route`](crate::Breadcrumbs::set_current_route).
const OVERRIDE_KEY: &str = "oxblade-breadcrumbs.override";

/// The name PHP gives a request that matched no route.
pub(crate) const NOT_FOUND: &str = "errors.404";

/// A route as the middleware captured it.
#[derive(Debug, Serialize, Deserialize)]
struct CapturedRoute {
    handler: String,
    uri: String,
    method: String,
    params: Vec<Value>,
    full_url: String,
}

/// An override set with `set_current_route`.
#[derive(Debug, Serialize, Deserialize)]
struct Override {
    name: String,
    params: Vec<Value>,
}

/// What a route-bound call uses.
#[derive(Debug)]
pub(crate) struct Current {
    /// The handler's path, or the override's name.
    pub(crate) name: String,
    /// The route's parameters, in the order of its pattern.
    pub(crate) params: Vec<Value>,
}

/// Stores the request's route for the rest of the request, for route-bound breadcrumbs.
///
/// The middleware [`share_current_route`](crate::share_current_route) calls this for the routes of
/// the `web` group. Call it yourself from a handler, a middleware or another group when a
/// request to a route outside that group needs route-bound breadcrumbs.
///
/// # Panics
///
/// Panics outside an application, as `laravel::context::add_hidden` does.
pub fn capture_current_route(request: &laravel::http::Request) {
    let Some(route) = request.current_route() else {
        return;
    };
    let names = parameter_names(route.domain(), route.uri());
    let params = names
        .iter()
        .map(|name| {
            route
                .param(name)
                .map_or(Value::Null, |value| Value::String(value.to_owned()))
        })
        .collect();
    laravel::context::add_hidden(
        ROUTE_KEY,
        CapturedRoute {
            handler: route.handler().to_owned(),
            uri: route.uri().to_owned(),
            // PHP's message names the route's first method. The framework does not expose a
            // route's methods, and a `GET` route serves `HEAD` as well, which PHP names `GET`.
            method: match request.method().as_str() {
                "HEAD" => "GET".to_owned(),
                method => method.to_owned(),
            },
            params,
            full_url: request.full_url(),
        },
    );
}

/// The parameter names of a route pattern, in the order a request fills them: the domain's
/// labels first, then the URI's segments.
///
/// A name is written `{name}`, `{name:field}`, `{name?}` or `{*name}`; text may come before it in
/// a segment, and a placeholder ends its segment. `{{` and `}}` are literal braces, and `{}`,
/// which names nothing, gives no parameter.
pub fn parameter_names(domain: Option<&str>, uri: &str) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(domain) = domain {
        names.extend(
            domain
                .split('.')
                .filter_map(|label| label.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')))
                .filter(|name| !name.is_empty())
                .map(str::to_owned),
        );
    }
    names.extend(uri.split('/').filter_map(placeholder));
    names
}

/// The name inside the placeholder that ends `segment`.
fn placeholder(segment: &str) -> Option<String> {
    let bytes = segment.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'{' | b'}' if bytes.get(index + 1) == Some(&bytes[index]) => index += 2,
            b'{' => {
                let inner = segment[index + 1..].strip_suffix('}')?;
                let name = inner.strip_suffix('?').unwrap_or(inner);
                let name = name.strip_prefix('*').unwrap_or(name);
                let name = name.split(':').next().unwrap_or(name);
                // A placeholder without a name is not a parameter.
                return (!name.is_empty()).then(|| name.to_owned());
            }
            _ => index += 1,
        }
    }
    None
}

/// The current route of a route-bound call.
///
/// The override of `set_current_route` comes first, then the captured route, then `errors.404`.
/// Both are read in a web request only: the framework copies hidden context values into queued
/// jobs, and a job is not that request.
pub(crate) fn current() -> Result<Current> {
    if Context::current().is_some_and(|context| context.is_request()) {
        if let Some(override_) = read::<Override>(OVERRIDE_KEY) {
            return Ok(Current {
                name: override_.name,
                params: override_.params,
            });
        }
        if let Some(route) = read::<CapturedRoute>(ROUTE_KEY) {
            // A route without a handler is described with a space: `view contact`, `redirect 302 Found → /new`.
            if route.handler.contains(' ') {
                return Err(Error::UnnamedRoute {
                    method: route.method,
                    uri: route.uri,
                });
            }
            return Ok(Current {
                name: route.handler,
                params: route.params,
            });
        }
        // Nothing was captured: either the request matched no route, or the route's middleware
        // group does not run the middleware that captures.
        return match matched_handler() {
            Some(handler) => Err(Error::RouteNotCaptured { handler }),
            None => Ok(not_found()),
        };
    }
    Ok(not_found())
}

/// The URL of the request, for JSON-LD's fallback: the captured full URL, or the application's.
pub(crate) fn full_url() -> String {
    if Context::current().is_some_and(|context| context.is_request())
        && let Some(route) = read::<CapturedRoute>(ROUTE_KEY)
    {
        return route.full_url;
    }
    laravel::url::to("/")
}

/// Stores the override of a route-bound call. It lasts for the request.
pub(crate) fn set_current(name: &str, params: &[Value]) {
    if Context::current().is_none() {
        return;
    }
    laravel::context::add_hidden(
        OVERRIDE_KEY,
        Override {
            name: name.to_owned(),
            params: params.to_vec(),
        },
    );
}

/// Removes the override.
pub(crate) fn clear_current() {
    if Context::current().is_some() {
        laravel::context::forget_hidden(OVERRIDE_KEY);
    }
}

fn read<T: DeserializeOwned>(key: &str) -> Option<T> {
    Context::current()?;
    laravel::context::get_hidden(key)
}

fn not_found() -> Current {
    Current {
        name: NOT_FOUND.to_owned(),
        params: Vec::new(),
    }
}

/// The handler of the route that matched, when the framework's context holds it. No supported
/// call exposes it to synchronous code; this reads the context's copy through a throwaway request.
fn matched_handler() -> Option<String> {
    let request = laravel::http::Request::from_http(http::Request::new(axum::body::Body::empty()));
    request.current_route().map(|route| route.handler().to_owned())
}
