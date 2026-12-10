#![allow(
    dead_code,
    missing_docs,
    clippy::unwrap_used,
    clippy::expect_used,
    unused_imports
)]
//! The code the documentation shows, compiled and run. Each snippet is the one on its page in
//! `docs/`, in a module of its own so that names may repeat.

use std::{
    path::Path,
    sync::{Arc, Mutex},
};

use laravel::{
    Application,
    container::Inject,
    http::Request,
    testing::MakesHttpRequests,
    view::{Html, View},
};
use oxblade_breadcrumbs::{
    Breadcrumb, Breadcrumbs, BreadcrumbsConfig, BreadcrumbsServiceProvider, Definitions, Error, Generator,
    Params, Result, Trail, TrailGenerator, capture_current_route, share_current_route,
};
use oxblade_laravel::{BladeEngine, BladeServiceProvider};
use serde_json::{Value, json};

type Define = fn(&Breadcrumbs) -> Result<(), Error>;

/// The definitions of the application under test.
static DEFINITIONS: Mutex<Option<Define>> = Mutex::new(None);

/// One application at a time: the definitions are process-wide.
static SERIAL: Mutex<()> = Mutex::new(());

/// Takes the serial lock for the rest of the scope. The guard sits in a struct, so a test can
/// hold it across its `await` points.
struct Serial(std::sync::MutexGuard<'static, ()>);

fn serial() -> Serial {
    Serial(SERIAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Photo {
    id: u64,
    title: String,
    categories: Vec<Category>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Category {
    id: u64,
    title: String,
}

fn photo() -> Photo {
    Photo {
        id: 7,
        title: "Harbour".to_owned(),
        categories: vec![Category {
            id: 3,
            title: "Places".to_owned(),
        }],
    }
}

// --- getting-started.md -----------------------------------------------------------------------------------------

mod getting_started {
    use super::*;

    pub struct BreadcrumbDefinitions;

    impl laravel::foundation::ServiceProvider for BreadcrumbDefinitions {
        async fn boot(&self, app: &laravel::container::Container) -> laravel::Result<()> {
            let breadcrumbs = app.resolve::<Breadcrumbs>().await?;
            breadcrumbs.for_("home", |trail: &mut Trail, _: &Params| {
                trail.push_link("Home", "/");
                Ok(())
            })?;
            Ok(())
        }
    }

    #[test]
    fn configure_the_view() {
        let builder = laravel::Application::configure().with_config(|config, _| {
            config.set(BreadcrumbsConfig {
                view: "breadcrumbs::tailwind".to_owned(),
                ..BreadcrumbsConfig::default()
            });
        });
        drop(builder);
    }
}

// --- defining-breadcrumbs.md ------------------------------------------------------------------------------------

mod defining {
    use super::*;

    pub fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
        // Home
        breadcrumbs.for_("home", |trail: &mut Trail, _: &Params| {
            trail.push_link("Home", "/");
            Ok(())
        })?;

        // Home > Photos
        breadcrumbs.for_("photos.index", |trail: &mut Trail, _: &Params| {
            trail.parent("home", &[])?.push_link("Photos", "/photos");
            Ok(())
        })
    }

    pub fn search(trail: &mut Trail, params: &Params<'_>) -> Result<(), Error> {
        // A page without a link
        trail.push("Search");

        // A linked page
        trail.push_link("Recent", "/search/recent");

        // A linked page with custom data
        let query = params.string(0)?.to_owned();
        trail.push_with(
            format!("Results for {query}"),
            Some(format!("/search?q={query}")),
            [("icon", serde_json::json!("search.png"))],
        );
        Ok(())
    }

    #[derive(serde::Deserialize)]
    struct Photo {
        id: u64,
        title: String,
        categories: Vec<Category>,
    }

    #[derive(serde::Deserialize)]
    struct Category {
        id: u64,
        title: String,
    }

    pub fn show(trail: &mut Trail, params: &Params<'_>) -> Result<(), Error> {
        let photo = params.typed::<Photo>(0)?;
        trail.parent("photos.index", &[])?;
        for category in &photo.categories {
            trail.push_link(category.title.clone(), format!("/categories/{}", category.id));
        }
        trail.push_link(photo.title, format!("/photos/{}", photo.id));
        Ok(())
    }

    pub fn read(params: &Params<'_>) -> Result<(String, serde_json::Value), Error> {
        let sort = params.string(1)?.to_owned(); // a string
        let raw = params.value(2)?.clone(); // any JSON value
        if let Some(page) = params.get(3) {
            // The call supplied a fourth parameter.
            let _ = page;
        }
        Ok((sort, raw))
    }

    pub fn hooks(breadcrumbs: &Breadcrumbs) {
        breadcrumbs.before(|trail: &mut Trail| {
            trail.push_link("Home", "/");
            Ok(())
        });
        breadcrumbs.after(|trail: &mut Trail| {
            if let Some(page) = laravel::context::get_hidden::<u32>("current-page").filter(|page| *page > 1) {
                trail.push(format!("Page {page}"));
            }
            Ok(())
        });
    }

    /// Keeps the titles of a trail and drops the links.
    struct TitlesOnly;

    impl Generator for TitlesOnly {
        fn generate(
            &self,
            definitions: &Definitions,
            name: &str,
            params: &Params<'_>,
        ) -> Result<Vec<Breadcrumb>, Error> {
            Ok(TrailGenerator
                .generate(definitions, name, params)?
                .into_iter()
                .map(|crumb| Breadcrumb::new(crumb.title, None, crumb.data))
                .collect())
        }
    }

    pub fn titles_only() -> Breadcrumbs {
        let breadcrumbs = Breadcrumbs::with_generator(Arc::new(TitlesOnly));
        let provider = BreadcrumbsServiceProvider::with_breadcrumbs(breadcrumbs.clone());
        drop(provider);
        breadcrumbs
    }
}

#[test]
fn the_defining_snippets_run() {
    let breadcrumbs = Breadcrumbs::new();
    defining::define(&breadcrumbs).unwrap();
    assert!(matches!(
        defining::define(&breadcrumbs),
        Err(Error::DuplicateBreadcrumb { .. })
    ));

    let mut trail = Trail::detached();
    defining::search(&mut trail, &Params::new(&[json!("cats")])).unwrap();
    assert_eq!(trail.crumbs()[2].to_value()["title"], "Results for cats");
    assert_eq!(trail.crumbs()[2].get("icon"), Some(&json!("search.png")));

    breadcrumbs.for_("photos.show", defining::show).unwrap();
    let crumbs = breadcrumbs
        .generate(Some("photos.show"), &[serde_json::to_value(photo()).unwrap()])
        .unwrap();
    assert_eq!(crumbs.len(), 4);
    assert_eq!(crumbs[2].url.as_deref(), Some("/categories/3"));

    assert!(matches!(
        defining::read(&Params::default()),
        Err(Error::MissingParameter { index: 1 })
    ));
    let read = defining::read(&Params::new(&[json!(0), json!("new"), json!({ "a": 1 })])).unwrap();
    assert_eq!(read, ("new".to_owned(), json!({ "a": 1 })));

    defining::hooks(&breadcrumbs);

    let titles = defining::titles_only();
    titles
        .for_("home", |trail: &mut Trail, _: &Params| {
            trail.push_link("Home", "/");
            Ok(())
        })
        .unwrap();
    assert_eq!(titles.generate(Some("home"), &[]).unwrap()[0].url, None);
}

// --- route-bound.md ---------------------------------------------------------------------------------------------

mod photos {
    use super::*;

    pub async fn index() -> &'static str {
        "Photos"
    }

    /// The list page, whose definition `photos::list` reads an optional route parameter.
    pub async fn list() -> laravel::Result<View> {
        Ok(laravel::view::view("photos.show", ()))
    }

    pub async fn show() -> laravel::Result<View> {
        Ok(laravel::view::view("photos.show", ()))
    }
}

mod route_bound {
    use super::*;

    pub fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
        breadcrumbs.for_("photos::show", |trail: &mut Trail, params: &Params| {
            let id = params.string(0)?;
            trail
                .parent("photos.index", &[])?
                .push_link(format!("Photo {id}"), format!("/photos/{id}"));
            Ok(())
        })
    }

    pub fn list(trail: &mut Trail, params: &Params<'_>) -> Result<(), Error> {
        let category = params.string(0)?.to_owned();
        let page = params.get(1).and_then(Value::as_u64).unwrap_or(1);
        trail.push_link(
            format!("{category}, page {page}"),
            format!("/photos/{category}?page={page}"),
        );
        Ok(())
    }

    pub fn routes(route: &mut laravel::routing::Router) {
        route.middleware(share_current_route).group(|route| {
            route.get("/group/{photo}", super::photos::show);
        });
    }

    pub async fn captured(breadcrumbs: Inject<Breadcrumbs>, request: Request) -> laravel::Result<Html> {
        capture_current_route(&request);
        breadcrumbs.render(None, &[])?.render()
    }

    pub async fn with_model(breadcrumbs: Inject<Breadcrumbs>, request: Request) -> laravel::Result<View> {
        let photo = load(&request).await?;
        let page = laravel::view::view("photo", json!({ "photo": photo }));
        let trail = breadcrumbs.render(Some("photos::show"), &[json!(photo.id.to_string())])?;
        oxblade_laravel::nest(page, "trail", &trail)
    }

    #[derive(serde::Serialize)]
    struct Photo {
        id: u64,
    }

    async fn load(request: &Request) -> laravel::Result<Photo> {
        let id: u64 = request.route_as("photo")?;
        Ok(Photo { id })
    }

    pub fn preview(breadcrumbs: &Breadcrumbs, id: &str) {
        breadcrumbs.set_current_route("photos::show", &[json!(id)]);
        // ... every route-bound call of this request renders `photos::show`
        breadcrumbs.clear_current_route();
    }
}

// --- views.md ---------------------------------------------------------------------------------------------------

mod views {
    use super::*;

    pub fn render(breadcrumbs: &Breadcrumbs, params: &[Value]) -> Result<View, Error> {
        breadcrumbs.view("breadcrumbs::tailwind", Some("photos.show"), params)
    }

    #[derive(serde::Deserialize)]
    struct Photo {
        id: u64,
        title: String,
    }

    pub fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
        breadcrumbs.for_("photos.show", |trail: &mut Trail, params: &Params| {
            let photo = params.typed::<Photo>(0)?;
            trail.parent("photos.index", &[])?.push_with(
                photo.title,
                Some(format!("/photos/{}", photo.id)),
                [("image", json!(format!("/images/{}.jpg", photo.id)))],
            );
            Ok(())
        })
    }
}

