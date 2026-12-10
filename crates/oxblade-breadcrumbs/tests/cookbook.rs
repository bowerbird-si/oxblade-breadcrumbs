#![allow(
    dead_code,
    missing_docs,
    clippy::unwrap_used,
    clippy::expect_used,
    unused_imports
)]
//! The recipes of `docs/cookbook.md`, each in the application it describes.

use std::path::Path;

use laravel::{
    Application, foundation::ServiceProvider, http::Request, testing::MakesHttpRequests, view::View,
};
use oxblade_breadcrumbs::{Breadcrumbs, BreadcrumbsConfig, BreadcrumbsServiceProvider, Error, Params, Trail};
use oxblade_laravel::{BladeEngine, BladeServiceProvider};
use serde_json::json;

type Routes = fn(&mut laravel::routing::Router);

/// A provider that registers a recipe's definitions in its `boot`.
#[derive(Clone, Copy)]
struct Definitions(fn(&Breadcrumbs) -> Result<(), Error>);

impl ServiceProvider for Definitions {
    async fn boot(&self, app: &laravel::container::Container) -> laravel::Result<()> {
        let breadcrumbs = app.resolve::<Breadcrumbs>().await?;
        (self.0)(&breadcrumbs)?;
        Ok(())
    }
}

/// An application with the recipe's views, configuration, providers and routes.
fn app(
    views: &[(&str, &str)],
    config: BreadcrumbsConfig,
    providers: impl IntoIterator<Item = Definitions>,
    routes: Routes,
) -> (Application, tempfile::TempDir) {
    let root = tempfile::tempdir().unwrap();
    write_views(root.path(), views);
    let providers: Vec<Definitions> = providers.into_iter().collect();
    let mut builder = Application::configure()
        .for_testing(root.path())
        .with_config(move |app, _| {
            app.app.url = "http://localhost".to_owned();
            app.set(config.clone());
        });
    builder = builder.with_providers(move |list| {
        for provider in &providers {
            list.add(*provider);
        }
        list.add(BreadcrumbsServiceProvider::new())
            .add(BladeServiceProvider::new(|_| BladeEngine::new()));
    });
    let app = builder
        .with_routing(move |routing, _| {
            routing.web(routes);
        })
        .create();
    (app, root)
}

/// Writes an application's `resources/views`, a dot being a folder.
fn write_views(root: &Path, views: &[(&str, &str)]) {
    for (name, source) in views {
        let path = root
            .join("resources/views")
            .join(format!("{}.blade.html", name.replace('.', "/")));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
}

/// The `<li>` elements of a Bootstrap 5 trail, in order.
fn items(html: &str) -> Vec<String> {
    html.split("<li")
        .skip(1)
        .map(|rest| format!("<li{}</li>", rest.split("</li>").next().unwrap()))
        .collect()
}

/// The HTML with every run of whitespace made one space.
fn squeezed(html: &str) -> String {
    html.split_whitespace().collect::<Vec<_>>().join(" ")
}

// --- Category and photo pages ------------------------------------------------------------------------------------

mod photos {
    use super::*;

    #[derive(Clone, serde::Serialize, serde::Deserialize)]
    pub struct Category {
        pub id: u64,
        pub title: String,
    }

    #[derive(Clone, serde::Serialize, serde::Deserialize)]
    pub struct Photo {
        pub id: u64,
        pub title: String,
        pub category: Category,
    }

    pub fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
        breadcrumbs.for_("home", |trail: &mut Trail, _: &Params| {
            trail.push_link("Home", "/");
            Ok(())
        })?;
        breadcrumbs.for_("photos.index", |trail: &mut Trail, _: &Params| {
            trail.parent("home", &[])?.push_link("Photos", "/photos");
            Ok(())
        })?;
        breadcrumbs.for_("photos.category", |trail: &mut Trail, params: &Params| {
            let category = params.typed::<Category>(0)?;
            trail
                .parent("photos.index", &[])?
                .push_link(category.title, format!("/categories/{}", category.id));
            Ok(())
        })?;
        breadcrumbs.for_("photos.show", photo)?;
        Ok(())
    }

    /// Home > Photos > [Category] > [Photo], with the photo's image for JSON-LD.
    pub fn photo(trail: &mut Trail, params: &Params<'_>) -> Result<(), Error> {
        let photo = params.typed::<Photo>(0)?;
        trail
            .parent("photos.category", &[json!(photo.category)])?
            .push_with(
                photo.title,
                Some(format!("/photos/{}", photo.id)),
                [("image", json!(format!("/images/{}.jpg", photo.id)))],
            );
        Ok(())
    }

    /// The page handler: it loads the record and gives it to the view.
    pub async fn show(request: Request) -> laravel::Result<View> {
        let id = request.route_as::<u64>("photo")?;
        let photo = load(id).await?;
        Ok(laravel::view::view("photos.show", json!({ "photo": photo })))
    }

    /// Stands in for the application's query.
    async fn load(id: u64) -> laravel::Result<Photo> {
        Ok(Photo {
            id,
            title: "Harbour".to_owned(),
            category: Category {
                id: 3,
                title: "Places".to_owned(),
            },
        })
    }

    pub fn routes(route: &mut laravel::routing::Router) {
        route.get("/photos/{photo}", show);
    }
}

