# Cookbook

Complete recipes for what an application ships: nested record pages, one layout for every page, a paginated
list, a view of your own and definitions that come from a second module.

## Category and photo pages

**Goal.** A photo belongs to a category. Its page shows Home > Photos > Places > Harbour, with every name and
link taken from the record, and it gives search engines the same trail as JSON-LD.

**Setup.** [Getting started](getting-started.md): the crate, the three providers, and the `define` below
called from a provider's `boot`.

The records:

```rust
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Category {
    id: u64,
    title: String,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Photo {
    id: u64,
    title: String,
    category: Category,
}
```

The definitions:

```rust
use oxblade_breadcrumbs::{Breadcrumbs, Error, Params, Trail};
use serde_json::json;

fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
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
fn photo(trail: &mut Trail, params: &Params<'_>) -> Result<(), Error> {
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
```

The page handler loads the record and gives it to the view:

```rust
use laravel::http::Request;
use laravel::view::View;

async fn show(request: Request) -> laravel::Result<View> {
    let id = request.route_as::<u64>("photo")?;
    let photo = load(id).await?;
    Ok(laravel::view::view("photos.show", json!({ "photo": photo })))
}
```

The view prints the trail for readers in the body and for search engines in the head:

```blade
{{-- resources/views/photos/show.blade.html --}}
<head>
    {{ breadcrumbs::view('breadcrumbs::json-ld', 'photos.show', photo) }}
</head>
<body>
    {{ breadcrumbs::render('photos.show', photo) }}
</body>
```

A request to `/photos/7` shows Home, Photos and Places as links and Harbour as the current page, and the
JSON-LD names Harbour with the photo's image.

**How it works and pitfalls.**

- `parent` passes its parameters to the other definition. `photos.category` reads the photo's category from
  its first parameter, as `parent('photos.category', $category)` does in PHP.
- Each helper generates the trail again. That is cheap, and a definition must not do I/O anyway, because it
  runs while the view renders: `load` stays in the handler.
- `image` is the one data key the JSON-LD view reads. A breadcrumb without a URL takes the request's full
  URL there.
- A category page renders `breadcrumbs::render('photos.category', category)` and stops at Places.
- `{{ }}` escapes titles and URLs. Check that a URL from a record has a scheme you allow before you print it;
  see [Security](security.md).

## One layout for every page

**Goal.** One line in the layout gives every page its trail. A page whose handler has no definition shows
none, instead of failing.

**Setup.** The routes are in the `web` group, where `share_current_route` runs, and each definition carries
the name of the handler that serves its page: [Route-bound breadcrumbs](route-bound.md).

```rust
use oxblade_breadcrumbs::{Breadcrumbs, Error, Params, Trail};

fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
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
```

The handlers of the `pages` module:

```rust
use laravel::http::Request;
use laravel::view::View;
use serde_json::json;

mod pages {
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
```

The layout and the page view they share:

```blade
{{-- resources/views/layouts/app.blade.html --}}
<!doctype html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <title>@yield('title')</title>
</head>
<body>
    {{ breadcrumbs::render() }}
    <main>@yield('content')</main>
</body>
</html>
```

```blade
{{-- resources/views/page.blade.html --}}
@extends('layouts.app')

@section('title', title)

@section('content')
    <h1>{{ title }}</h1>
@endsection
```

The routes:

```rust
fn routes(route: &mut laravel::routing::Router) {
    route.get("/", pages::index);
    route.get("/photos", pages::photos);
    route.get("/photos/{photo}", pages::photo);
    route.get("/about", pages::about);
    route.fallback(pages::not_found);
}
```

By default a route without a matching definition fails. Turn that into an empty trail:

```rust
use oxblade_breadcrumbs::BreadcrumbsConfig;

let builder = laravel::Application::configure().with_config(|config, _| {
    config.set(BreadcrumbsConfig {
        missing_route_bound_breadcrumb_exception: false,
        ..BreadcrumbsConfig::default()
    });
});
```

`/photos/7` then shows Home, Photos and Photo 7, the last as the current page. `/about`, whose handler has
no definition, shows the page without a trail. `/nowhere` reaches the fallback and shows Home > Not found.

**How it works and pitfalls.**

- A definition matches a route by name: `pages::photo` finds the handler `photo` of the module `pages`,
  whatever its full path. One handler behind two routes gets one trail.
- The route's parameters arrive as strings, in the order of its pattern: `params.string(0)` is `{photo}`.
- The switch is read at each call. With its default, `true`, `/about` fails with `Error::InvalidBreadcrumb`.
- An empty trail prints nothing in every bundled view, so the layout needs no condition. The JSON-LD view is
  the exception: it prints an empty list.
- The layout renders after the handler. The helper reads what `share_current_route` stored when the request
  entered the `web` group, so a page in another group needs that middleware too.

## A 404 page with its trail

**Goal.** The page a visitor gets for an address that matches no route shows Home > Page not found, in
the layout of every other page.

**Setup.** The layout and its `{{ breadcrumbs::render() }}` from the previous recipe.

A request that matched no route takes the name `errors.404`:

```rust
use oxblade_breadcrumbs::{Breadcrumbs, Error, Params, Trail};

fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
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
```

The framework renders `errors::404` when no route matches:

```blade
{{-- resources/views/errors/404.blade.html --}}
@extends('layouts.app')

@section('title', 'Page not found')

@section('content')
    <h1>Page not found</h1>
    <p><a href="/">Back to the home page</a></p>
@endsection
```

