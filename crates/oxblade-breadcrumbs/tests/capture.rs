#![allow(dead_code, missing_docs, clippy::unwrap_used, clippy::expect_used)]
//! What the middleware keeps of a request, and what stays with it. The framework copies hidden
//! context values into the payloads of the jobs a request dispatches.

use std::sync::OnceLock;

use laravel::{
    Application,
    container::Inject,
    foundation::ServiceProvider,
    http::{IntoResponse, Json, Request, Response, middleware},
    testing::MakesHttpRequests,
};
use oxblade_breadcrumbs::{
    Breadcrumbs, BreadcrumbsServiceProvider, Error, Params, Trail, capture_current_route,
};
use oxblade_laravel::{BladeEngine, BladeServiceProvider};
use serde_json::{Value, json};

/// The hidden keys the package stores under.
const ROUTE: &str = "oxblade-breadcrumbs.route";
const OVERRIDE: &str = "oxblade-breadcrumbs.override";

/// The application, for the handler that runs work the way `dispatch_sync` runs a job.
static INLINE_APP: OnceLock<Application> = OnceLock::new();

struct Definitions;

impl ServiceProvider for Definitions {
    async fn boot(&self, app: &laravel::container::Container) -> laravel::Result<()> {
        let breadcrumbs = app.resolve::<Breadcrumbs>().await?;
        breadcrumbs.for_("page", |trail: &mut Trail, _: &Params| {
            trail.push("Page");
            Ok(())
        })?;
        // Bound to the handler of `/posts/{post}`, `capture::pages::post`.
        breadcrumbs.for_("pages::post", |trail: &mut Trail, _: &Params| {
            trail.push("Page");
            Ok(())
        })?;
        Ok(())
    }
}

mod pages {
    use super::*;

    /// A route no definition is bound to.
    pub async fn plain(breadcrumbs: Inject<Breadcrumbs>, _: Request) -> Json<Value> {
        Json(dump(&breadcrumbs))
    }

    /// A route the definition `pages::post` is bound to.
    pub async fn post(breadcrumbs: Inject<Breadcrumbs>, _: Request) -> Json<Value> {
        Json(dump(&breadcrumbs))
    }

    /// A route that captures itself by hand.
    pub async fn by_hand(breadcrumbs: Inject<Breadcrumbs>, request: Request) -> Json<Value> {
        capture_current_route(&request);
        Json(dump(&breadcrumbs))
    }

    /// A route whose handler fails.
    pub async fn boom(_: Request) -> laravel::Result<&'static str> {
        Err(laravel::Error::new(500, std::io::Error::other("boom")))
    }

    /// A route that registers its definition while the request runs.
    pub async fn late(breadcrumbs: Inject<Breadcrumbs>, _: Request) -> Json<Value> {
        breadcrumbs
            .for_("pages::late", |trail: &mut Trail, params: &Params| {
                trail.push(params.string(0)?);
                Ok(())
            })
            .unwrap();
        Json(json!({
            "route": laravel::context::get_hidden::<Value>(ROUTE),
            "exists": breadcrumbs.exists(None),
            "titles": breadcrumbs
                .generate(None, &[])
                .unwrap()
                .into_iter()
                .map(|crumb| crumb.title)
                .collect::<Vec<_>>(),
        }))
    }

    /// A route that runs work as `dispatch_sync` runs a job: under the application's context,
    /// outside any request, on the request's own task.
    pub async fn inline(breadcrumbs: Inject<Breadcrumbs>, _: Request) -> Json<Value> {
        let app = INLINE_APP.get().expect("the application").clone();
        let breadcrumbs = Clone::clone(&*breadcrumbs);
        Json(app.scope(async move || dump(&breadcrumbs)).await)
    }
}