#[tokio::test]
async fn a_photo_page_nests_its_category_under_home() {
    const PAGE: &str = concat!(
        "<head>\n    {{ breadcrumbs::view('breadcrumbs::json-ld', 'photos.show', photo) }}\n</head>\n",
        "<body>\n    {{ breadcrumbs::render('photos.show', photo) }}\n</body>\n",
    );
    let (app, _root) = app(
        &[("photos.show", PAGE)],
        BreadcrumbsConfig::default(),
        [Definitions(photos::define)],
        photos::routes,
    );
    app.boot().await.unwrap();

    let body = app.get("/photos/7").await.text();
    assert_eq!(
        items(&body),
        [
            "<li class=\"breadcrumb-item\"><a href=\"/\">Home</a></li>",
            "<li class=\"breadcrumb-item\"><a href=\"/photos\">Photos</a></li>",
            "<li class=\"breadcrumb-item\"><a href=\"/categories/3\">Places</a></li>",
            "<li class=\"breadcrumb-item active\" aria-current=\"page\">Harbour</li>",
        ]
    );
    assert!(
        body.contains(r#""name":"Harbour","image":"\/images\/7.jpg""#),
        "{body}"
    );
}

// --- One layout for every page -----------------------------------------------------------------------------------

mod layout {
    use super::*;

    pub fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
        breadcrumbs.for_("pages::index", |trail: &mut Trail, _: &Params| {
            trail.push_link("Home", "/");
            Ok(())
        })?;
        breadcrumbs.for_("pages::photos", |trail: &mut Trail, _: &Params| {
            trail.parent("pages::index", &[])?.push_link("Photos", "/photos");
            Ok(())
        })?;
        breadcrumbs.for_("pages::photo", |trail: &mut Trail, params: &Params| {
            let id = params.string(0)?.to_owned();
            trail
                .parent("pages::photos", &[])?
                .push_link(format!("Photo {id}"), format!("/photos/{id}"));
            Ok(())
        })?;
        breadcrumbs.for_("pages::not_found", |trail: &mut Trail, _: &Params| {
            trail.parent("pages::index", &[])?.push("Not found");
            Ok(())
        })?;
        Ok(())
    }

    pub mod pages {
        use super::*;

        fn page(title: impl Into<String>) -> laravel::Result<View> {
            Ok(laravel::view::view("page", json!({ "title": title.into() })))
        }

        pub async fn index() -> laravel::Result<View> {
            page("Home")
        }

        pub async fn photos() -> laravel::Result<View> {
            page("Photos")
        }

        pub async fn photo(request: Request) -> laravel::Result<View> {
            let id: u64 = request.route_as("photo")?;
            page(format!("Photo {id}"))
        }

        /// A page without a definition of its own.
        pub async fn about() -> laravel::Result<View> {
            page("About")
        }

        /// Serves every path no route matches.
        pub async fn not_found() -> laravel::Result<View> {
            page("Not found")
        }
    }

    pub fn routes(route: &mut laravel::routing::Router) {
        route.get("/", pages::index);
        route.get("/photos", pages::photos);
        route.get("/photos/{photo}", pages::photo);
        route.get("/about", pages::about);
        route.fallback(pages::not_found);
    }

    pub fn configure() {
        let builder = laravel::Application::configure().with_config(|config, _| {
            config.set(BreadcrumbsConfig {
                missing_route_bound_breadcrumb_exception: false,
                ..BreadcrumbsConfig::default()
            });
        });
        drop(builder);
    }
}

