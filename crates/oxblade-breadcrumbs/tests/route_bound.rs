#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]
//! The PHP oracle's route-bound cases: requests through the middleware that captures the route.

mod common;

use common::*;
use laravel::view::view;
use oxblade_breadcrumbs::{Breadcrumbs, Error, capture_current_route};
use serde_json::Value;
use std::sync::Arc;

async fn check(ids: &[&str]) {
    for id in ids {
        let result = run(&case("route", id)).await;
        assert_matches(id, &result);
    }
}

#[tokio::test]
async fn a_route_bound_call_renders_the_current_route() {
    check(&[
        "route-render",
        "route-render-42",
        "route-generate",
        "route-view-custom",
        "route-named-tailwind",
        "route-json-ld-full-url",
        "route-json-ld-mixed",
        "route-json-ld-root-query",
    ])
    .await;
}

#[tokio::test]
async fn exists_reads_the_current_route() {
    check(&[
        "route-exists-yes",
        "route-exists-no",
        "route-exists-unnamed",
        "route-exists-named",
        "route-exists-named-missing",
    ])
    .await;
}

#[tokio::test]
async fn a_missing_definition_fails_or_renders_nothing_by_the_switch() {
    check(&[
        "route-missing-disabled",
        "route-missing-parent",
        "route-missing-parent-disabled",
        "route-named-invalid-off",
    ])
    .await;

    // PHP names the route: `Breadcrumb not found with name "page"`. A route here is its
    // handler, so the error names that.
    let result = run(&case("route", "route-missing-exception")).await;
    let Err(error) = &result else {
        panic!("{result:?}");
    };
    assert!(matches!(
        error,
        Error::InvalidBreadcrumb {
            route_bound: true,
            ..
        }
    ));
    assert_eq!(
        error.to_string(),
        format!(
            "Breadcrumb not found with name \"{}::common::pages::page\"",
            module_path!()
        )
    );
}

#[tokio::test]
async fn a_route_without_a_name_follows_its_switch() {
    check(&[
        "route-unnamed",
        "route-unnamed-home",
        "route-unnamed-disabled",
        "route-missing-unnamed-both-off",
    ])
    .await;
}

/// PHP names the route's first method in its message, so a `HEAD` request to a `GET` route reads
/// `GET`. The route's methods are not exposed here: the port stores `GET` for a `HEAD` request.
#[tokio::test]
async fn a_head_request_is_reported_like_a_get_one() {
    assert_matches(
        "route-unnamed-head",
        &run(&case("route", "route-unnamed-head")).await,
    );
}

#[tokio::test]
async fn the_route_parameters_reach_the_definition() {
    // `route-bound-explicit` and `route-bound-implicit` get the route's string parameter where
    // PHP gets the bound model; for these trails the output is the same.
    check(&[
        "route-params-two",
        "route-optional-both",
        "route-optional-one",
        "route-optional-none",
        "route-domain",
        "route-bound-explicit",
        "route-bound-implicit",
    ])
    .await;
}

#[tokio::test]
async fn hooks_the_current_breadcrumb_and_the_override() {
    check(&[
        "route-hooks-page-two",
        "route-hooks-page-one",
        "route-current-title",
        "route-current-object",
        "route-current-null",
        "route-override-set",
        "route-override-params",
        "route-override-clear",
        "route-override-discard",
    ])
    .await;
}

#[tokio::test]
async fn a_request_that_matched_no_route_renders_the_404_trail() {
    let case = case("route", "route-404-page");
    let world = world(&case, Arc::new(|_, _| Ok(Value::Null)), false);
    define("errors-404", &world.breadcrumbs);
    world.app.boot().await.unwrap();
    let html = world
        .app
        .scope(async || view("errors.404", ()).render())
        .await
        .unwrap();
    assert_eq!(
        html.into_string(),
        expected("route-404-page")["out"]["body"].as_str().unwrap()
    );
}

// --- Deliberate differences -------------------------------------------------------------------------------------

/// PHP's fallback route has no name, and the two routes that share a handler have two names and
/// two trails. Here all three are named by their handler, which has no definition.
#[tokio::test]
async fn a_fallback_and_a_shared_handler_are_named_by_the_handler() {
    assert_eq!(
        expected("route-fallback")["exception"]["class"],
        format!("{NAMESPACE}UnnamedRouteException")
    );
    assert_eq!(expected("route-shared-handler-first")["out"]["status"], 200);
    assert_eq!(expected("route-shared-handler-second")["out"]["status"], 200);

    for id in [
        "route-fallback",
        "route-shared-handler-first",
        "route-shared-handler-second",
    ] {
        let result = run(&case("route", id)).await;
        let Err(Error::InvalidBreadcrumb {
            name,
            route_bound: true,
        }) = &result
        else {
            panic!("{id}: {result:?}");
        };
        assert!(
            name.ends_with("pages::fallback") || name.ends_with("pages::shared"),
            "{id}: {name}"
        );
    }
}

