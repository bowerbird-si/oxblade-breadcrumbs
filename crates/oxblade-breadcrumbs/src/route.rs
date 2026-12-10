//! The current route: what a route-bound call takes its name and parameters from.

use laravel::context::Context;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::breadcrumbs::bound_name;
use crate::{Breadcrumbs, Definitions, Error, Result};

/// The hidden context key of the route [`capture_current_route`](crate::capture_current_route) and
/// [`share_current_route`](crate::share_current_route) store.
const ROUTE_KEY: &str = "oxblade-breadcrumbs.route";

/// The hidden context key of [`Breadcrumbs::set_current_route`](crate::Breadcrumbs::set_current_route).
const OVERRIDE_KEY: &str = "oxblade-breadcrumbs.override";

/// The name PHP gives a request that matched no route.
pub(crate) const NOT_FOUND: &str = "errors.404";

tokio::task_local! {
    /// The request's full URL, for JSON-LD's fallback, while the request's handlers run. The
    /// framework copies hidden context values into the payloads of queued jobs; a task-local
    /// value stays with the request.
    static REQUEST_URL: String;
}

/// What a request kept of its route. The framework copies hidden context values into the payloads
/// of the jobs a request dispatches, so a route keeps only what route-bound calls need from it.
#[derive(Debug, Serialize, Deserialize)]
enum Stored {
    /// A route without a handler: PHP's message names its first method and its URI pattern.
    Unnamed { method: String, uri: String },
    /// A handler's route that no definition is bound to: the path is what a missing definition is
    /// reported with, and what `exists` checks.
    Handler { handler: String },
    /// A handler's route that a definition is bound to, with the parameters the definition reads.
    Bound { handler: String, params: Vec<Value> },
    /// A route captured by hand, with everything.
    Captured {
        handler: String,
        method: String,
        uri: String,
        params: Vec<Value>,
        full_url: String,
    },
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
    /// The name to look up: the override's, or the route's handler path.
    pub(crate) name: String,
    /// The parameters, in the order of the route's pattern.
    pub(crate) params: Vec<Value>,
    /// Whether `name` is looked up as it is. An override is; a handler path may name a definition
    /// by a module suffix of it.
    pub(crate) exact: bool,
}

/// Stores the request's route for the rest of the request, for route-bound breadcrumbs.
///
/// The middleware [`share_current_route`](crate::share_current_route) does this for the routes of
/// the `web` group. Call it yourself from a handler, a middleware or another group when a request
/// to a route outside that group needs route-bound breadcrumbs. It keeps everything: the handler's
/// path, the route's parameters and the request's full URL, query string included, in the hidden
/// context, which the framework copies into the payloads of the jobs the request dispatches.
///
/// # Panics
///
/// Panics outside an application, as `laravel::context::add_hidden` does.
pub fn capture_current_route(request: &laravel::http::Request) {
    capture(request, None);
}

/// Stores what route-bound calls need for a route the middleware handles: the parameters only
/// when a definition is bound to the handler, and never the request's URL, which reaches JSON-LD
/// through [`with_request_url`] instead.
pub(crate) fn capture_bound_route(request: &laravel::http::Request, breadcrumbs: &Breadcrumbs) {
    capture(request, Some(breadcrumbs));
}

fn capture(request: &laravel::http::Request, breadcrumbs: Option<&Breadcrumbs>) {
    let Some(route) = request.current_route() else {
        return;
    };
    let handler = route.handler().to_owned();
    // PHP's message names the route's first method. The framework does not expose a route's
    // methods, and a `GET` route serves `HEAD` as well, which PHP names `GET`.
    let method = match request.method().as_str() {
        "HEAD" => "GET".to_owned(),
        method => method.to_owned(),
    };
    let uri = route.uri().to_owned();
    // A route without a handler is described with a space: `view contact`, `redirect 302 Found → /new`.
    let unnamed = handler.contains(' ');
    let stored = match breadcrumbs {
        Some(breadcrumbs) if !unnamed => {
            if bound_name(&breadcrumbs.definitions(), &handler).is_some() {
                Stored::Bound {
                    handler,
                    params: parameters(route),
                }
            } else {
                Stored::Handler { handler }
            }
        }
        Some(_) => Stored::Unnamed { method, uri },
        None => Stored::Captured {
            handler,
            method,
            uri,
            params: parameters(route),
            full_url: request.full_url(),
        },
    };
    laravel::context::add_hidden(ROUTE_KEY, stored);
}

