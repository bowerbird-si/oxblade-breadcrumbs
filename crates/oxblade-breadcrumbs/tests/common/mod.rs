//! The harness of the PHP oracle's cases: an application per case, the oracle's own views, the
//! same definition sets, routes and handlers as `conformance/php/generate.php`, and the fixtures.
#![allow(dead_code, missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, LazyLock, Mutex},
};

use laravel::{
    Application,
    config::Config,
    container::{Container, Inject},
    foundation::ServiceProvider,
    http::{Request, Response, middleware},
    routing::{Router, Routing},
    testing::MakesHttpRequests,
    view::View,
};
use oxblade::encode::JsonFlags;
use oxblade_breadcrumbs::{
    Breadcrumb, Breadcrumbs, BreadcrumbsConfig, BreadcrumbsServiceProvider, Definitions, Error, Generator,
    Params, Trail,
};
use oxblade_laravel::{BladeEngine, BladeServiceProvider};
use serde_json::{Value, json};

const CASES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/cases");
const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/fixtures");
pub const NAMESPACE: &str = "Diglactic\\Breadcrumbs\\Exceptions\\";
const PAGE_KEY: &str = "conformance-page";

// --- The application -------------------------------------------------------------------------------------------

/// A case's behaviour: what PHP's script or handler does, as a function of the registry.
type Script = Arc<dyn Fn(&Breadcrumbs, Option<&Request>) -> Result<Value, Error> + Send + Sync>;

static SCRIPT: Mutex<Option<Script>> = Mutex::new(None);
static FAILURE: Mutex<Option<Error>> = Mutex::new(None);

/// One world at a time: the script and its failure are process-wide, and handlers run on the
/// application's threads.
static SERIAL: Mutex<()> = Mutex::new(());

/// Which handler serves `/`: a route that only gives URLs, or the case's script.
#[derive(Clone, Copy, PartialEq)]
enum HomeRoute {
    Links,
    Script,
}

static HOME_ROUTE: Mutex<HomeRoute> = Mutex::new(HomeRoute::Links);

async fn dispatch(breadcrumbs: Inject<Breadcrumbs>, request: Request) -> laravel::Result<Response> {
    Ok(match run_script(&breadcrumbs, &request) {
        Ok(Value::String(text)) => Response::new(text),
        Ok(value) => Response::new(laravel_json(&value)),
        Err(_) => Response::new(""),
    })
}

fn run_script(breadcrumbs: &Breadcrumbs, request: &Request) -> Result<Value, Error> {
    let script = SCRIPT.lock().unwrap().clone();
    let result = match script {
        Some(script) => script(breadcrumbs, Some(request)),
        None => Ok(Value::Null),
    };
    *FAILURE.lock().unwrap() = result.as_ref().err().cloned();
    result
}

macro_rules! pages {
    ($($name:ident),* $(,)?) => {
        $(pub async fn $name(breadcrumbs: Inject<Breadcrumbs>, request: Request) -> laravel::Result<Response> {
            dispatch(breadcrumbs, request).await
        })*
    };
}

/// Routes whose handler runs the case's script.
mod pages {
    use super::*;
    pages!(
        home, page, items, opt, domain, child, noop, invalid, bound, shared, fallback, probe
    );
}

/// Routes that only give URLs to definitions. They are never requested.
mod links {
    use super::*;
    pages!(home, about, blog, category, post);
}

/// Renders on a route without a handler. Laravel for Rust 0.2 has no view routes, only
/// redirects, so this middleware stands in for PHP's unnamed closure route.
#[middleware]
pub async fn render_on_redirect(request: Request, next: laravel::http::Next) -> Response {
    let breadcrumbs = laravel::resolve::<Breadcrumbs>().await;
    if let Ok(breadcrumbs) = breadcrumbs
        && let Ok(Value::String(text)) = run_script(&breadcrumbs, &request)
    {
        return Response::new(text);
    }
    next.run(request).await
}

/// Another package that defines a breadcrumb from its provider's boot hook.
struct OtherPackageProvider;

impl ServiceProvider for OtherPackageProvider {
    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        let breadcrumbs = app.resolve::<Breadcrumbs>().await?;
        breadcrumbs.for_("home", |trail: &mut Trail, _| {
            trail.push_link("Home", "/");
            Ok(())
        })?;
        Ok(())
    }
}

/// A generator that replaces generation, as `breadcrumbs.generator-class` does.
struct CustomGenerator;

impl Generator for CustomGenerator {
    fn generate(
        &self,
        _definitions: &Definitions,
        _name: &str,
        _params: &Params<'_>,
    ) -> Result<Vec<Breadcrumb>, Error> {
        Ok(vec![Breadcrumb::new(
            "custom-generator",
            None,
            serde_json::Map::new(),
        )])
    }
}

// --- Helpers ----------------------------------------------------------------------------------------------------

/// The PHP exception an error stands for, with its message.
pub fn describe(error: &Error) -> (&'static str, String) {
    let class = match error {
        Error::DuplicateBreadcrumb { .. } => "DuplicateBreadcrumbException",
        Error::InvalidBreadcrumb { .. } => "InvalidBreadcrumbException",
        Error::UnnamedRoute { .. } => "UnnamedRouteException",
        Error::ViewNotSet => "ViewNotSetException",
        other => panic!("unexpected error: {other}"),
    };
    (class, error.to_string())
}