/// `partials.crumbs`, the custom view of views.md.
const CRUMBS_VIEW: &str = concat!(
    "@unless (breadcrumbs.is_empty())\n",
    "    <nav class=\"crumbs\" aria-label=\"Breadcrumb\">\n",
    "        <ol>\n",
    "            @foreach (crumb in breadcrumbs)\n",
    "                @if (!loop.last && php::boolval(crumb.url))\n",
    "                    <li><a href=\"{{ crumb.url }}\">{{ crumb.title }}</a></li>\n",
    "                @else\n",
    "                    <li>{{ crumb.title }}</li>\n",
    "                @endif\n",
    "            @endforeach\n",
    "        </ol>\n",
    "    </nav>\n",
    "@endunless\n",
);

/// The data helpers of views.md.
const HELPERS_VIEW: &str = concat!(
    "@if (breadcrumbs::exists())\n",
    "    <p>{{ breadcrumbs::generate().len() }} breadcrumbs</p>\n",
    "@endif\n",
);

/// The head and body of views.md.
const HEAD_BODY_VIEW: &str = concat!(
    "<head>\n",
    "    {{ breadcrumbs::view('breadcrumbs::json-ld', 'photos.show', photo) }}\n",
    "</head>\n",
    "<body>\n",
    "    {{ breadcrumbs::render('photos.show', photo) }}\n",
    "</body>\n",
);

