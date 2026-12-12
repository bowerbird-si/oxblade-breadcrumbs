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
async fn the_provider_registers_the_defaults() {
    // The harness of the other provider cases sets the configuration itself, so this
    // application has the provider and nothing else that would.
    let root = tempfile::tempdir().unwrap();
    let app = laravel::Application::configure()
        .for_testing(root.path())
        .with_providers(|providers| {
            providers.add(oxblade_breadcrumbs::BreadcrumbsServiceProvider::new());
        })
        .create();
    app.boot().await.unwrap();
    let config = app
        .scope(async || {
            laravel::config()
                .get::<oxblade_breadcrumbs::BreadcrumbsConfig>()
                .cloned()
        })
        .await;
    let config = config.expect("the provider sets the configuration");
    let php = expected("defaults")["out"].clone();
    assert_eq!(php["view"], config.view);
    assert_eq!(php["unnamed-route-exception"], config.unnamed_route_exception);
    assert_eq!(
        php["missing-route-bound-breadcrumb-exception"],
        config.missing_route_bound_breadcrumb_exception
    );
    assert_eq!(
        php["invalid-named-breadcrumb-exception"],
        config.invalid_named_breadcrumb_exception
    );
    assert_eq!(config, oxblade_breadcrumbs::BreadcrumbsConfig::default());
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
    std::fs::write(
        world.views().join("again.blade.html"),
        "[{{ breadcrumbs::view('again') }}]",
    )
    .unwrap();
    // `chain9` is plain text; every other `chainN` renders `chain(N+1)` through a helper.
    for depth in 0..9 {
        std::fs::write(
            world.views().join(format!("chain{depth}.blade.html")),
            format!("[{{{{ breadcrumbs::view('chain{}', 'home') }}}}]", depth + 1),
        )
        .unwrap();
    }
    std::fs::write(world.views().join("chain9.blade.html"), "[9]").unwrap();
    define("home", &world.breadcrumbs);
    world.app.boot().await.unwrap();
    let breadcrumbs = world.breadcrumbs.clone();
    let (rejections, eight, nine, plain) = world
        .app
        .scope(async move || {
            let render = |name: &str| {
                breadcrumbs
                    .view(name, Some("home"), &[])
                    .and_then(|view| view.render().map_err(Error::from))
            };
            let mut rejections = Vec::new();
            for _ in 0..8 {
                rejections.push(render("again").err());
            }
            let text = |result: Result<laravel::view::Html, Error>| result.map(|html| html.into_string());
            (
                rejections,
                text(render("chain1")),
                text(render("chain0")),
                text(render("breadcrumbs::bootstrap5")),
            )
        })
        .await;
    let limit = "more than 8 levels deep";
    assert!(
        rejections.iter().all(|error| error
            .as_ref()
            .is_some_and(|error| error.to_string().contains(limit))),
        "{rejections:?}"
    );
    // A rejected render costs nothing: eight levels still fit, and the ninth still fails.
    assert_eq!(eight.unwrap(), "[[[[[[[[[9]]]]]]]]]");
    let error = nine.unwrap_err();
    assert!(error.to_string().contains(limit), "{error:?}");
    let plain = plain.unwrap();
    assert!(plain.contains("Home"), "{plain}");
}

#[tokio::test]
async fn the_json_ld_helper_reads_a_loose_trail_like_the_php_view() {
    // PHP's view reads `$breadcrumb->title` and `->image` with `??`, takes `Request::fullUrl()`
    // for a URL PHP finds false, and `foreach` gives nothing for what is not a list. The helper
    // reads a trail the same way instead of failing the page.
    let world = world(
        &custom(json!({ "id": "loose" })),
        Arc::new(|_, _| Ok(Value::Null)),
        false,
    );
    std::fs::write(
        world.views().join("loose.blade.html"),
        "[{{ breadcrumbs::json_ld(nothing) }}][{{ breadcrumbs::json_ld(items) }}]\n",
    )
    .unwrap();
    world.app.boot().await.unwrap();
    let html = world
        .app
        .scope(async || {
            let items = json!([
                { "title": "Home", "url": "/" },
                7,
                { "url": "0", "image": "a.png" },
                { "url": 5 },
            ]);
            laravel::view::view("loose", json!({ "nothing": "text", "items": items })).render()
        })
        .await
        .unwrap();
    let head = r#"{"@context":"https:\/\/schema.org","@type":"BreadcrumbList","itemListElement":"#;
    let items = r#"[{"@type":"ListItem","position":1,"item":{"@id":"\/","name":"Home","image":null}},{"@type":"ListItem","position":2,"item":{"@id":"http:\/\/localhost","name":null,"image":null}},{"@type":"ListItem","position":3,"item":{"@id":"http:\/\/localhost","name":null,"image":"a.png"}},{"@type":"ListItem","position":4,"item":{"@id":5,"name":null,"image":null}}]"#;
    assert_eq!(
        html.as_str(),
        format!("[{head}[]{close}][{head}{items}{close}]\n", close = "}")
    );
}