/// What Laravel's `response()->json` writes.
pub fn laravel_json(value: &Value) -> String {
    if value.is_null() {
        return "{}".to_owned();
    }
    oxblade::encode::json(value, Some(JsonFlags::BLADE_DEFAULT), None).unwrap()
}

/// A trail as PHP's `Collection::all()` shows it.
pub fn crumbs(breadcrumbs: &Breadcrumbs, name: Option<&str>, params: &[Value]) -> Result<Value, Error> {
    Ok(serde_json::to_value(breadcrumbs.generate(name, params)?).unwrap())
}

pub fn rendered(view: View) -> Result<Value, Error> {
    let html = view.render()?;
    Ok(Value::String(html.into_string()))
}

/// The oracle application's own views, in oxblade form.
fn write_views(root: &Path, override_breadcrumbs: bool) {
    let views = root.join("resources/views");
    std::fs::create_dir_all(views.join("errors")).unwrap();
    let write = |name: &str, body: &str| std::fs::write(views.join(name), body).unwrap();
    write("page.blade.html", "<main>{{ breadcrumbs::render() }}</main>\n");
    write("static.blade.html", "<main>{{ breadcrumbs::render() }}</main>\n");
    write(
        "layout.blade.html",
        "<html><body>@yield('crumbs')</body></html>\n",
    );
    write(
        "section.blade.html",
        "@extends('layout')\n@section('crumbs')\n    {{ breadcrumbs::render() }}\n@endsection\n",
    );
    write(
        "errors/404.blade.html",
        "<main status=\"not-found\">{{ breadcrumbs::render() }}</main>\n",
    );
    write(
        "crumbs.blade.html",
        concat!(
            "@if (breadcrumbs.is_empty())\n    <p>No breadcrumbs</p>\n@else\n    <ul class=\"crumbs\">\n",
            "        @foreach (crumb in breadcrumbs)\n",
            "            <li>{{ loop.index }}:{{ crumb.title }}@if (php::boolval(crumb.url)) ({{ crumb.url }})@endif</li>\n",
            "        @endforeach\n    </ul>\n@endif\n",
        ),
    );
    write(
        "loop.blade.html",
        "<ul>@foreach (crumb in breadcrumbs::generate('home'))<li>{{ crumb.title }}</li>@endforeach</ul>\n",
    );
    if override_breadcrumbs {
        let vendor = views.join("vendor/breadcrumbs");
        std::fs::create_dir_all(&vendor).unwrap();
        std::fs::write(
            vendor.join("bootstrap5.blade.html"),
            "<nav data-override=\"bootstrap5\">@foreach (crumb in breadcrumbs){{ crumb.title }}|@endforeach</nav>\n",
        )
        .unwrap();
    }
}

// --- Cases and fixtures -----------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Case {
    pub id: String,
    data: Value,
    shapes: Value,
}

impl Case {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.data.get(key)
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        self.data.get(key).and_then(Value::as_str)
    }

    /// A list argument: `params`, `with`, or `items`.
    pub fn list(&self, key: &str) -> Vec<Value> {
        match self.get(key) {
            Some(Value::Array(values)) => values.clone(),
            Some(value) => vec![value.clone()],
            None => Vec::new(),
        }
    }

    /// The trail of a `shape`, or the case's `items`.
    pub fn items(&self) -> Vec<Value> {
        match self.get("shape") {
            Some(shape) => self.shapes[shape.as_str().unwrap()].as_array().unwrap().clone(),
            None => match self.get("items") {
                Some(Value::Array(values)) => values.clone(),
                Some(value) => vec![value.clone()],
                None => Vec::new(),
            },
        }
    }

    pub fn app_config(&self, key: &str) -> Option<&Value> {
        self.get("app")
            .and_then(|app| app.get("config"))
            .and_then(|values| values.get(key))
    }

    /// The case's `app.config`, the `breadcrumbs.*` keys as a configuration.
    pub fn config(&self) -> BreadcrumbsConfig {
        let mut config = BreadcrumbsConfig::default();
        if let Some(value) = self.app_config("breadcrumbs.view").and_then(Value::as_str) {
            config.view = value.to_owned();
        }
        if let Some(value) = self.app_config("breadcrumbs.unnamed-route-exception") {
            config.unnamed_route_exception = value.as_bool().unwrap_or(true);
        }
        if let Some(value) = self.app_config("breadcrumbs.missing-route-bound-breadcrumb-exception") {
            config.missing_route_bound_breadcrumb_exception = value.as_bool().unwrap_or(true);
        }
        if let Some(value) = self.app_config("breadcrumbs.invalid-named-breadcrumb-exception") {
            config.invalid_named_breadcrumb_exception = value.as_bool().unwrap_or(true);
        }
        config
    }

    fn custom_generator(&self) -> bool {
        self.app_config("breadcrumbs.generator-class").is_some()
    }

    fn other_package(&self) -> bool {
        self.app_config("app.providers")
            .and_then(Value::as_array)
            .is_some_and(|providers| {
                providers.iter().any(|provider| {
                    provider
                        .as_str()
                        .is_some_and(|provider| provider.ends_with("OtherPackageProvider"))
                })
            })
    }

    fn override_view(&self) -> bool {
        self.app_config("view.paths").is_some()
    }
}