#[tokio::test]
async fn every_page_of_a_layout_gets_its_trail_from_its_handler() {
    layout::configure();
    const LAYOUT: &str = concat!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n    <meta charset=\"utf-8\">\n",
        "    <title>@yield('title')</title>\n</head>\n<body>\n    {{ breadcrumbs::render() }}\n",
        "    <main>@yield('content')</main>\n</body>\n</html>\n",
    );
    const PAGE: &str = concat!(
        "@extends('layouts.app')\n\n@section('title', title)\n\n",
        "@section('content')\n    <h1>{{ title }}</h1>\n@endsection\n",
    );
    let (app, _root) = app(
        &[("layouts.app", LAYOUT), ("page", PAGE)],
        BreadcrumbsConfig {
            missing_route_bound_breadcrumb_exception: false,
            ..BreadcrumbsConfig::default()
        },
        [Definitions(layout::define)],
        layout::routes,
    );
    app.boot().await.unwrap();

    let body = app.get("/photos/7").await.text();
    assert_eq!(
        items(&body),
        [
            "<li class=\"breadcrumb-item\"><a href=\"/\">Home</a></li>",
            "<li class=\"breadcrumb-item\"><a href=\"/photos\">Photos</a></li>",
            "<li class=\"breadcrumb-item active\" aria-current=\"page\">Photo 7</li>",
        ]
    );
    assert!(
        body.contains("<title>Photo 7</title>\n</head>\n<body>\n    <nav aria-label=\"breadcrumb\">"),
        "{body}"
    );
    assert!(body.contains("<h1>Photo 7</h1>"), "{body}");

    // A page whose handler has no definition renders no trail instead of failing.
    let body = app.get("/about").await.text();
    assert!(
        items(&body).is_empty() && body.contains("<h1>About</h1>"),
        "{body}"
    );
    assert!(body.contains("<body>\n    \n    <main>"), "{body}");

    // The fallback is a handler too.
    let body = app.get("/nowhere").await.text();
    assert_eq!(
        items(&body),
        [
            "<li class=\"breadcrumb-item\"><a href=\"/\">Home</a></li>",
            "<li class=\"breadcrumb-item active\" aria-current=\"page\">Not found</li>",
        ]
    );
}

// --- A paginated list --------------------------------------------------------------------------------------------

mod pagination {
    use super::*;

    pub fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
        breadcrumbs.for_("home", |trail: &mut Trail, _: &Params| {
            trail.push_link("Home", "/");
            Ok(())
        })?;
        breadcrumbs.for_("pages::index", |trail: &mut Trail, _: &Params| {
            trail.parent("home", &[])?.push_link("Photos", "/photos");
            Ok(())
        })?;

        // The last breadcrumb is then "Page 2", not the page's own.
        breadcrumbs.after(|trail: &mut Trail| {
            if let Some(page) = laravel::context::get_hidden::<u32>("page").filter(|page| *page > 1) {
                trail.push_with(format!("Page {page}"), None, [("current", json!(false))]);
            }
            Ok(())
        });
        Ok(())
    }

    pub mod pages {
        use super::*;

        /// The page the request asks for, and 1 when it names none.
        fn page_of(request: &Request) -> u32 {
            request
                .uri()
                .query()
                .and_then(|query| query.split('&').find_map(|pair| pair.strip_prefix("page=")))
                .and_then(|page| page.parse().ok())
                .unwrap_or(1)
        }

        pub async fn index(request: Request) -> laravel::Result<View> {
            laravel::context::add_hidden("page", page_of(&request));
            Ok(laravel::view::view("photos.index", ()))
        }
    }

    pub fn routes(route: &mut laravel::routing::Router) {
        route.get("/photos", pages::index);
    }
}