/// What the request keeps, and the `@id` JSON-LD gives a breadcrumb without a URL.
fn dump(breadcrumbs: &Breadcrumbs) -> Value {
    let document = breadcrumbs
        .view("breadcrumbs::json-ld", Some("page"), &[])
        .and_then(|view| view.render().map_err(Error::from))
        .map(|html| html.into_string());
    let at_id = match document {
        Ok(html) => {
            let json = html
                .strip_prefix("<script type=\"application/ld+json\">")
                .and_then(|rest| rest.strip_suffix("</script>\n"))
                .unwrap_or(&html);
            serde_json::from_str::<Value>(json).unwrap()["itemListElement"][0]["item"]["@id"].clone()
        }
        Err(error) => json!(format!("error: {error}")),
    };
    json!({
        "route": laravel::context::get_hidden::<Value>(ROUTE),
        "override": laravel::context::get_hidden::<Value>(OVERRIDE),
        "@id": at_id,
    })
}

/// Stands where a handler would be for a route that has none, a redirect.
#[middleware]
async fn answer_on_redirect(request: Request, next: laravel::http::Next) -> Response {
    if request.path() != "/old" {
        return next.run(request).await;
    }
    match laravel::resolve::<Breadcrumbs>().await {
        Ok(breadcrumbs) => Json(dump(&breadcrumbs)).into_response(),
        Err(_) => next.run(request).await,
    }
}

fn app() -> (Application, tempfile::TempDir) {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("resources/views")).unwrap();
    let app = Application::configure()
        .for_testing(root.path())
        .with_config(|config, _| config.app.url = "http://localhost".to_owned())
        .with_providers(|providers| {
            providers
                .add(BreadcrumbsServiceProvider::new())
                .add(Definitions)
                .add(BladeServiceProvider::new(|_| BladeEngine::new()));
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(answer_on_redirect);
            });
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/plain/{id}", pages::plain);
                route.get("/posts/{post}", pages::post);
                route.get("/by-hand/{id}", pages::by_hand);
                route.redirect("/old", "/new");
                route.get("/late/{id}", pages::late);
                route.get("/inline/{id}", pages::inline);
            });
        })
        .create();
    (app, root)
}

async fn get(app: &Application, uri: &str) -> Value {
    let body = app.get(uri).await.text();
    serde_json::from_str(&body).unwrap_or_else(|error| panic!("{body}: {error}"))
}

#[tokio::test]
async fn the_middleware_keeps_only_what_a_route_bound_call_needs() {
    let (app, _root) = app();
    app.boot().await.unwrap();
    let prefix = module_path!();

    // No definition is bound to this handler: only its path, to report a missing one.
    let plain = get(&app, "/plain/7?q=1").await;
    assert_eq!(
        plain["route"],
        json!({ "Handler": { "handler": format!("{prefix}::pages::plain") } })
    );
    // A definition is bound: the route's parameters come with the path. Never the URL.
    let post = get(&app, "/posts/7?q=2").await;
    assert_eq!(
        post["route"],
        json!({ "Bound": { "handler": format!("{prefix}::pages::post"), "params": ["7"] } })
    );
    // A route without a handler: the method and the pattern are for PHP's message.
    let redirect = get(&app, "/old").await;
    assert_eq!(
        redirect["route"],
        json!({ "Unnamed": { "method": "GET", "uri": "/old" } })
    );
    for kept in [&plain, &post, &redirect] {
        assert!(kept["override"].is_null(), "{kept}");
    }
}

#[tokio::test]
async fn the_requests_url_reaches_json_ld_without_being_stored() {
    let (app, _root) = app();
    app.boot().await.unwrap();
    // PHP's `Request::fullUrl()`, for a named call too, query string included.
    assert_eq!(
        get(&app, "/plain/7?q=1").await["@id"],
        json!("http://localhost/plain/7?q=1")
    );
    assert_eq!(
        get(&app, "/posts/7?q=2").await["@id"],
        json!("http://localhost/posts/7?q=2")
    );
    assert_eq!(get(&app, "/old").await["@id"], json!("http://localhost/old"));
}

/// The middleware keeps a route's parameters only when a definition is bound to the handler by
/// then. A definition registered while the request runs, which PHP's `Breadcrumbs::for` allows,
/// still gets them: they come from the live request.
#[tokio::test]
async fn a_definition_registered_during_the_request_gets_the_routes_parameters() {
    let (app, _root) = app();
    app.boot().await.unwrap();
    let late = get(&app, "/late/7?q=7").await;
    // The middleware ran before the definition existed, so it kept the handler's path only.
    assert_eq!(
        late,
        json!({
            "route": { "Handler": { "handler": format!("{}::pages::late", module_path!()) } },
            "exists": true,
            "titles": ["7"],
        })
    );
}

