#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]
//! The PHP oracle's cases outside a request: collections, the bundled views, exceptions and the
//! provider. Each case names a fixture in `conformance/fixtures/`.

mod common;

use common::*;
use oxblade_breadcrumbs::Error;
use serde_json::{Value, json};
use std::sync::Arc;

const GENERATED: &[&str] = &[
    "basic-about",
    "basic-post",
    "no-url",
    "custom-data",
    "data-title-url-overwritten",
    "data-numeric-keys-kept",
    "hooks-page-one",
    "repeated-push",
    "recursive-call",
    "recursive-call-root",
    "chained-calls",
    "two-params",
    "current-flag",
    "extra-params-ignored",
    "empty-definition",
    "hooks-around-empty-root",
];

async fn check(group: &str, ids: &[&str]) {
    for id in ids {
        let result = run(&case(group, id)).await;
        assert_matches(id, &result);
    }
}

#[tokio::test]
async fn generate_named_trails_match_php() {
    check("generate", GENERATED).await;
}

/// PHP's `(object) array_merge($data, ['title' => .., 'url' => ..])` keeps the place of a data
/// key named `title` or `url`. A fixture compares fields whatever their order, so the order of
/// every generated breadcrumb is compared here.
#[tokio::test]
async fn breadcrumb_objects_keep_php_s_field_order() {
    for id in GENERATED {
        let result = run(&case("generate", id)).await;
        if let Ok(Value::Array(crumbs)) = &result {
            let php = expected(id)["out"].as_array().unwrap();
            for (ours, php) in crumbs.iter().zip(php) {
                assert_eq!(fields(ours), fields(php), "{id}");
            }
        }
    }
}

fn fields(crumb: &Value) -> Vec<&str> {
    crumb
        .as_object()
        .map(|object| object.keys().map(String::as_str).collect())
        .unwrap_or_default()
}
#[tokio::test]
async fn a_missing_name_fails_or_returns_nothing_by_the_switch() {
    check(
        "generate",
        &[
            "missing-named",
            "missing-named-disabled",
            "missing-parent",
            "missing-parent-disabled",
            "hooks-before-missing-root",
            "hooks-before-missing-root-disabled",
        ],
    )
    .await;
}

#[tokio::test]
async fn exists_matches_php() {
    check(
        "generate",
        &[
            "exists-named",
            "exists-missing",
            "exists-null-without-route",
            "exists-null-finds-404",
        ],
    )
    .await;
}

#[tokio::test]
async fn current_is_the_last_breadcrumb_not_marked_current_false() {
    check(
        "generate",
        &[
            "current-ignores-flag",
            "current-last-wins",
            "current-null-flag",
            "current-zero-flag",
            "current-string-zero-flag",
            "current-false-flag",
            "current-empty",
        ],
    )
    .await;
}

#[tokio::test]
async fn set_current_route_overrides_the_route_for_the_request() {
    check(
        "generate",
        &[
            "set-current-route",
            "set-current-route-params-discarded",
            "set-current-route-render",
            "set-current-route-clear",
        ],
    )
    .await;
}

#[tokio::test]
async fn blade_views_print_the_trail_unescaped() {
    check(
        "generate",
        &[
            "render-default-home",
            "page-in-blade",
            "section-in-blade",
            "loop-over-generate",
        ],
    )
    .await;
}

#[tokio::test]
async fn the_bundled_views_match_php_byte_for_byte() {
    for case in cases("render") {
        let id = case.id.as_str();
        if !id.starts_with("json-ld-") {
            assert_matches(id, &run(&case).await);
        }
    }
}

#[tokio::test]
async fn json_ld_matches_php() {
    for case in cases("render") {
        let id = case.id.as_str();
        if id.starts_with("json-ld-") && id != "json-ld-escape" {
            assert_matches(id, &run(&case).await);
        }
    }
}

#[tokio::test]
async fn the_exceptions_match_php() {
    check(
        "exceptions",
        &[
            "duplicate",
            "base-and-messages",
            "invalid-named",
            "invalid-named-disabled",
        ],
    )
    .await;
}

#[tokio::test]
async fn view_not_set_is_thrown_for_an_empty_or_falsy_view() {
    for id in ["view-not-set", "view-not-set-zero"] {
        let result = run(&case("exceptions", id)).await;
        assert!(matches!(result, Err(Error::ViewNotSet)), "{id}");
    }
    assert_eq!(
        Error::ViewNotSet.to_string(),
        "Breadcrumbs view not specified (set the breadcrumbs view)"
    );
}

#[tokio::test]
async fn the_provider_registers_views_the_handle_and_the_override() {
    check(
        "provider",
        &["views-exist", "other-package", "application-view-override"],
    )
    .await;
}

#[tokio::test]
async fn a_view_chosen_per_call_replaces_the_runtime_config_change() {
    check("config", &["runtime-view", "files-single", "files-multiple"]).await;
}

// --- Deliberate differences -------------------------------------------------------------------------------------

#[tokio::test]
async fn a_deep_parent_chain_stops_at_the_depth_limit() {
    let result = run(&case("generate", "deep-chain-40")).await;
    assert!(
        matches!(&result, Err(Error::RecursionLimit { name }) if name == "level7"),
        "{result:?}"
    );

    let case = case("generate", "chained-calls");
    let world = world(&case, Arc::new(|_, _| Ok(Value::Null)), false);
    define("cycle", &world.breadcrumbs);
    world.app.boot().await.unwrap();
    let breadcrumbs = world.breadcrumbs.clone();
    let result = world
        .app
        .scope(async move || breadcrumbs.generate(Some("a"), &[]))
        .await;
    assert!(
        matches!(&result, Err(Error::RecursionLimit { .. })),
        "a cycle ends in an error, not a stack overflow: {result:?}"
    );
}

#[tokio::test]
async fn json_ld_escapes_angle_brackets() {
    let result = run(&case("render", "json-ld-escape")).await;
    let Value::String(ours) = result.unwrap() else {
        panic!("json-ld-escape renders a string");
    };
    let php = expected("json-ld-escape")["out"].as_str().unwrap();
    fn document(html: &str) -> &str {
        html.strip_prefix("<script type=\"application/ld+json\">")
            .and_then(|rest| rest.strip_suffix("</script>\n"))
            .unwrap()
    }
    let hardened = document(php).replace('<', "\\u003C").replace('>', "\\u003E");
    assert_eq!(document(&ours), hardened);
    assert!(document(php).contains("<!--") && document(php).contains("<b>"));
    assert!(!document(&ours).contains('<'));
}

#[tokio::test]
async fn a_template_helper_cannot_recurse_through_views() {
    let case = custom(json!({
        "id": "nested",
        "app": {"config": {"breadcrumbs.missing-route-bound-breadcrumb-exception": false}}
    }));
    let world = world(&case, Arc::new(|_, _| Ok(Value::Null)), false);
    world.app.boot().await.unwrap();
    std::fs::write(
        world.views().join("again.blade.html"),
        "[{{ breadcrumbs::view('again') }}]",
    )
    .unwrap();
    let breadcrumbs = world.breadcrumbs.clone();
    let error = world
        .app
        .scope(async move || breadcrumbs.view("again", None, &[])?.render())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("more than 8 levels deep"), "{error}");
}