#[tokio::test]
async fn json_ld_object_positions_follow_the_php_view() {
    let id = "json-ld-object-trail";
    assert_matches(id, &run(&case("render", id)).await);
}

// --- Every fixture ------------------------------------------------------------------------------------------------

/// The cases PHP runs to show what it binds, loads or publishes. The port has nothing to run for
/// them; each has its own test below.
const NO_COUNTERPART: &[&str] = &[
    "generator-binding-default",
    "generator-binding-custom",
    "deferred-loading",
    "publish",
];

/// The cases whose result differs from PHP's on purpose. Each has its own test below.
const DIFFERS: &[&str] = &[
    "route-json-ld-without-capture",
    "deep-chain-40",
    "json-ld-escape",
    "route-missing-exception",
    "route-fallback",
    "route-shared-handler-first",
    "route-shared-handler-second",
    "route-view-named",
    "defaults",
    "generator-class",
    "manager-class",
    "files-default",
    "child-provider",
];

/// The groups of the oracle, and so of the fixtures.
const GROUPS: [&str; 6] = ["generate", "render", "route", "exceptions", "config", "provider"];

/// How a result differs from its fixture, or `None` when it does not.
fn mismatch(id: &str, result: &Result<Value, Error>) -> Option<String> {
    let expected = expected(id);
    let exception = &expected["exception"];
    match result {
        Err(error) if !exception.is_null() => {
            let same = matches!(
                error,
                Error::DuplicateBreadcrumb { .. }
                    | Error::InvalidBreadcrumb { .. }
                    | Error::UnnamedRoute { .. }
                    | Error::ViewNotSet
            ) && {
                let (class, message) = describe(error);
                format!("{NAMESPACE}{class}") == exception["class"].as_str().unwrap()
                    && (matches!(error, Error::ViewNotSet)
                        || message == exception["message"].as_str().unwrap())
            };
            (!same).then(|| format!("{id}: PHP threw {}; the port threw {error}", exception["message"]))
        }
        Ok(value) => (!exception.is_null() || value != &expected["out"]).then(|| {
            format!(
                "{id}: PHP produced {} {exception}; the port produced {value}",
                expected["out"]
            )
        }),
        Err(error) => Some(format!(
            "{id}: PHP produced {} {exception}; the port failed with {error}",
            expected["out"]
        )),
    }
}