pub fn cases(group: &str) -> Vec<Case> {
    let document: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{CASES}/{group}.json")).unwrap()).unwrap();
    document["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| Case {
            id: case["id"].as_str().unwrap().to_owned(),
            data: case.clone(),
            shapes: document["shapes"].clone(),
        })
        .collect()
}

pub fn case(group: &str, id: &str) -> Case {
    cases(group).into_iter().find(|case| case.id == id).unwrap()
}

/// A case of the test's own, not of the oracle: the same shape as a case file's entry.
pub fn custom(data: Value) -> Case {
    let id = data["id"].as_str().unwrap_or("custom").to_owned();
    Case {
        id,
        data,
        shapes: Value::Null,
    }
}

static FIXTURE: LazyLock<HashMap<String, Value>> = LazyLock::new(|| {
    let mut fixtures = HashMap::new();
    for group in ["generate", "render", "route", "exceptions", "config", "provider"] {
        let document: Value =
            serde_json::from_str(&std::fs::read_to_string(format!("{FIXTURES}/{group}.json")).unwrap())
                .unwrap();
        for entry in document["cases"].as_array().unwrap() {
            fixtures.insert(entry["id"].as_str().unwrap().to_owned(), entry.clone());
        }
    }
    fixtures
});

/// The fixture of a case: `{ "id", "out" }` or `{ "id", "exception": { "class", "message" } }`.
pub fn expected(id: &str) -> &'static Value {
    FIXTURE.get(id).unwrap_or_else(|| panic!("no fixture {id}"))
}

/// Asserts that a result equals PHP's fixture. `ViewNotSet` is compared by class only: its
/// message names the setting instead of PHP's configuration file.
pub fn assert_matches(id: &str, result: &Result<Value, Error>) {
    let expected = expected(id);
    match (&expected["exception"], result) {
        (exception, Err(error)) if !exception.is_null() => {
            let (class, message) = describe(error);
            assert_eq!(
                format!("{NAMESPACE}{class}"),
                exception["class"].as_str().unwrap(),
                "{id}: class"
            );
            if !matches!(error, Error::ViewNotSet) {
                assert_eq!(message, exception["message"].as_str().unwrap(), "{id}: message");
            }
        }
        (_, Ok(value)) => {
            assert!(
                expected["exception"].is_null(),
                "{id}: PHP failed with {}",
                expected["exception"]
            );
            assert_eq!(value, &expected["out"], "{id}");
        }
        (_, Err(error)) => panic!(
            "{id}: PHP produced {}, the port failed with {error}",
            expected["out"]
        ),
    }
}

// --- Routes -----------------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum Routes {
    None,
    Basic,
    Page,
    Home,
    Items,
    Opt,
    Domain,
    Redirect(String),
    /// PHP's `Route::view($uri, ..)`: the framework has no view routes, so a redirect without a
    /// handler stands in for it, as for `Redirect`.
    View(String),
    Named(&'static str, String),
    Shared,
    Fallback,
    Bound,
}

impl Routes {
    pub fn of(case: &Case) -> Self {
        match case.text("routes") {
            None => Self::None,
            Some("basic") => Self::Basic,
            Some("page") => Self::Page,
            Some("home") => Self::Home,
            Some("items") => Self::Items,
            Some("opt") => Self::Opt,
            Some("domain") => Self::Domain,
            Some("unnamed") => Self::Redirect(case.text("routeUri").unwrap().to_owned()),
            Some("view") => Self::View(case.text("routeUri").unwrap().to_owned()),
            Some("named") => Self::Named(
                match case.text("routeName") {
                    Some("child") => "child",
                    Some("noop") => "noop",
                    Some("invalid") => "invalid",
                    Some(other) => panic!("unknown route name {other}"),
                    None => panic!("a named route set needs a routeName"),
                },
                case.text("routeUri").unwrap().to_owned(),
            ),
            Some("shared") => Self::Shared,
            Some("fallback") => Self::Fallback,
            Some("bound-explicit") | Some("bound-implicit") => Self::Bound,
            Some(other) => panic!("unknown routes {other}"),
        }
    }

    pub fn on_redirect(&self) -> bool {
        matches!(self, Self::Redirect(_) | Self::View(_))
    }
}

fn register(routes: &mut Router, which: Routes, probe: bool) {
    match which {
        Routes::None => {}
        Routes::Basic => {
            routes.get("/", links::home);
            routes.get("about", links::about);
            routes.get("blog", links::blog);
            routes.get("blog/category/{category}", links::category);
            routes.get("blog/post/{post}", links::post);
        }
        Routes::Page => {
            routes.get("/", pages::home);
            routes.get("/page/{id}", pages::page);
        }
        Routes::Home => {
            routes.get("/", pages::home);
        }
        Routes::Items => {
            routes.get("/", pages::home);
            routes.get("/items/{a}/{b}", pages::items);
        }
        Routes::Opt => {
            routes.get("/", pages::home);
            routes.get("/opt/{a?}/{b?}", pages::opt);
        }
        Routes::Domain => {
            routes.get("/", pages::home);
            routes.domain("{account}.example.com").group(|routes| {
                routes.get("/d/{id}", pages::domain);
            });
        }
        Routes::Redirect(uri) | Routes::View(uri) => {
            routes.redirect(&uri, "/nowhere");
        }
        Routes::Named(name, uri) => match name {
            "child" => {
                routes.get(&uri, pages::child);
            }
            "noop" => {
                routes.get(&uri, pages::noop);
            }
            _ => {
                routes.get(&uri, pages::invalid);
            }
        },
        Routes::Shared => {
            routes.get("/first", pages::shared);
            routes.get("/second", pages::shared);
        }
        Routes::Fallback => {
            routes.fallback(pages::fallback);
        }
        Routes::Bound => {
            routes.get("/", pages::home);
            routes.get("/post/{post}", pages::bound);
        }
    }
    if probe {
        routes.get("/__probe", pages::probe);
    }
}