/// The layout of route-bound.md.
const LAYOUT_VIEW: &str = "<main>{{ breadcrumbs::render() }}</main>\n";

/// A page that prints the trail a handler attaches with `nest`.
const PHOTO_PAGE_VIEW: &str = "Photo {{ photo.id }}: {{ trail }}";

/// The handlers of the application under test. A definition bound to one of them is named
/// `pages::<handler>`.
mod pages {
    use super::*;

    pub async fn page() -> laravel::Result<View> {
        Ok(laravel::view::view("page", json!({ "photo": photo() })))
    }

    pub async fn helpers() -> laravel::Result<View> {
        Ok(laravel::view::view("helpers", ()))
    }

    /// Overrides the current route with the definition `photos.show`.
    pub async fn overridden(breadcrumbs: Inject<Breadcrumbs>) -> laravel::Result<Html> {
        breadcrumbs.set_current_route("photos.show", &[json!(photo())]);
        let html = breadcrumbs.render(None, &[])?.render()?;
        breadcrumbs.clear_current_route();
        Ok(html)
    }
}

struct DefinitionsProvider;

impl laravel::foundation::ServiceProvider for DefinitionsProvider {
    async fn boot(&self, app: &laravel::container::Container) -> laravel::Result<()> {
        let breadcrumbs = app.resolve::<Breadcrumbs>().await?;
        let define = DEFINITIONS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .unwrap();
        define(&breadcrumbs)?;
        Ok(())
    }
}