/// Every other fixture PHP generated is the port's result too: the same output, or the same
/// exception. The message is PHP's as well, except for `ViewNotSet`, whose message is a
/// documented difference (`exception.view-not-set-message` in `parity.toml`).
#[tokio::test]
async fn every_other_fixture_matches_php() {
    let mut compared = 0;
    let mut by_class_alone = 0;
    let mut mismatches = Vec::new();
    for group in GROUPS {
        for case in cases(group) {
            if NO_COUNTERPART.contains(&case.id.as_str()) || DIFFERS.contains(&case.id.as_str()) {
                continue;
            }
            let result = run(&case).await;
            by_class_alone += usize::from(matches!(result, Err(Error::ViewNotSet)));
            mismatches.extend(mismatch(&case.id, &result));
            compared += 1;
        }
    }
    // Two of them compare by exception class alone; the rest are PHP's result exactly.
    assert_eq!(
        (compared, by_class_alone),
        (207 - NO_COUNTERPART.len() - DIFFERS.len(), 2)
    );
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn every_fixture_is_accounted_for() {
    let known: std::collections::BTreeSet<String> = GROUPS
        .iter()
        .flat_map(|group| cases(group))
        .map(|case| case.id)
        .collect();
    assert_eq!(known.len(), 207);
    for id in NO_COUNTERPART.iter().chain(DIFFERS) {
        assert!(known.contains(*id), "no case {id}");
    }
}

// --- Deliberate differences, each against PHP's fixture -----------------------------------------------------------

#[tokio::test]
async fn a_missing_definition_is_reported_with_the_handlers_path() {
    let error = run(&case("route", "route-missing-exception")).await.unwrap_err();
    assert!(
        matches!(
            &error,
            Error::InvalidBreadcrumb {
                route_bound: true,
                ..
            }
        ),
        "{error}"
    );
    assert_eq!(
        error.to_string(),
        "Breadcrumb not found with name \"conformance::common::pages::page\""
    );
    assert_eq!(
        expected("route-missing-exception")["exception"]["message"],
        "Breadcrumb not found with name \"page\""
    );
}

#[tokio::test]
async fn a_view_route_has_no_name_here() {
    // PHP's `Route::view('/contact')` without a name is unnamed for both.
    assert_matches(
        "route-view-unnamed",
        &run(&case("route", "route-view-unnamed")).await,
    );
    // With `->name('contact')` PHP renders the `contact` trail. The framework has no view route
    // to name: its nearest route, one without a handler, is unnamed.
    let result = run(&case("route", "route-view-named")).await;
    assert!(matches!(&result, Err(Error::UnnamedRoute { .. })), "{result:?}");
    assert_eq!(expected("route-view-named")["out"]["status"], 200);
}

#[tokio::test]
async fn a_generator_is_given_to_the_registry_and_returns_breadcrumbs() {
    // PHP binds its generator by class, and names the class it bound.
    assert_eq!(
        expected("generator-binding-default")["out"],
        "Diglactic\\Breadcrumbs\\Generator"
    );
    assert_eq!(
        expected("generator-binding-custom")["out"],
        "BreadcrumbsOracle\\CustomGenerator"
    );
    // PHP's custom generator returns a list of titles; the port's returns breadcrumbs.
    assert_eq!(
        run(&case("config", "generator-class")).await.unwrap(),
        json!([{ "title": "custom-generator", "url": null }])
    );
    assert_eq!(expected("generator-class")["out"], json!(["custom-generator"]));
}

#[tokio::test]
async fn the_registry_is_a_struct_and_no_class_swaps_it() {
    let result = run(&case("config", "manager-class")).await;
    assert!(
        matches!(&result, Err(Error::InvalidBreadcrumb { name, .. }) if name == "errors.404"),
        "{result:?}"
    );
    assert_eq!(expected("manager-class")["out"], json!(["custom-manager"]));
}

#[tokio::test]
async fn no_file_is_loaded_so_the_default_one_is_missed() {
    assert_matches("files-empty", &run(&case("config", "files-empty")).await);
    // PHP loads routes/breadcrumbs.php unless its configuration says not to.
    assert_eq!(run(&case("config", "files-default")).await.unwrap(), json!(false));
    assert_eq!(expected("files-default")["out"], json!(true));
}

#[tokio::test]
async fn nothing_is_loaded_lazily_a_provider_registers_as_it_boots() {
    let php = expected("deferred-loading")["out"].clone();
    assert_eq!(php["loaded_before"], false);
    assert_eq!(php["loaded_after"], true);

    let case = custom(json!({
        "id": "boot",
        "app": {"config": {"app.providers": ["BreadcrumbsOracle\\OtherPackageProvider"]}}
    }));
    let world = world(&case, Arc::new(|_, _| Ok(Value::Null)), false);
    assert!(world.breadcrumbs.definitions().names().is_empty());
    world.app.boot().await.unwrap();
    assert_eq!(world.breadcrumbs.definitions().names(), ["home"]);
}

#[tokio::test]
async fn nothing_is_published() {
    assert_eq!(
        expected("publish")["out"]["groups"],
        json!(["breadcrumbs-config", "breadcrumbs-views"])
    );
    // The counterparts: the application sets the configuration, and its file replaces a
    // bundled view.
    check(
        "provider",
        &["views-exist", "other-package", "application-view-override"],
    )
    .await;
}

#[tokio::test]
async fn no_provider_is_subclassed_a_later_one_registers_its_own() {
    let result = run(&case("provider", "child-provider")).await;
    assert!(
        matches!(&result, Err(Error::InvalidBreadcrumb { name, route_bound: false }) if name == "home"),
        "{result:?}"
    );
    assert!(
        expected("child-provider")["out"]
            .as_str()
            .unwrap()
            .contains(">Home</li>")
    );
}