// --- The world --------------------------------------------------------------------------------------------------

pub struct World {
    pub app: Application,
    pub breadcrumbs: Breadcrumbs,
    root: tempfile::TempDir,
    _serial: std::sync::MutexGuard<'static, ()>,
}

impl World {
    /// The application's `resources/views`.
    pub fn views(&self) -> std::path::PathBuf {
        self.root.path().join("resources/views")
    }
}

/// Where a world's routes live: in the `web` group, which captures the route, or in no group.
#[derive(Clone, Copy, PartialEq)]
enum Group {
    Web,
    None,
}

pub fn world(case: &Case, script: Script, probe: bool) -> World {
    build(case, script, probe, Group::Web)
}

/// The case's routes outside every group, so `share_current_route` never runs for them.
pub fn world_outside_groups(case: &Case, script: Script) -> World {
    build(case, script, false, Group::None)
}

fn build(case: &Case, script: Script, probe: bool, group: Group) -> World {
    let serial = SERIAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let root = tempfile::tempdir().unwrap();
    write_views(root.path(), case.override_view());
    let breadcrumbs = if case.custom_generator() {
        Breadcrumbs::with_generator(Arc::new(CustomGenerator))
    } else {
        Breadcrumbs::new()
    };
    let config = case.config();
    let other_package = case.other_package();
    let which = Routes::of(case);
    *HOME_ROUTE.lock().unwrap() = if matches!(which, Routes::Basic | Routes::None) {
        HomeRoute::Links
    } else {
        HomeRoute::Script
    };
    let on_redirect = which.on_redirect();
    let registered = breadcrumbs.clone();
    let app = Application::configure()
        .for_testing(root.path())
        .with_config(move |app: &mut Config, _| {
            app.app.url = "http://localhost".to_owned();
            app.set(config);
        })
        .with_providers(move |providers| {
            if other_package {
                providers.add(OtherPackageProvider);
            }
            providers.add(BreadcrumbsServiceProvider::with_breadcrumbs(registered));
            providers.add(BladeServiceProvider::new(|_| BladeEngine::new()));
        })
        .with_routing(move |routing: &mut Routing, _| match group {
            Group::Web => {
                routing.web(move |routes| register(routes, which, probe));
            }
            Group::None => {
                routing.routes(move |routes| register(routes, which, false));
            }
        })
        .with_middleware(move |middleware: &mut laravel::http::MiddlewareConfig, _| {
            if on_redirect {
                middleware.web(|web| {
                    web.append(render_on_redirect);
                });
            }
        })
        .create();
    *SCRIPT.lock().unwrap() = Some(script);
    *FAILURE.lock().unwrap() = None;
    World {
        app,
        breadcrumbs,
        root,
        _serial: serial,
    }
}

/// Sends a request to a world's application: the status and body PHP records, or the script's error.
pub async fn send(world: &World, method: &str, uri: &str) -> Result<Value, Error> {
    let response = world
        .app
        .request(method.parse().expect("an HTTP method"), uri)
        .await;
    if let Some(error) = FAILURE.lock().unwrap().clone() {
        return Err(error);
    }
    Ok(json!({ "status": response.status().as_u16(), "body": response.text() }))
}

/// Sends a `GET` request to a world's application.
pub async fn get(world: &World, uri: &str) -> Result<Value, Error> {
    send(world, "GET", uri).await
}

/// Runs a case the way PHP does: outside a request when PHP does, on the probe route of a web
/// request when PHP leans on `setCurrentRoute`, and as a request when PHP makes one.
pub async fn run(case: &Case) -> Result<Value, Error> {
    let name = case.text("fn").unwrap_or_default();
    let (script, probe, uri) = match name {
        "get" => (
            handler_script(case),
            false,
            case.text("uri").unwrap_or("/").to_owned(),
        ),
        "set-current-route" => (override_script(case), true, "/__probe".to_owned()),
        _ => (scope_script(case), false, String::new()),
    };
    let world = world(case, script, probe);
    if let Some(set) = case.text("defs") {
        define(set, &world.breadcrumbs);
    }
    define_loaded_files(case, &world.breadcrumbs);
    world.app.boot().await.unwrap();
    if uri.is_empty() {
        let breadcrumbs = world.breadcrumbs.clone();
        return world
            .app
            .scope(async move || run_script(&breadcrumbs, &unused_request()))
            .await;
    }
    let result = send(&world, case.text("method").unwrap_or("GET"), &uri).await;
    if name == "set-current-route" {
        // PHP records the override's result directly; the probe route returns it as a body.
        return result.map(|value| {
            value["body"]
                .as_str()
                .and_then(|body| serde_json::from_str::<Value>(body).ok())
                .unwrap_or_else(|| value["body"].clone())
        });
    }
    result
}