#[tokio::test]
async fn a_paginated_list_adds_a_page_that_is_not_the_current_one() {
    const PAGE: &str = concat!(
        "<head>\n    <title>\n        @if (breadcrumbs::current().is_some())\n",
        "            {{ breadcrumbs::current().title }} –\n        @endif\n        Demo\n    </title>\n</head>\n",
        "<body>\n    {{ breadcrumbs::render() }}</body>\n",
    );
    let (app, _root) = app(
        &[("photos.index", PAGE)],
        BreadcrumbsConfig::default(),
        [Definitions(pagination::define)],
        pagination::routes,
    );
    app.boot().await.unwrap();

    let body = app.get("/photos?page=2").await.text();
    assert_eq!(
        items(&body),
        [
            "<li class=\"breadcrumb-item\"><a href=\"/\">Home</a></li>",
            "<li class=\"breadcrumb-item\"><a href=\"/photos\">Photos</a></li>",
            "<li class=\"breadcrumb-item active\" aria-current=\"page\">Page 2</li>",
        ]
    );
    assert!(
        squeezed(&body).contains("<title> Photos – Demo </title>"),
        "{body}"
    );

    let body = app.get("/photos").await.text();
    assert_eq!(
        items(&body),
        [
            "<li class=\"breadcrumb-item\"><a href=\"/\">Home</a></li>",
            "<li class=\"breadcrumb-item active\" aria-current=\"page\">Photos</li>",
        ]
    );
    assert!(
        squeezed(&body).contains("<title> Photos – Demo </title>"),
        "{body}"
    );
}

// --- A view of your own as the default ----------------------------------------------------------------------------

mod crumbs {
    use super::*;

    pub fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
        breadcrumbs.for_("home", |trail: &mut Trail, _: &Params| {
            trail.push_link("Home", "/");
            Ok(())
        })?;
        breadcrumbs.for_("photos", |trail: &mut Trail, _: &Params| {
            trail.parent("home", &[])?.push_link("Photos", "/photos");
            Ok(())
        })?;
        Ok(())
    }

    pub async fn index() -> laravel::Result<View> {
        Ok(laravel::view::view("page", ()))
    }

    pub fn routes(route: &mut laravel::routing::Router) {
        route.get("/", index);
    }

    pub fn configure() {
        let builder = laravel::Application::configure().with_config(|config, _| {
            config.set(BreadcrumbsConfig {
                view: "partials.crumbs".to_owned(),
                ..BreadcrumbsConfig::default()
            });
        });
        drop(builder);
    }
}

#[tokio::test]
async fn a_view_of_your_own_becomes_the_default() {
    crumbs::configure();
    const CRUMBS: &str = concat!(
        "@unless (breadcrumbs.is_empty())\n",
        "    <nav class=\"crumbs\" aria-label=\"Breadcrumb\">\n",
        "        @foreach (crumb in breadcrumbs)\n",
        "            @unless (loop.first)\n",
        "                <span aria-hidden=\"true\">›</span>\n",
        "            @endunless\n",
        "            @if (php::boolval(crumb.url) && !loop.last)\n",
        "                <a href=\"{{ crumb.url }}\">{{ crumb.title }}</a>\n",
        "            @else\n",
        "                <span aria-current=\"page\">{{ crumb.title }}</span>\n",
        "            @endif\n",
        "        @endforeach\n",
        "    </nav>\n",
        "@endunless\n",
    );
    const PAGE: &str = "<body>\n    {{ breadcrumbs::render('photos') }}\n</body>\n";
    let (app, _root) = app(
        &[("partials.crumbs", CRUMBS), ("page", PAGE)],
        BreadcrumbsConfig {
            view: "partials.crumbs".to_owned(),
            ..BreadcrumbsConfig::default()
        },
        [Definitions(crumbs::define)],
        crumbs::routes,
    );
    app.boot().await.unwrap();

    let body = app.get("/").await.text();
    assert!(
        body.starts_with("<body>\n    <nav class=\"crumbs\" aria-label=\"Breadcrumb\">\n"),
        "{body}"
    );
    assert!(body.contains("<a href=\"/\">Home</a>"), "{body}");
    assert!(body.contains("<span aria-hidden=\"true\">›</span>"), "{body}");
    assert!(
        body.contains("<span aria-current=\"page\">Photos</span>"),
        "{body}"
    );
    assert!(!body.contains("breadcrumb-item"), "{body}");
}

// --- Definitions from a second module or package ------------------------------------------------------------------

mod second {
    use super::*;

    /// The administration module's provider registers its own definitions.
    pub struct AdminDefinitions;