#[tokio::test]
async fn a_route_outside_the_middleware_group_fails_with_a_hint() {
    let case = case("route", "route-render");
    let world = world_outside_groups(&case, handler_script(&case));
    define("page", &world.breadcrumbs);
    world.app.boot().await.unwrap();
    let error = get(&world, "/page/1").await.unwrap_err();
    let Error::RouteNotCaptured { handler } = &error else {
        panic!("{error:?}");
    };
    assert!(handler.ends_with("pages::page"), "{handler}");
    assert_eq!(
        error.to_string(),
        format!(
            "The current route ({handler}) was not captured; add ShareCurrentRoute to its middleware group"
        )
    );

    drop(world);
    // Capturing by hand makes the same route work.
    let world = world_outside_groups(
        &case,
        Arc::new(|b: &Breadcrumbs, request: Option<&laravel::http::Request>| {
            capture_current_route(request.unwrap());
            rendered(b.render(None, &[])?)
        }),
    );
    define("page", &world.breadcrumbs);
    world.app.boot().await.unwrap();
    let result = get(&world, "/page/1").await;
    assert_matches("route-render", &result);
    let _: Value = result.unwrap();
}

#[tokio::test]
async fn json_ld_without_route_capture_uses_the_app_origin() {
    let id = "route-json-ld-without-capture";
    let case = case("route", id);
    let world = world_outside_groups(&case, handler_script(&case));
    define("list", &world.breadcrumbs);
    world.app.boot().await.unwrap();

    let mut php = expected(id)["out"].clone();
    let php_body = php["body"].as_str().unwrap();
    let request_url = r"http:\/\/localhost\/page\/1?source=oracle";
    assert!(php_body.contains(request_url), "{php_body}");
    php["body"] = Value::String(php_body.replace(request_url, r"http:\/\/localhost"));
    assert_eq!(get(&world, "/page/1?source=oracle").await.unwrap(), php);
}

/// PHP looks up what `setCurrentRoute` gave as it is. The module suffixes that name a handler
/// apply to a route's handler only.
#[tokio::test]
async fn an_override_names_its_trail_exactly() {
    let id = "set-current-route-unregistered-with-suffix";
    assert_matches(id, &run(&case("generate", id)).await);

    let case = custom(serde_json::json!({ "id": "override-exact" }));
    let world = world(
        &case,
        Arc::new(|b: &Breadcrumbs, _: Option<&laravel::http::Request>| {
            b.set_current_route("unregistered::home", &[]);
            let missing = b.generate(None, &[]).err().map(|error| error.to_string());
            let exists = b.exists(None);
            b.set_current_route("home", &[]);
            let found = b.exists(None);
            let crumbs = crumbs(b, None, &[])?;
            Ok(serde_json::json!({ "missing": missing, "exists": exists, "found": found, "crumbs": crumbs }))
        }),
        true,
    );
    define("home", &world.breadcrumbs);
    world.app.boot().await.unwrap();
    let body = get(&world, "/__probe").await.unwrap();
    let result: Value = serde_json::from_str(body["body"].as_str().unwrap()).unwrap();
    assert_eq!(
        result["missing"],
        serde_json::json!("Breadcrumb not found with name \"unregistered::home\"")
    );
    assert_eq!(result["exists"], serde_json::json!(false));
    assert_eq!(result["found"], serde_json::json!(true));
    assert!(!result["crumbs"].as_array().unwrap().is_empty());
}

/// `probe` on its own is for calls that name their trail: it never binds to a handler. The
/// handler is bound by `pages::probe`, a name that keeps a `::` of its own.
#[tokio::test]
async fn a_bare_name_is_never_bound_to_a_route() {
    for (name, bound) in [("probe", false), ("pages::probe", true)] {
        let case = custom(serde_json::json!({
            "id": "bare-name",
            "app": {"config": {"breadcrumbs.missing-route-bound-breadcrumb-exception": false}}
        }));
        let world = world(
            &case,
            Arc::new(|b: &Breadcrumbs, _: Option<&laravel::http::Request>| {
                Ok(serde_json::json!(b.generate(None, &[])?.len()))
            }),
            true,
        );
        world
            .breadcrumbs
            .for_(
                name,
                |trail: &mut oxblade_breadcrumbs::Trail, _: &oxblade_breadcrumbs::Params| {
                    trail.push("Bound");
                    Ok(())
                },
            )
            .unwrap();
        world.app.boot().await.unwrap();
        let body = get(&world, "/__probe").await.unwrap();
        assert_eq!(
            body["body"].as_str().unwrap(),
            if bound { "1" } else { "0" },
            "{name}"
        );
    }
}