A request to `/nowhere` answers 404 and shows Home and Page not found.

**How it works and pitfalls.**

- No middleware runs for a request that matched no route, so nothing captures one. The package then takes
  the name `errors.404`, as PHP does.
- With `app.debug` on, as it is while developing and in tests, the framework shows its own error page
  instead of `errors::404`. Look at the page with debugging off.
- The same name is taken outside a web request, in a console command or a queued job.

## A paginated list

**Goal.** `/photos?page=2` shows Home > Photos > Page 2, while the page title stays "Photos", because
`breadcrumbs::current()` skips a breadcrumb whose `current` data is `false`.

**Setup.** A route in the `web` group and a definition named after its handler, as in the previous recipe.

```rust
use oxblade_breadcrumbs::{Breadcrumbs, Error, Params, Trail};
use serde_json::json;

fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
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
```

The handler reads the page number and leaves it where the hook finds it:

```rust
use laravel::http::Request;
use laravel::view::View;

mod pages {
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

fn routes(route: &mut laravel::routing::Router) {
    route.get("/photos", pages::index);
}
```

The view puts the current page's title in `<title>` and the trail in the body:

```blade
{{-- resources/views/photos/index.blade.html --}}
<head>
    <title>
        @if (breadcrumbs::current().is_some())
            {{ breadcrumbs::current().title }} –
        @endif
        Demo
    </title>
</head>
<body>
    {{ breadcrumbs::render() }}
</body>
```

**How it works and pitfalls.**

- PHP's README reads `request('page')` inside the hook. Here a hook runs while the view renders,
  synchronously, so it cannot await the request: the handler stores the number with
  `laravel::context::add_hidden` and the hook reads it with `get_hidden`.
- The bundled views mark the last breadcrumb as the current page, so the visible trail ends with Page 2, as
  it does in PHP. `current` only decides what `breadcrumbs::current()` returns.
- `breadcrumbs::current()` takes the trail of the current route, so the definition of the list is named after
  its handler, `pages::index`.
- `@if` needs a `bool`: `.is_some()` gives one.

## A view of your own as the default

**Goal.** The application's design, with a `›` between the pages, wherever `breadcrumbs::render()` is
called, without editing each page.

**Setup.** [Getting started](getting-started.md).

```rust
use oxblade_breadcrumbs::{Breadcrumbs, Error, Params, Trail};

fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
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
```

A view receives the trail as `breadcrumbs`:

```blade
{{-- resources/views/partials/crumbs.blade.html --}}
@unless (breadcrumbs.is_empty())
    <nav class="crumbs" aria-label="Breadcrumb">
        @foreach (crumb in breadcrumbs)
            @unless (loop.first)
                <span aria-hidden="true">›</span>
            @endunless
            @if (php::boolval(crumb.url) && !loop.last)
                <a href="{{ crumb.url }}">{{ crumb.title }}</a>
            @else
                <span aria-current="page">{{ crumb.title }}</span>
            @endif
        @endforeach
    </nav>
@endunless
```

Name it in the configuration, and every page can drop the name of a view:

```rust
use oxblade_breadcrumbs::BreadcrumbsConfig;

let builder = laravel::Application::configure().with_config(|config, _| {
    config.set(BreadcrumbsConfig {
        view: "partials.crumbs".to_owned(),
        ..BreadcrumbsConfig::default()
    });
});
```

```blade
{{-- resources/views/page.blade.html --}}
<body>
    {{ breadcrumbs::render('photos') }}
</body>
```

For Home > Photos this prints a link to Home, a `›`, and Photos as the current page.

**How it works and pitfalls.**

- `view` is the name `breadcrumbs::render()` uses. A call that wants another view still has
  `breadcrumbs::view`.
- To replace a bundled view instead of choosing your own, put a file with its name in
  `resources/views/vendor/breadcrumbs/`: every `breadcrumbs::bootstrap5` then resolves to your file.
- `php::boolval` is PHP's truthiness: a missing URL, `""` and `"0"` do not link.
- The `@unless` keeps an empty trail from printing an empty `nav`.

## Definitions from a second module or package

**Goal.** The administration module ships its pages and their breadcrumbs in a provider of its own, and its
trail starts with the site's Home.

**Setup.** [Getting started](getting-started.md).

```rust
use laravel::foundation::ServiceProvider;
use oxblade_breadcrumbs::{Breadcrumbs, Params, Trail};

/// The administration module's provider registers its own definitions.
struct AdminDefinitions;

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
```

`home` comes from the site's provider, which may boot later:

```rust
.with_providers(|providers| {
    providers
        .add(BreadcrumbsServiceProvider::new())
        .add(AdminDefinitions)
        .add(SiteDefinitions)
        .add(BladeServiceProvider::new(|_| BladeEngine::new()));
})
```

**How it works and pitfalls.**

- Every provider resolves the same `Breadcrumbs`, the one `BreadcrumbsServiceProvider` registers.
- A parent is looked up when a trail is generated, not when a definition is registered, so providers register
  in any order.
- A name registered twice fails with `Error::DuplicateBreadcrumb` while the application boots. A module
  prefixes its names with its own, as `admin::dashboard` does, which is also the name its route needs.

## Next

[Reference](reference.md) lists the configuration, the errors and the helpers.