/// The route's parameters in the order of its pattern, domain labels first.
fn parameters(route: &laravel::routing::CurrentRoute) -> Vec<Value> {
    parameter_names(route.domain(), route.uri())
        .into_iter()
        .map(|name| {
            route
                .param(&name)
                .map_or(Value::Null, |value| Value::String(value.to_owned()))
        })
        .collect()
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
///
/// `definitions` are the definitions the call works with. A handler that one of them is bound to
/// was not necessarily bound when the middleware ran, which keeps a route's parameters only
/// then; that handler takes them from the live request.
pub(crate) fn current(definitions: &Definitions) -> Result<Current> {
    if in_request() {
        if let Some(override_) = read::<Override>(OVERRIDE_KEY) {
            return Ok(Current {
                name: override_.name,
                params: override_.params,
                exact: true,
            });
        }
        return match read::<Stored>(ROUTE_KEY) {
            Some(Stored::Unnamed { method, uri }) => Err(Error::UnnamedRoute { method, uri }),
            Some(Stored::Handler { handler }) => Ok(Current {
                params: late_parameters(definitions, &handler),
                name: handler,
                exact: false,
            }),
            Some(Stored::Bound { handler, params }) => Ok(Current {
                name: handler,
                params,
                exact: false,
            }),
            Some(Stored::Captured {
                handler,
                method,
                uri,
                params,
                ..
            }) => {
                if handler.contains(' ') {
                    Err(Error::UnnamedRoute { method, uri })
                } else {
                    Ok(Current {
                        name: handler,
                        params,
                        exact: false,
                    })
                }
            }
            // Nothing was captured: either the request matched no route, or the route's middleware
            // group does not run the middleware that captures.
            None => match matched_handler() {
                Some(handler) => Err(Error::RouteNotCaptured { handler }),
                None => Ok(not_found()),
            },
        };
    }
    Ok(not_found())
}

/// The URL of the request, for JSON-LD's fallback: PHP's `Request::fullUrl()`. The middleware
/// keeps it for the request's handlers; a route captured by hand keeps it in the hidden context;
/// outside both, it is the application's origin.
pub(crate) fn full_url() -> String {
    // The request's URL outlives its context on the task: a job the request runs inline runs
    // under a new context, which is not the request.
    if in_request()
        && let Ok(url) = REQUEST_URL.try_with(String::clone)
    {
        return url;
    }
    if in_request()
        && let Some(Stored::Captured { full_url, .. }) = read::<Stored>(ROUTE_KEY)
    {
        return full_url;
    }
    laravel::url::to("/")
}

/// Runs the rest of the request's handling, `future`, with the request's `url` reachable by
/// [`full_url`].
pub(crate) async fn with_request_url<F: Future>(url: String, future: F) -> F::Output {
    REQUEST_URL.scope(url, future).await
}

/// Stores the override of a route-bound call. It lasts for the web request, and does nothing
/// elsewhere: a command or a job would carry it into the payload of the jobs it dispatches, and
/// nothing there reads it.
pub(crate) fn set_current(name: &str, params: &[Value]) {
    if !in_request() {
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

/// Whether this is a web request.
fn in_request() -> bool {
    Context::current().is_some_and(|context| context.is_request())
}

fn read<T: DeserializeOwned>(key: &str) -> Option<T> {
    Context::current()?;
    laravel::context::get_hidden(key)
}

fn not_found() -> Current {
    Current {
        name: NOT_FOUND.to_owned(),
        params: Vec::new(),
        exact: false,
    }
}

/// The route that matched, as the framework's context holds it, read through `read`. No
/// supported call exposes it to synchronous code; this reads the context's copy through a
/// throwaway request.
fn with_matched_route<T>(read: impl FnOnce(&laravel::routing::CurrentRoute) -> T) -> Option<T> {
    let request = laravel::http::Request::from_http(http::Request::new(axum::body::Body::empty()));
    let route = request.current_route()?;
    Some(read(route))
}

/// The handler of the route that matched.
fn matched_handler() -> Option<String> {
    with_matched_route(|route| route.handler().to_owned())
}

/// The parameters of the route a definition was bound to after the middleware ran. The
/// middleware kept none for that handler, so they come from the live request, as PHP's
/// `Route::parameters()` gives them to a definition registered during the request.
fn late_parameters(definitions: &Definitions, handler: &str) -> Vec<Value> {
    if bound_name(definitions, handler).is_none() {
        return Vec::new();
    }
    with_matched_route(parameters).unwrap_or_default()
}
