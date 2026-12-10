# Defining breadcrumbs

A definition is a closure that adds one page's breadcrumbs to a trail, after the breadcrumbs of the pages above it.
This page shows how to register definitions with parents, parameters and custom data, and how hooks and a custom
generator change every trail.

A definition has a name and a closure. The closure receives a `Trail` and the parameters the call passed:

```rust
use oxblade_breadcrumbs::{Breadcrumbs, Error, Params, Trail};

fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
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
```

`for_` is PHP's `Breadcrumbs::for`; `for` is a Rust keyword. A name that is registered already fails with
`Error::DuplicateBreadcrumb`.

## Add a breadcrumb

A `Trail` has three ways to add the current page. Each returns the trail, so calls chain:

```rust
use oxblade_breadcrumbs::{Error, Params, Trail};

fn search(trail: &mut Trail, params: &Params<'_>) -> Result<(), Error> {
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
```

`push_with` is PHP's `push($title, $url, $data)`. A view receives each breadcrumb as an object with the custom
data, then `title` and `url`, so a template reads `breadcrumb.title`, `breadcrumb.url` and
`breadcrumb.icon`. As in PHP, a data key named `title` or `url` keeps its place and takes the argument's
value, and a key that is an integer, such as `"2"`, is numbered from zero in its order.

A breadcrumb without a URL, and a URL of `""` or `"0"`, is a page that does not link. The bundled views print it
as plain text.

## Call a parent

`parent` runs another definition on the same trail before the rest of this one, so its breadcrumbs come first.
A definition may then add as many breadcrumbs as it likes, and it may call itself for nested pages:

```rust
use oxblade_breadcrumbs::{Error, Params, Trail};

#[derive(serde::Deserialize)]
struct Category {
    id: u64,
    title: String,
}

#[derive(serde::Deserialize)]
struct Photo {
    id: u64,
    title: String,
    categories: Vec<Category>,
}

fn show(trail: &mut Trail, params: &Params<'_>) -> Result<(), Error> {
    let photo = params.typed::<Photo>(0)?;
    trail.parent("photos.index", &[])?;
    for category in &photo.categories {
        trail.push_link(category.title.clone(), format!("/categories/{}", category.id));
    }
    trail.push_link(photo.title, format!("/photos/{}", photo.id));
    Ok(())
}
```

`parent` returns `Error::InvalidBreadcrumb` when no definition has the name. A chain of parents deeper than 32
stops with `Error::RecursionLimit`: PHP runs until it runs out of memory on a cycle, where Rust would overflow
the stack.

## Read the parameters

Parameters are JSON values, whatever their source: the call's arguments, a template argument or the current
route. Read them by position:

```rust
use oxblade_breadcrumbs::{Error, Params};

fn read(params: &Params<'_>) -> Result<(String, serde_json::Value), Error> {
    let sort = params.string(1)?.to_owned(); // a string
    let raw = params.value(2)?.clone(); // any JSON value
    if let Some(page) = params.get(3) {
        // The call supplied a fourth parameter.
    }
    Ok((sort, raw))
}
```

| Call | Returns | Fails with |
| --- | --- | --- |
| `params.get(i)` | The value, or `None` | never |
| `params.value(i)` | The value | `Error::MissingParameter` |
| `params.string(i)` | A string | `Error::MissingParameter`, `Error::NotAString` |
| `params.typed::<T>(i)` | `T`, deserialized | `Error::MissingParameter`, `Error::WrongParameter` |

A parameter the current route left out is `null`, not missing: check `params.get(i)` before reading an optional
one. PHP converts an integer to a string when a closure interpolates it; here read numbers with `typed` or turn
them into text with `value`.

## Hooks

`before` and `after` register closures that run around every trail, as PHP's `Breadcrumbs::before` and `after`
do. A hook receives the trail only:

```rust
use oxblade_breadcrumbs::{Breadcrumbs, Trail};

fn hooks(breadcrumbs: &Breadcrumbs) {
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
```

A definition does no I/O: it runs while a view renders, synchronously. When a hook needs something from the
request, such as the page number above, read it in the handler and store it for the request with
`laravel::context::add_hidden`. Hooks run once around the whole trail: `before` first, then the definition and
its parents, then `after`.

## Replace the generator

The generator turns a definition into a trail. `TrailGenerator`, the default, runs the `before` hooks, the
definition and the `after` hooks on one trail. To change that, implement `Generator` and build the registry with
it, as PHP's `breadcrumbs.generator-class` does with a subclass:

```rust
use std::sync::Arc;

use oxblade_breadcrumbs::{
    Breadcrumb, Breadcrumbs, BreadcrumbsServiceProvider, Definitions, Error, Generator, Params,
    TrailGenerator,
};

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

let breadcrumbs = Breadcrumbs::with_generator(Arc::new(TitlesOnly));
let provider = BreadcrumbsServiceProvider::with_breadcrumbs(breadcrumbs);
```

A definition registered while a trail is being generated is not visible to `parent` in that trail, as in PHP:
the generator works with the definitions that existed when the trail started.

## Next

[Route-bound breadcrumbs](route-bound.md) shows how a page finds its trail from the current route, and
[Views](views.md) how to render one.