/// A request to pass to a script that runs outside a request.
fn unused_request() -> Request {
    Request::from_http(http::Request::new(axum::body::Body::empty()))
}

// --- Definitions: the sets of generate.php ----------------------------------------------------------------------

macro_rules! both {
    ($b:expr, $name:literal, $body:expr) => {{
        $b.for_($name, $body).unwrap();
        $b.for_(concat!("pages::", $name), $body).unwrap();
    }};
}

/// The URL of the application's home page.
fn home_route() -> laravel::Result<String> {
    match *HOME_ROUTE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
    {
        HomeRoute::Links => laravel::url::route(links::home, ()),
        HomeRoute::Script => laravel::url::route(pages::home, ()),
    }
}

fn home(b: &Breadcrumbs, name: &str) {
    b.for_(name, |t: &mut Trail, _| {
        t.push_link("Home", home_route()?);
        Ok(())
    })
    .unwrap();
}

fn home_url(b: &Breadcrumbs, name: &str) {
    b.for_(name, |t: &mut Trail, _| {
        t.push_link("Home", laravel::url::to("/"));
        Ok(())
    })
    .unwrap();
}

pub fn define(set: &str, b: &Breadcrumbs) {
    match set {
        "override-suffix" => b
            .for_("pages::home", |trail: &mut Trail, _: &Params| {
                trail.push_link("Home", "/");
                Ok(())
            })
            .unwrap(),
        "basic" => {
            home(b, "home");
            b.for_("about", |t: &mut Trail, _| {
                t.parent("home", &[])?
                    .push_link("About", laravel::url::route(links::about, ())?);
                Ok(())
            })
            .unwrap();
            b.for_("blog", |t, _| {
                t.parent("home", &[])?
                    .push_link("Blog", laravel::url::route(links::blog, ())?);
                Ok(())
            })
            .unwrap();
            b.for_("category", |t, p| {
                let category = p.value(0)?;
                let id = category["id"].as_i64().unwrap_or_default();
                t.parent("blog", &[])?.push_link(
                    category["title"].as_str().unwrap_or_default().to_owned(),
                    laravel::url::route(links::category, id)?,
                );
                Ok(())
            })
            .unwrap();
            b.for_("post", |t, p| {
                let post = p.value(0)?;
                t.parent("category", &[post["category"].clone()])?.push_link(
                    post["title"].as_str().unwrap_or_default().to_owned(),
                    laravel::url::route(links::post, post["id"].as_i64().unwrap_or_default())?,
                );
                Ok(())
            })
            .unwrap();
        }
        "output" => {
            home_url(b, "home");
            b.for_("blog", |t, _| {
                t.parent("home", &[])?.push("Blog");
                Ok(())
            })
            .unwrap();
            b.for_("category", |t, p| {
                let category = p.value(0)?;
                let id = category["id"].as_i64().unwrap_or_default();
                t.parent("blog", &[])?.push_link(
                    category["title"].as_str().unwrap_or_default().to_owned(),
                    laravel::url::to(&format!("blog/category/{id}")),
                );
                Ok(())
            })
            .unwrap();
        }
        "list" => b
            .for_("list", |t, p| {
                for item in p.value(0)?.as_array().ok_or_else(|| Error::WrongParameter {
                    index: 0,
                    message: "a list of breadcrumbs".to_owned(),
                })? {
                    let url = item.get("url").and_then(Value::as_str).map(str::to_owned);
                    let data = item
                        .get("data")
                        .and_then(Value::as_object)
                        .map(|data| {
                            data.iter()
                                .map(|(key, value)| (key.clone(), value.clone()))
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    t.push_with(item["title"].as_str().unwrap_or_default().to_owned(), url, data);
                }
                Ok(())
            })
            .unwrap(),
        "noop" => both!(b, "noop", |_: &mut Trail, _: &Params| Ok(())),
        "home" => home_url(b, "home"),
        "ancestors" => {
            b.for_("blog", |t: &mut Trail, _| {
                t.push_link("Blog", laravel::url::to("/"));
                Ok(())
            })
            .unwrap();
            b.for_("category", |t, p| {
                let category = p.value(0)?;
                t.parent("blog", &[])?;
                for ancestor in category["ancestors"].as_array().map_or(&[][..], Vec::as_slice) {
                    let id = ancestor["id"].as_i64().unwrap_or_default();
                    t.push_link(
                        ancestor["title"].as_str().unwrap_or_default().to_owned(),
                        laravel::url::to(&format!("category/{id}")),
                    );
                }
                let id = category["id"].as_i64().unwrap_or_default();
                t.push_link(
                    category["title"].as_str().unwrap_or_default().to_owned(),
                    laravel::url::to(&format!("category/{id}")),
                );
                Ok(())
            })
            .unwrap();
        }
        "recursive" => {
            b.for_("blog", |t: &mut Trail, _| {
                t.push_link("Blog", laravel::url::to("/"));
                Ok(())
            })
            .unwrap();
            b.for_("category", |t, p| {
                let category = p.value(0)?;
                let id = category["id"].as_i64().unwrap_or_default();
                let title = category["title"].as_str().unwrap_or_default().to_owned();
                let url = laravel::url::to(&format!("category/{id}"));
                match category.get("parent") {
                    Some(parent) if !parent.is_null() => {
                        t.parent("category", std::slice::from_ref(parent))?
                    }
                    _ => t.parent("blog", &[])?,
                };
                t.push_link(title, url);
                Ok(())
            })
            .unwrap();
        }
        "chain" => {
            b.for_("home", |t: &mut Trail, _| {
                t.push("Some Data").push("Another Set");
                Ok(())
            })
            .unwrap();
            b.for_("blog.index", |t, _| {
                t.parent("home", &[])?.push("Yet Another");
                Ok(())
            })
            .unwrap();
        }
        "two" => {
            both!(b, "sample", |t: &mut Trail, p: &Params| two_params(
                t, p, "Sample"
            ));
            both!(b, "items", |t: &mut Trail, p: &Params| two_params(t, p, "Items"));
            both!(b, "opt", |t: &mut Trail, p: &Params| two_params(t, p, "Opt"));
            both!(b, "domain", |t: &mut Trail, p: &Params| {
                t.push(format!(
                    "Account {}, page {}",
                    text(p.value(0)?)?,
                    text(p.value(1)?)?
                ));
                Ok(())
            });
        }
        "current-flag" => {
            home(b, "home");
            b.for_("post", |t, p| {
                let post = p.value(0)?;
                t.push_link("Home", home_route()?);
                t.push_link(
                    post["title"].as_str().unwrap_or_default().to_owned(),
                    laravel::url::route(links::post, post["id"].as_i64().unwrap_or_default())?,
                );
                t.push_with("Page 2", None, [("current", json!(false))]);
                Ok(())
            })
            .unwrap();
        }
        "flags" => b
            .for_("flags", |t, p| {
                t.push_link("Home", laravel::url::to("/"));
                t.push_with("Last", None, [("current", p.value(0)?.clone())]);
                Ok(())
            })
            .unwrap(),
        "page" => {
            home(b, "home");
            b.for_("page", |t: &mut Trail, p: &Params| {
                let id = text(p.value(0)?)?;
                t.parent("home", &[])?
                    .push_link(format!("Page {id}"), laravel::url::route(pages::page, id)?);
                Ok(())
            })
            .unwrap();
            b.for_("pages::page", |t, p| {
                let id = text(p.value(0)?)?;
                t.parent("home", &[])?
                    .push_link(format!("Page {id}"), laravel::url::route(pages::page, id)?);
                Ok(())
            })
            .unwrap();
        }
        "bound" => {
            home(b, "home");
            both!(b, "bound", |t: &mut Trail, p: &Params| {
                let id = text(p.value(0)?)?;
                t.parent("home", &[])?
                    .push_link(format!("Post {id}"), format!("/post/{id}"));
                Ok(())
            });
        }
        "hooks" => {
            b.before(|t: &mut Trail| {
                t.push("Before");
                Ok(())
            });
            home(b, "home");
            home(b, "pages::home");
            b.after(|t: &mut Trail| {
                let page = laravel::context::get_hidden::<u32>(PAGE_KEY).unwrap_or(1);
                if page > 1 {
                    t.push(format!("Page {page}"));
                }
                Ok(())
            });
        }
        "empty-root" => {
            b.before(|t: &mut Trail| {
                t.push("Before");
                Ok(())
            });
            both!(b, "home", |_: &mut Trail, _: &Params| Ok(()));
            b.after(|t: &mut Trail| {
                t.push("After");
                Ok(())
            });
        }
        "missing-parent" => both!(b, "child", |t: &mut Trail, _: &Params| {
            t.parent("nope", &[])?.push("Child");
            Ok(())
        }),
        "cycle" => {
            b.for_("a", |t: &mut Trail, _| {
                t.parent("b", &[])?.push("A");
                Ok(())
            })
            .unwrap();
            b.for_("b", |t, _| {
                t.parent("a", &[])?.push("B");
                Ok(())
            })
            .unwrap();
        }
        "deep" => {
            b.for_("level0", |t: &mut Trail, _| {
                t.push("Level 0");
                Ok(())
            })
            .unwrap();
            for level in 1..=40 {
                let parent = format!("level{}", level - 1);
                b.for_(&format!("level{level}"), move |t: &mut Trail, _: &Params| {
                    t.parent(&parent, &[])?.push(format!("Level {level}"));
                    Ok(())
                })
                .unwrap();
            }
        }
        "errors-404" => {
            home(b, "home");
            b.for_("errors.404", |t: &mut Trail, _| {
                t.parent("home", &[])?.push("Not Found");
                Ok(())
            })
            .unwrap();
        }
        "contact" => b
            .for_("contact", |t: &mut Trail, _| {
                t.push_link("Contact", "/contact");
                Ok(())
            })
            .unwrap(),
        "shared" => {
            b.for_("first", |t: &mut Trail, _| {
                t.push_link("First", "/first");
                Ok(())
            })
            .unwrap();
            b.for_("second", |t: &mut Trail, _| {
                t.push_link("Second", "/second");
                Ok(())
            })
            .unwrap();
        }
        other => panic!("unknown definition set {other}"),
    }
}

fn two_params(t: &mut Trail, p: &Params<'_>, label: &str) -> Result<(), Error> {
    t.push(format!("{label} {}, {}", text(p.value(0)?)?, text(p.value(1)?)?));
    Ok(())
}

/// A parameter as PHP interpolates it: text, and nothing for `null`.
fn text(value: &Value) -> Result<String, Error> {
    Ok(match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        value => value.to_string(),
    })
}

// --- Scripts: what the PHP case does ----------------------------------------------------------------------------

/// The handlers of the `route` group: what a route-bound handler does with the request.
pub fn handler_script(case: &Case) -> Script {
    let kind = case.text("handler").unwrap_or("render").to_owned();
    let view = case.text("view").unwrap_or_default().to_owned();
    let items = case.items();
    Arc::new(move |b: &Breadcrumbs, request: Option<&Request>| {
        publish_page(request);
        match kind.as_str() {
            "render" => rendered(b.render(None, &[])?),
            "view" => rendered(b.view(&view, None, &[])?),
            "view-list" => rendered(b.view(&view, Some("list"), &[json!(items)])?),
            "generate" => Ok(Value::String(laravel_json(&crumbs(b, None, &[])?))),
            "exists" => Ok(Value::String(laravel_json(&json!({ "exists": b.exists(None) })))),
            "exists-home" => Ok(Value::String(laravel_json(
                &json!({ "exists": b.exists(Some("home")) }),
            ))),
            "current" => {
                let current = b.current()?;
                let value = match &current {
                    Some(crumb) => serde_json::to_value(crumb).unwrap(),
                    None => Value::Null,
                };
                Ok(Value::String(laravel_json(&value)))
            }
            "current-title" => Ok(Value::String(
                b.current()?.map(|crumb| crumb.title).unwrap_or_default(),
            )),
            "override-set" => {
                b.set_current_route("home", &[]);
                rendered(b.render(None, &[])?)
            }
            "override-params" => {
                b.set_current_route("sample", &[json!(1), json!(2)]);
                rendered(b.render(None, &[])?)
            }
            "override-clear" => {
                b.set_current_route("home", &[]);
                b.clear_current_route();
                rendered(b.render(None, &[])?)
            }
            "override-discard" => {
                b.set_current_route("home", &[]);
                Ok(Value::String(laravel_json(&crumbs(
                    b,
                    None,
                    &[json!("ignored")],
                )?)))
            }
            other => panic!("unknown handler {other}"),
        }
    })
}

/// PHP's `after` hook reads `request('page')`; a definition does no I/O, so the handler publishes it.
fn publish_page(request: Option<&Request>) {
    if let Some(request) = request {
        let page = request
            .uri()
            .query()
            .and_then(|query| query.split('&').find_map(|pair| pair.strip_prefix("page=")))
            .and_then(|page| page.parse::<u32>().ok())
            .unwrap_or(1);
        laravel::context::add_hidden(PAGE_KEY, page);
    }
}

/// The cases that lean on `setCurrentRoute`: they run on a web request's probe route.
fn override_script(case: &Case) -> Script {
    let name = case.text("name").unwrap_or_default().to_owned();
    let params = case.list("params");
    let with = case.list("with");
    let then = case.text("then").unwrap_or("generate").to_owned();
    let view = case.text("view").unwrap_or_default().to_owned();
    Arc::new(move |b: &Breadcrumbs, request: Option<&Request>| {
        publish_page(request);
        b.set_current_route(&name, &params);
        match then.as_str() {
            "generate" => Ok(Value::String(laravel_json(&crumbs(b, None, &with)?))),
            "render" => rendered(b.render(None, &with)?),
            "current" => {
                let value = match &b.current()? {
                    Some(crumb) => serde_json::to_value(crumb).unwrap(),
                    None => Value::Null,
                };
                Ok(Value::String(value.to_string()))
            }
            "view" => rendered(laravel::view::view(&view, ())),
            other => panic!("unknown step {other}"),
        }
    })
}

/// PHP's `breadcrumbs.files` loads definitions from files; here they are code, as the port has it.
fn define_loaded_files(case: &Case, b: &Breadcrumbs) {
    let Some(files) = case.app_config("breadcrumbs.files") else {
        return;
    };
    let loads = |file: &str| match file.rsplit('/').next().unwrap_or(file) {
        "breadcrumbs.php" => {
            b.for_("single-file-test", |t: &mut Trail, _: &Params| {
                t.push("Loaded");
                Ok(())
            })
            .unwrap();
        }
        "one.php" => b
            .for_("multiple-file-test", |t: &mut Trail, _: &Params| {
                t.parent("multiple-file-test-parent", &[])?.push("Loaded");
                Ok(())
            })
            .unwrap(),
        "two.php" => b
            .for_("multiple-file-test-parent", |t: &mut Trail, _: &Params| {
                t.push("Parent");
                Ok(())
            })
            .unwrap(),
        _ => {}
    };
    match files {
        Value::String(file) => {
            loads(file);
        }
        Value::Array(list) => list.iter().filter_map(Value::as_str).for_each(loads),
        _ => {}
    }
}

/// The cases PHP runs outside a request.
pub fn scope_script(case: &Case) -> Script {
    let data = case.data.clone();
    let items = case.items();
    Arc::new(move |b: &Breadcrumbs, request: Option<&Request>| {
        publish_page(request);
        let text = |key: &str| data.get(key).and_then(Value::as_str);
        match text("fn").unwrap_or_default() {
            "generate" => crumbs(b, text("name"), &parameters(&data, &items)),
            "exists" => Ok(json!(b.exists(text("name")))),
            "render" => rendered(b.view(text("view").unwrap_or_default(), text("name"), &[json!(items)])?),
            "render-trail-object" => rendered(laravel::view::view(
                text("view").unwrap_or_default(),
                json!({ "breadcrumbs": data["trail"] }),
            )),
            "render-default" => rendered(b.render(text("name"), &list(&data, "params"))?),
            "set-current-route-clear" => {
                b.set_current_route(text("name").unwrap_or_default(), &list(&data, "params"));
                b.clear_current_route();
                crumbs(b, None, &list(&data, "with"))
            }
            "view" => rendered(laravel::view::view(text("view").unwrap_or_default(), ())),
            "exceptions" => match text("probe") {
                Some("duplicate") => {
                    b.for_("duplicate", |_: &mut Trail, _: &Params| Ok(()))?;
                    b.for_("duplicate", |_: &mut Trail, _: &Params| Ok(()))?;
                    Ok(Value::String("registered twice".to_owned()))
                }
                Some("render") => rendered(b.render(Some(text("name").unwrap_or("home")), &[])?),
                Some("base") => {
                    // PHP's four exceptions share `BaseException`; here they are variants of one
                    // enum. The message and the flag come from errors that calls produced.
                    let named = b.generate(Some("x"), &[]);
                    let bound = b.generate(None, &[]);
                    let flag = |result: &std::result::Result<Vec<Breadcrumb>, Error>| match result {
                        Err(Error::InvalidBreadcrumb { route_bound, .. }) => json!(route_bound),
                        other => panic!("expected InvalidBreadcrumb, got {other:?}"),
                    };
                    let message = match &named {
                        Err(error) => error.to_string(),
                        Ok(crumbs) => panic!("expected InvalidBreadcrumb, got {crumbs:?}"),
                    };
                    let class = |error: &Error| describe(error).0;
                    Ok(json!({
                        "duplicate": class(&Error::DuplicateBreadcrumb { name: "x".to_owned() })
                            == "DuplicateBreadcrumbException",
                        "invalid": class(&Error::InvalidBreadcrumb { name: "x".to_owned(), route_bound: false })
                            == "InvalidBreadcrumbException",
                        "unnamed-route": class(&Error::UnnamedRoute {
                            method: "GET".to_owned(),
                            uri: "/x".to_owned(),
                        }) == "UnnamedRouteException",
                        "view-not-set": class(&Error::ViewNotSet) == "ViewNotSetException",
                        "invalid-message": message,
                        "route-bound-flag": flag(&named) == json!(false) && flag(&bound) == json!(true),
                    }))
                }
                other => panic!("unknown probe {other:?}"),
            },
            "config" => match text("probe") {
                Some("defaults") => {
                    let config = BreadcrumbsConfig::current();
                    Ok(json!({
                        "view": config.view,
                        "unnamed-route-exception": config.unnamed_route_exception,
                        "missing-route-bound-breadcrumb-exception": config.missing_route_bound_breadcrumb_exception,
                        "invalid-named-breadcrumb-exception": config.invalid_named_breadcrumb_exception,
                    }))
                }
                Some("render") | Some("generate") | Some("exists") => match text("probe") {
                    Some("exists") => Ok(json!(b.exists(text("name")))),
                    Some("generate") => crumbs(b, None, &[]),
                    _ => rendered(b.render(Some(text("name").unwrap_or("home")), &[])?),
                },
                Some("runtime-view") => rendered(b.view(
                    text("view").unwrap_or_default(),
                    text("name").or(Some("home")),
                    &[],
                )?),
                other => panic!("unknown config probe {other:?}"),
            },
            "provider" => match text("probe") {
                Some("views") => Ok(json!(
                    VIEWS
                        .iter()
                        .map(|view| (
                            format!("breadcrumbs::{view}"),
                            Value::Bool(laravel::view::exists(&format!("breadcrumbs::{view}")))
                        ))
                        .collect::<serde_json::Map<String, Value>>()
                )),
                Some("alias") => {
                    // PHP registers through its `Breadcrumbs` alias; here through the registry.
                    b.for_("alias", |t: &mut Trail, _: &Params| {
                        t.push_link("Alias", "/alias");
                        Ok(())
                    })?;
                    rendered(b.render(Some("alias"), &[])?)
                }
                Some("render") => rendered(b.render(Some(text("name").unwrap_or("home")), &[])?),
                other => panic!("unknown provider probe {other:?}"),
            },
            other => panic!("unknown fn {other}"),
        }
    })
}

/// A case's parameters: `params`, or else its trail (`shape` or `items`) as PHP passes it.
fn parameters(data: &Value, items: &[Value]) -> Vec<Value> {
    match data.get("params") {
        Some(_) => list(data, "params"),
        None if data.get("shape").is_some() || data.get("items").is_some() => vec![json!(items)],
        None => Vec::new(),
    }
}

fn list(data: &Value, key: &str) -> Vec<Value> {
    data.get(key)
        .cloned()
        .map(|value| match value {
            Value::Array(values) => values,
            value => vec![value],
        })
        .unwrap_or_default()
}

/// The views PHP's package ships.
pub const VIEWS: [&str; 8] = [
    "bootstrap4",
    "bootstrap5",
    "bulma",
    "foundation6",
    "json-ld",
    "materialize",
    "tailwind",
    "uikit",
];
