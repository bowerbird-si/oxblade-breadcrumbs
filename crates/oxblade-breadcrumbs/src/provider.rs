use std::{cell::Cell, sync::Arc};

use laravel::{
    config::{Config, Env},
    container::Registrar,
    foundation::ServiceProvider,
    http::middleware,
};
use oxblade::{check::Signature, eval::Helper, shape::TypeDesc, value::Value};
use oxblade_laravel::{BladeExtensions, register_blade_extensions};

use crate::{Breadcrumb, Breadcrumbs, Error, MAX_NESTED_RENDERS, json_ld, route};

/// Registers breadcrumbs in an application: the handle in the container, the `breadcrumbs::`
/// views, the `breadcrumbs::` template helpers, and the middleware that captures the route.
///
/// Add it, and `oxblade_laravel::BladeServiceProvider`, to the application's providers.
///
/// ```no_run
/// # use oxblade_breadcrumbs::BreadcrumbsServiceProvider;
/// # fn app() -> laravel::Application {
/// laravel::Application::configure()
///     .with_providers(|providers| {
///         providers.add(BreadcrumbsServiceProvider::new());
///     })
///     .create()
/// # }
/// ```
#[derive(Clone)]
pub struct BreadcrumbsServiceProvider {
    breadcrumbs: Breadcrumbs,
}

impl Default for BreadcrumbsServiceProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl BreadcrumbsServiceProvider {
    /// A provider with an empty registry and the default generator.
    pub fn new() -> Self {
        Self {
            breadcrumbs: Breadcrumbs::new(),
        }
    }

    /// A provider for a registry built already, for example with another generator.
    pub fn with_breadcrumbs(breadcrumbs: Breadcrumbs) -> Self {
        Self { breadcrumbs }
    }

    /// The registry the provider registers.
    pub fn breadcrumbs(&self) -> &Breadcrumbs {
        &self.breadcrumbs
    }
}

impl ServiceProvider for BreadcrumbsServiceProvider {
    fn config(&self, config: &mut Config, _: &Env) {
        if config.get::<crate::BreadcrumbsConfig>().is_none() {
            config.set(crate::BreadcrumbsConfig::default());
        }
        let breadcrumbs = self.breadcrumbs.clone();
        register_blade_extensions(config, move |builder: BladeExtensions, _| {
            template(builder, breadcrumbs.clone())
        });
    }

    fn register(&self, app: &mut Registrar) {
        app.views()
            .namespace("breadcrumbs", laravel::embed!("resources/views"));
        app.instance(self.breadcrumbs.clone());
        app.middleware().web(|web| {
            web.append(share_current_route);
        });
    }
}

/// Captures the matched route for route-bound breadcrumbs. The provider appends it to the `web`
/// group; add it to another group, or to a route, whose pages render breadcrumbs by route.
///
/// ```no_run
/// # use oxblade_breadcrumbs::share_current_route;
/// # fn routes(route: &mut laravel::routing::Router) {
/// route.middleware(share_current_route).group(|route| {
///     // ...
/// });
/// # }
/// ```
#[middleware]
pub async fn share_current_route(
    request: laravel::http::Request,
    next: laravel::http::Next,
) -> laravel::http::Response {
    route::capture_current_route(&request);
    next.run(request).await
}

thread_local! {
    static NESTED: Cell<usize> = const { Cell::new(0) };
}

/// Fails when helpers render a view inside a view more than [`MAX_NESTED_RENDERS`] times.
struct Nested;

impl Nested {
    fn enter() -> Result<Self, Error> {
        let depth = NESTED.with(|nested| {
            let depth = nested.get() + 1;
            nested.set(depth);
            depth
        });
        if depth > MAX_NESTED_RENDERS {
            return Err(Error::NestedRenderLimit);
        }
        Ok(Self)
    }
}

impl Drop for Nested {
    fn drop(&mut self) {
        NESTED.with(|nested| nested.set(nested.get() - 1));
    }
}