fn write_views(root: &Path) {
    let views = root.join("resources/views");
    std::fs::create_dir_all(views.join("partials")).unwrap();
    std::fs::write(views.join("page.blade.html"), HEAD_BODY_VIEW).unwrap();
    std::fs::write(views.join("helpers.blade.html"), HELPERS_VIEW).unwrap();
    std::fs::create_dir_all(views.join("photos")).unwrap();
    std::fs::write(views.join("photos/show.blade.html"), LAYOUT_VIEW).unwrap();
    std::fs::write(views.join("photo.blade.html"), PHOTO_PAGE_VIEW).unwrap();
    std::fs::write(views.join("partials/crumbs.blade.html"), CRUMBS_VIEW).unwrap();
}

fn app(define: Define) -> (Application, tempfile::TempDir) {
    let root = tempfile::tempdir().unwrap();
    write_views(root.path());
    *DEFINITIONS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(define);
    let app = Application::configure()
        .for_testing(root.path())
        .with_config(|config: &mut laravel::config::Config, _| {
            config.app.url = "http://localhost".to_owned();
        })
        .with_providers(|providers| {
            providers
                .add(BreadcrumbsServiceProvider::new())
                .add(DefinitionsProvider)
                .add(BladeServiceProvider::new(|_| BladeEngine::new()));
        })
        .with_routing(|routing, _| {
            routing.web(|routes| {
                routes.get("/page", pages::page);
                routes.get("/helpers", pages::helpers);
                routes.get("/overridden", pages::overridden);
                routes.get("/photos/{photo}", photos::show);
                routes.get("/list/{category}/{page?}", photos::list);
                routes.get("/captured/{photo}", route_bound::captured);
                routes.get("/model/{photo}", route_bound::with_model);
            });
            // The route-bound page adds the middleware to a group of its own.
            routing.routes(route_bound::routes);
        })
        .create();
    // The temporary directory lives as long as the application.
    (app, root)
}

const BOOTSTRAP5: &str = "<nav aria-label=\"breadcrumb\">\n        <ol class=\"breadcrumb\">\n            \n                                    <li class=\"breadcrumb-item\"><a href=\"/\">Home</a></li>\n                \n            \n                                    <li class=\"breadcrumb-item\"><a href=\"/photos\">Photos</a></li>\n                \n            \n                                    <li class=\"breadcrumb-item active\" aria-current=\"page\">Photo 7</li>\n                \n                    </ol>\n    </nav>\n";

fn define_route_bound(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
    defining::define(breadcrumbs)?;
    route_bound::define(breadcrumbs)?;
    breadcrumbs.for_("photos::list", |trail: &mut Trail, params: &Params| {
        route_bound::list(trail, params)
    })?;
    breadcrumbs.for_("route_bound::captured", |trail: &mut Trail, params: &Params| {
        let id = params.string(0)?.to_owned();
        trail.push_link(format!("Photo {id}"), format!("/photos/{id}"));
        Ok(())
    })
}

#[tokio::test]
async fn the_route_bound_snippets_render() {
    let _serial = serial();
    let (app, _root) = app(define_route_bound);
    app.boot().await.unwrap();

    // The layout renders the trail of the current route.
    let body = app.get("/photos/7").await.text();
    assert_eq!(body, format!("<main>{BOOTSTRAP5}</main>\n"));

    // An optional route parameter the request left out is null.
    let body = app.get("/list/nature").await.text();
    assert!(body.contains("nature, page 1"), "{body}");

    // The snippet's group captures the route itself.
    let body = app.get("/group/7").await.text();
    assert_eq!(body, format!("<main>{BOOTSTRAP5}</main>\n"));

    // A handler that captures its own route.
    let html = app.get("/captured/7").await.text();
    assert_eq!(
        html,
        "<nav aria-label=\"breadcrumb\">\n        <ol class=\"breadcrumb\">\n            \n                                    <li class=\"breadcrumb-item active\" aria-current=\"page\">Photo 7</li>\n                \n                    </ol>\n    </nav>\n"
    );

    // A handler that passes its model, with the trail attached by `nest`.
    let body = app.get("/model/7").await.text();
    assert!(
        body.starts_with("Photo 7: <nav aria-label=\"breadcrumb\">"),
        "{body}"
    );

    // The override snippet runs; a request that sets one is in the view test.
    let breadcrumbs = app
        .scope(async || laravel::resolve::<Breadcrumbs>().await.unwrap())
        .await;
    route_bound::preview(&breadcrumbs, "7");
}