/// A job the request runs inline, as `dispatch_sync` does, runs under the application's context
/// on the request's own task, where the request's URL is still reachable. The job is not the
/// request, so JSON-LD must not take the URL from there.
#[tokio::test]
async fn a_job_run_inside_the_request_does_not_see_its_url() {
    let (app, _root) = app();
    INLINE_APP.set(app.clone()).unwrap();
    app.boot().await.unwrap();
    let inline = get(&app, "/inline/7?q=8").await;
    assert_eq!(
        inline,
        json!({ "route": null, "override": null, "@id": "http://localhost" })
    );
}

#[tokio::test]
async fn capturing_by_hand_keeps_everything_in_the_hidden_context() {
    let (app, _root) = app();
    app.boot().await.unwrap();
    let by_hand = get(&app, "/by-hand/7?q=3").await;
    assert_eq!(
        by_hand["route"],
        json!({ "Captured": {
            "handler": format!("{}::pages::by_hand", module_path!()),
            "method": "GET",
            "uri": "/by-hand/{id}",
            "params": ["7"],
            "full_url": "http://localhost/by-hand/7?q=3",
        } })
    );
    assert_eq!(by_hand["@id"], json!("http://localhost/by-hand/7?q=3"));
}

#[tokio::test]
async fn an_override_is_set_in_a_web_request_only() {
    let (app, _root) = app();
    app.boot().await.unwrap();
    // A command, a job or a test: nothing is stored, and a call without a name stays unbound.
    let (exists, stored, error) = app
        .scope(async || {
            let breadcrumbs = laravel::resolve::<Breadcrumbs>().await.unwrap();
            breadcrumbs.set_current_route("page", &[]);
            (
                breadcrumbs.exists(None),
                laravel::context::get_hidden::<Value>(OVERRIDE),
                breadcrumbs
                    .generate(None, &[])
                    .err()
                    .map(|error| error.to_string()),
            )
        })
        .await;
    assert!(!exists);
    assert!(stored.is_none());
    assert_eq!(
        error,
        Some("Breadcrumb not found with name \"errors.404\"".to_owned())
    );
}

/// An error page the framework renders for a route in the `web` group still has the request's
/// URL. A 404 page has none: no route ran the middleware, so JSON-LD names the origin there,
/// where PHP names the missing page.
#[tokio::test]
async fn the_requests_url_reaches_an_error_page_but_not_a_404_page() {
    let root = tempfile::tempdir().unwrap();
    let errors = root.path().join("resources/views/errors");
    std::fs::create_dir_all(&errors).unwrap();
    for status in ["404", "500"] {
        std::fs::write(
            errors.join(format!("{status}.blade.html")),
            "<p>{{ breadcrumbs::json_ld(breadcrumbs::generate('page')) }}</p>\n",
        )
        .unwrap();
    }
    let app = Application::configure()
        .for_testing(root.path())
        .with_config(|config, _| {
            config.app.url = "http://localhost".to_owned();
            config.app.debug = false;
        })
        .with_providers(|providers| {
            providers
                .add(BreadcrumbsServiceProvider::new())
                .add(Definitions)
                .add(BladeServiceProvider::new(|_| BladeEngine::new()));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/boom/{id}", pages::boom);
            });
        })
        .create();
    app.boot().await.unwrap();

    let response = app.get("/boom/7?q=4").await;
    assert_eq!(response.status().as_u16(), 500);
    assert!(
        response
            .text()
            .contains(r#""@id":"http:\/\/localhost\/boom\/7?q=4""#),
        "{}",
        response.text()
    );
    let response = app.get("/nowhere?q=5").await;
    assert_eq!(response.status().as_u16(), 404);
    assert!(
        response.text().contains(r#""@id":"http:\/\/localhost""#),
        "{}",
        response.text()
    );
}