    impl ServiceProvider for AdminDefinitions {
        async fn boot(&self, app: &laravel::container::Container) -> laravel::Result<()> {
            let breadcrumbs = app.resolve::<Breadcrumbs>().await?;
            breadcrumbs.for_("admin::dashboard", |trail: &mut Trail, _: &Params| {
                trail.parent("home", &[])?.push_link("Admin", "/admin");
                Ok(())
            })?;
            Ok(())
        }
    }

    /// The site's provider, which boots after the administration module's.
    pub struct SiteDefinitions;

    impl ServiceProvider for SiteDefinitions {
        async fn boot(&self, app: &laravel::container::Container) -> laravel::Result<()> {
            let breadcrumbs = app.resolve::<Breadcrumbs>().await?;
            breadcrumbs.for_("home", |trail: &mut Trail, _: &Params| {
                trail.push_link("Home", "/");
                Ok(())
            })?;
            Ok(())
        }
    }

    pub mod admin {
        use super::*;

        pub async fn dashboard() -> laravel::Result<View> {
            Ok(laravel::view::view("page", ()))
        }
    }
}

#[tokio::test]
async fn a_second_provider_adds_definitions_and_may_boot_first() {
    let root = tempfile::tempdir().unwrap();
    write_views(
        root.path(),
        &[("page", "<main>{{ breadcrumbs::render() }}</main>\n")],
    );
    let app = Application::configure()
        .for_testing(root.path())
        .with_config(|config, _| config.app.url = "http://localhost".to_owned())
        .with_providers(|providers| {
            providers
                .add(BreadcrumbsServiceProvider::new())
                .add(second::AdminDefinitions)
                .add(second::SiteDefinitions)
                .add(BladeServiceProvider::new(|_| BladeEngine::new()));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/admin", second::admin::dashboard);
            });
        })
        .create();
    app.boot().await.unwrap();

    assert_eq!(
        items(&app.get("/admin").await.text()),
        [
            "<li class=\"breadcrumb-item\"><a href=\"/\">Home</a></li>",
            "<li class=\"breadcrumb-item active\" aria-current=\"page\">Admin</li>",
        ]
    );
}

// --- A 404 page with its trail -----------------------------------------------------------------------------------

mod not_found {
    use super::*;

    pub fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
        breadcrumbs.for_("home", |trail: &mut Trail, _: &Params| {
            trail.push_link("Home", "/");
            Ok(())
        })?;
        breadcrumbs.for_("errors.404", |trail: &mut Trail, _: &Params| {
            trail.parent("home", &[])?.push("Page not found");
            Ok(())
        })?;
        Ok(())
    }
}

#[tokio::test]
async fn a_404_page_shows_its_trail() {
    const LAYOUT: &str = concat!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n    <meta charset=\"utf-8\">\n",
        "    <title>@yield('title')</title>\n</head>\n<body>\n    {{ breadcrumbs::render() }}\n",
        "    <main>@yield('content')</main>\n</body>\n</html>\n",
    );
    const PAGE: &str = concat!(
        "@extends('layouts.app')\n\n@section('title', 'Page not found')\n\n",
        "@section('content')\n    <h1>Page not found</h1>\n    <p><a href=\"/\">Back to the home page</a></p>\n",
        "@endsection\n",
    );
    let root = tempfile::tempdir().unwrap();
    write_views(root.path(), &[("layouts.app", LAYOUT), ("errors.404", PAGE)]);
    let app = Application::configure()
        .for_testing(root.path())
        .with_config(|config, _| {
            config.app.url = "http://localhost".to_owned();
            config.app.debug = false;
        })
        .with_providers(|providers| {
            providers
                .add(BreadcrumbsServiceProvider::new())
                .add(Definitions(not_found::define))
                .add(BladeServiceProvider::new(|_| BladeEngine::new()));
        })
        .with_routing(|routing, _| {
            routing.web(|_| {});
        })
        .create();
    app.boot().await.unwrap();

    let response = app.get("/nowhere").await;
    assert_eq!(response.status().as_u16(), 404);
    let body = response.text();
    assert_eq!(
        items(&body),
        [
            "<li class=\"breadcrumb-item\"><a href=\"/\">Home</a></li>",
            "<li class=\"breadcrumb-item active\" aria-current=\"page\">Page not found</li>",
        ]
    );
    assert!(
        body.contains("<title>Page not found</title>") && body.contains("<h1>Page not found</h1>"),
        "{body}"
    );
}