fn define_views(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
    defining::define(breadcrumbs)?;
    views::define(breadcrumbs)?;
    breadcrumbs.for_("pages::helpers", |trail: &mut Trail, _: &Params| {
        trail.parent("photos.index", &[])?;
        trail.push("Helpers");
        Ok(())
    })
}

#[tokio::test]
async fn the_view_snippets_render() {
    let _serial = serial();
    let (app, _root) = app(define_views);
    app.boot().await.unwrap();

    // The head carries JSON-LD and the body the Bootstrap view.
    let body = app.get("/page").await.text();
    assert!(
        body.starts_with(
            "<head>\n    <script type=\"application/ld+json\">{\"@context\":\"https:\\/\\/schema.org\""
        ),
        "{body}"
    );
    assert!(
        body.contains(r#""name":"Harbour","image":"\/images\/7.jpg""#),
        "{body}"
    );
    assert!(
        body.contains("</script>\n\n</head>\n<body>\n    <nav aria-label=\"breadcrumb\">"),
        "{body}"
    );

    // The data helpers, on a route with a definition.
    let body = app.get("/helpers").await.text();
    assert_eq!(body, "<p>3 breadcrumbs</p>\n");

    // The custom view and the tailwind view.
    let (crumbs, tailwind) = app
        .scope(async || {
            let breadcrumbs = laravel::resolve::<Breadcrumbs>().await.unwrap();
            let crumbs = breadcrumbs
                .view("partials.crumbs", Some("photos.show"), &[json!(photo())])
                .unwrap()
                .render()
                .unwrap();
            let tailwind = views::render(&breadcrumbs, &[json!(photo())])
                .unwrap()
                .render()
                .unwrap();
            (crumbs, tailwind)
        })
        .await;
    assert_eq!(
        crumbs.into_string(),
        concat!(
            "<nav class=\"crumbs\" aria-label=\"Breadcrumb\">\n",
            "        <ol>\n",
            "                                                <li><a href=\"/\">Home</a></li>\n",
            "                                                                <li><a href=\"/photos\">Photos</a></li>\n",
            "                                                                <li>Harbour</li>\n",
            "                                    </ol>\n",
            "    </nav>\n"
        )
    );
    assert!(
        tailwind.as_str().starts_with("<nav class=\"container mx-auto\">"),
        "{tailwind}"
    );
    // The override, in a request: the route's own definition is not used.
    let overridden = app.get("/overridden").await.text();
    assert!(
        overridden.contains("<li class=\"breadcrumb-item active\" aria-current=\"page\">Harbour</li>"),
        "{overridden}"
    );
}

// --- migrating-from-php.md ---------------------------------------------------------------------------------------

mod migrating {
    use super::*;

    #[derive(serde::Deserialize)]
    pub struct Category {
        pub id: u64,
        pub title: String,
    }

    pub fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
        // Home
        breadcrumbs.for_("home", |trail: &mut Trail, _: &Params| {
            trail.push_link("Home", "/");
            Ok(())
        })?;

        // Home > Blog
        breadcrumbs.for_("blog", |trail: &mut Trail, _: &Params| {
            trail.parent("home", &[])?.push_link("Blog", "/blog");
            Ok(())
        })?;

        // Home > Blog > [Category]
        breadcrumbs.for_("category", category)
    }

    /// Home > Blog > [Category]
    pub fn category(trail: &mut Trail, params: &Params<'_>) -> Result<(), Error> {
        let category = params.typed::<Category>(0)?;
        trail
            .parent("blog", &[])?
            .push_link(category.title, format!("/categories/{}", category.id));
        Ok(())
    }

    pub fn render(breadcrumbs: &Breadcrumbs, category: &Value) -> Result<View, Error> {
        match breadcrumbs.render(Some("category"), std::slice::from_ref(category)) {
            Ok(view) => Ok(view),
            Err(Error::InvalidBreadcrumb { name, .. }) if name == "category" => {
                breadcrumbs.render(Some("home"), &[])
            }
            Err(error) => Err(error),
        }
    }

    pub fn resource(breadcrumbs: &Breadcrumbs, name: &str, title: &str) -> Result<()> {
        let (name, title) = (name.to_owned(), title.to_owned());
        let index = format!("{name}.index");

        // Home > [Title]
        breadcrumbs.for_(&index, {
            let name = name.clone();
            move |trail: &mut Trail, _: &Params| {
                trail
                    .parent("home", &[])?
                    .push_link(title.as_str(), format!("/{name}"));
                Ok(())
            }
        })?;

        // Home > [Title] > New
        breadcrumbs.for_(&format!("{name}.create"), move |trail: &mut Trail, _: &Params| {
            trail
                .parent(&index, &[])?
                .push_link("New", format!("/{name}/create"));
            Ok(())
        })
    }
}