/// Registers the `breadcrumbs::` helpers: PHP's `Breadcrumbs::` facade, in a template.
fn template(builder: BladeExtensions, breadcrumbs: Breadcrumbs) -> BladeExtensions {
    let optional_name = TypeDesc::Option(Box::new(TypeDesc::String));
    let any = || TypeDesc::Any;
    let list = || TypeDesc::List {
        element: Box::new(TypeDesc::Any),
        length: None,
    };
    let render: Helper = Arc::new({
        let breadcrumbs = breadcrumbs.clone();
        move |args: &[Value<'_>]| render_view(&breadcrumbs, None, args)
    });
    let view: Helper = Arc::new({
        let breadcrumbs = breadcrumbs.clone();
        move |args: &[Value<'_>]| view_helper(&breadcrumbs, args)
    });
    let generate: Helper = Arc::new({
        let breadcrumbs = breadcrumbs.clone();
        move |args: &[Value<'_>]| {
            let (name, params) = split(args)?;
            let params = owned(&params)?;
            let crumbs = breadcrumbs
                .generate(name.as_deref(), &params)
                .map_err(fault)?;
            Ok(Value::List(
                crumbs.iter().map(|crumb| from_json(crumb.to_value())).collect(),
            ))
        }
    });
    let exists: Helper = Arc::new({
        let breadcrumbs = breadcrumbs.clone();
        move |args: &[Value<'_>]| {
            let (name, _) = split(args)?;
            Ok(Value::Bool(breadcrumbs.exists(name.as_deref())))
        }
    });
    let current: Helper = Arc::new(move |_: &[Value<'_>]| {
        Ok(breadcrumbs
            .current()
            .map_err(fault)?
            .map_or(Value::Null, |crumb| from_json(crumb.to_value())))
    });
    let json: Helper = Arc::new(json_helper);
    builder
        .helper_with_signature(
            "breadcrumbs::render",
            render,
            Signature {
                parameters: vec![optional_name.clone()],
                variadic: Some(any()),
                returns: TypeDesc::Html,
            },
        )
        .helper_with_signature(
            "breadcrumbs::view",
            view,
            Signature {
                parameters: vec![TypeDesc::String, optional_name],
                variadic: Some(any()),
                returns: TypeDesc::Html,
            },
        )
        .helper_with_signature(
            "breadcrumbs::generate",
            generate,
            Signature {
                parameters: Vec::new(),
                variadic: Some(any()),
                returns: list(),
            },
        )
        .helper_with_signature(
            "breadcrumbs::exists",
            exists,
            Signature {
                parameters: Vec::new(),
                variadic: Some(any()),
                returns: TypeDesc::Bool,
            },
        )
        .helper_with_signature(
            "breadcrumbs::current",
            current,
            Signature::new(Vec::new(), any()),
        )
        .helper_with_signature(
            "breadcrumbs::json_ld",
            json,
            Signature {
                parameters: vec![list()],
                variadic: None,
                returns: TypeDesc::Html,
            },
        )
}

/// Renders a view of a trail and returns its HTML, as `{{ Breadcrumbs::render(..) }}` prints it.
fn render_view<'a>(
    breadcrumbs: &Breadcrumbs,
    view: Option<&str>,
    args: &[Value<'a>],
) -> oxblade::error::Result<Value<'a>> {
    let _nested = Nested::enter().map_err(fault)?;
    let (name, params) = split(args)?;
    let params = owned(&params)?;
    let view = match view {
        Some(view) => breadcrumbs.view(view, name.as_deref(), &params),
        None => breadcrumbs.render(name.as_deref(), &params),
    }
    .map_err(fault)?;
    let html = view.render().map_err(fault)?;
    Ok(Value::html(html.into_string()))
}

/// `breadcrumbs::view(view, name?, params..)`: the view name comes first.
fn view_helper<'a>(
    breadcrumbs: &Breadcrumbs,
    args: &[Value<'a>],
) -> oxblade::error::Result<Value<'a>> {
    let Some(view) = args.first().and_then(Value::as_str) else {
        return Err(fault("breadcrumbs::view expects a view name first"));
    };
    render_view(breadcrumbs, Some(view), &args[1..])
}

/// Splits a helper's arguments into the optional name and the parameters: a string or `null`
/// first, as PHP's `?string $name`.
fn split<'a, 'b>(args: &'a [Value<'b>]) -> oxblade::error::Result<(Option<String>, Vec<Value<'b>>)> {
    match args.first() {
        None => Ok((None, Vec::new())),
        Some(value) if value.is_null() => Ok((None, args[1..].to_vec())),
        Some(value) => match value.as_str() {
            Some(name) => Ok((Some(name.to_owned()), args[1..].to_vec())),
            None => Err(fault(
                "the first argument is the breadcrumb's name (a string) or null",
            )),
        },
    }
}

/// Converts template values into parameters.
fn owned(params: &[Value<'_>]) -> oxblade::error::Result<Vec<serde_json::Value>> {
    params.iter().map(json).collect()
}

fn json(value: &Value<'_>) -> oxblade::error::Result<serde_json::Value> {
    let text = oxblade::encode::json(value, None, None).map_err(fault)?;
    serde_json::from_str(&text).map_err(fault)
}

/// `breadcrumbs::json_ld(breadcrumbs)`: the structured data of a trail.
fn json_helper<'a>(args: &[Value<'a>]) -> oxblade::error::Result<Value<'a>> {
    let [crumbs] = args else {
        return Err(fault("breadcrumbs::json_ld expects the breadcrumbs"));
    };
    let crumbs = to_breadcrumbs(&json(crumbs)?)?;
    Ok(Value::html(json_ld(&crumbs, &route::full_url())))
}

/// Reads the breadcrumbs a template passes to `breadcrumbs::json_ld`.
fn to_breadcrumbs(value: &serde_json::Value) -> oxblade::error::Result<Vec<Breadcrumb>> {
    value
        .as_array()
        .ok_or_else(|| fault("breadcrumbs::json_ld expects the list breadcrumbs::generate returns"))?
        .iter()
        .map(|crumb| {
            let object = crumb
                .as_object()
                .ok_or_else(|| fault("a breadcrumb is an object"))?;
            let title = object
                .get("title")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| fault("a breadcrumb has a title"))?
                .to_owned();
            let url = object
                .get("url")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned);
            let data = object
                .iter()
                .filter(|(key, _)| key.as_str() != "title" && key.as_str() != "url")
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            Ok(Breadcrumb {
                title,
                url,
                data,
            })
        })
        .collect()
}

fn from_json<'a>(value: serde_json::Value) -> Value<'a> {
    use serde_json::Value as Json;
    match value {
        Json::Null => Value::Null,
        Json::Bool(value) => Value::Bool(value),
        Json::Number(value) => value.as_i64().map_or_else(
            || value.as_f64().map_or(Value::Null, Value::Float),
            Value::Int,
        ),
        Json::String(value) => Value::string(value),
        Json::Array(values) => Value::List(values.into_iter().map(from_json).collect()),
        Json::Object(fields) => Value::Map(
            fields
                .into_iter()
                .map(|(key, value)| (key, from_json(value)))
                .collect(),
        ),
    }
}

fn fault(error: impl std::fmt::Display) -> oxblade::error::Error {
    oxblade::error::Error::new(oxblade::error::ErrorKind::Render, error.to_string(), None)
}