#[test]
fn the_migration_definitions_build_the_same_trail() {
    let breadcrumbs = Breadcrumbs::new();
    migrating::define(&breadcrumbs).unwrap();
    let crumbs = breadcrumbs
        .generate(Some("category"), &[json!({ "id": 3, "title": "Places" })])
        .unwrap();
    assert_eq!(
        crumbs
            .iter()
            .map(|crumb| crumb.title.as_str())
            .collect::<Vec<_>>(),
        ["Home", "Blog", "Places"]
    );
    assert_eq!(crumbs[2].url.as_deref(), Some("/categories/3"));
}

/// The application of the macro test: `home` and a resource, and no `category`.
fn define_migration(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
    breadcrumbs.for_("home", |trail: &mut Trail, _: &Params| {
        trail.push_link("Home", "/");
        Ok(())
    })?;
    migrating::resource(breadcrumbs, "photos", "Photos")
}

#[tokio::test]
async fn a_missing_trail_falls_back_and_a_function_replaces_the_macro() {
    let _serial = serial();
    let (app, _root) = app(define_migration);
    app.boot().await.unwrap();

    let (full, fallback, crumbs) = app
        .scope(async || {
            let own = Breadcrumbs::new();
            migrating::define(&own).unwrap();
            let full = migrating::render(&own, &json!({ "id": 3, "title": "Places" }))
                .unwrap()
                .render()
                .unwrap()
                .into_string();
            let breadcrumbs = laravel::resolve::<Breadcrumbs>().await.unwrap();
            let fallback = migrating::render(&breadcrumbs, &json!({ "id": 3, "title": "Places" }))
                .unwrap()
                .render()
                .unwrap()
                .into_string();
            let crumbs = breadcrumbs.generate(Some("photos.create"), &[]).unwrap();
            (full, fallback, crumbs)
        })
        .await;
    assert!(
        full.contains("<li class=\"breadcrumb-item\"><a href=\"/blog\">Blog</a></li>")
            && full.contains("<li class=\"breadcrumb-item active\" aria-current=\"page\">Places</li>"),
        "{full}"
    );
    assert!(
        fallback.contains("<li class=\"breadcrumb-item active\" aria-current=\"page\">Home</li>")
            && !fallback.contains("Places"),
        "{fallback}"
    );
    assert_eq!(
        crumbs
            .iter()
            .map(|crumb| crumb.title.as_str())
            .collect::<Vec<_>>(),
        ["Home", "Photos", "New"]
    );
}

// --- home.toml ----------------------------------------------------------------------------------------------------

/// The landing page's Rust example.
fn home_example() -> Result<()> {
    let breadcrumbs = Breadcrumbs::new();
    breadcrumbs.for_("home", |trail: &mut Trail, _: &Params| {
        trail.push_link("Home", "/");
        Ok(())
    })?;
    breadcrumbs.for_("blog", |trail: &mut Trail, _: &Params| {
        trail.parent("home", &[])?.push_link("Blog", "/blog");
        Ok(())
    })?;

    let trail = breadcrumbs.generate(Some("blog"), &[])?;
    assert_eq!(trail[1].title, "Blog");
    Ok(())
}

#[test]
fn the_home_page_example_runs() {
    home_example().unwrap();
}
