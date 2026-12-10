# Route-bound breadcrumbs

A call without a name takes its name and parameters from the route that matched the request, so a layout renders
the right trail for every page with one line. This page shows how a definition is matched to a route, how the
route reaches the package, and what happens when no route or no definition matches.

With the middleware below in place, a layout needs one line and every page gets its own trail:

```blade
{{ breadcrumbs::render() }}
```

## Name a definition after its handler

Laravel for Rust has no separate route names: a route is identified by the path of its handler function. A
definition matches the current route when its name is that path, or a module suffix of it after a `::` that
keeps a `::` of its own. The handler `show` of a module `photos` has a path such as
`app::http::handlers::photos::show`, so either of these names finds it, and the longer one wins when both are
registered:

```rust
use oxblade_breadcrumbs::{Breadcrumbs, Error, Params, Trail};

fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
    breadcrumbs.for_("photos::show", |trail: &mut Trail, params: &Params| {
        let id = params.string(0)?;
        trail.parent("photos.index", &[])?.push_link(format!("Photo {id}"), format!("/photos/{id}"));
        Ok(())
    })
}
```

A name without `::` of its own, such as `show`, is never bound to a route, not even when it is the last part
of a handler's path: adding it cannot change the trail of another page. Use such names for calls that name the
trail explicitly.

A handler that serves two routes gets one trail, and a fallback route is named by its handler too. PHP gives each
route its own name; see [Migrating from PHP](migrating-from-php.md#route-names).

## Pass the route's parameters

The definition receives the route's parameters in the order of its pattern: the domain's first, then the URI's.
An optional parameter the request left out is `null`:

```rust
use oxblade_breadcrumbs::{Error, Params, Trail};

fn list(trail: &mut Trail, params: &Params<'_>) -> Result<(), Error> {
    let category = params.string(0)?.to_owned();
    let page = params.get(1).and_then(serde_json::Value::as_u64).unwrap_or(1);
    trail.push_link(format!("{category}, page {page}"), format!("/photos/{category}?page={page}"));
    Ok(())
}
```

For `/photos/{category}/{page?}`, a request to `/photos/nature` gives `["nature", null]`.

A bound model is not among them: Laravel for Rust keeps models on the handler, not on the route. A handler
that loads one can still make a named call, as [Pass a parameter](#pass-a-parameter) shows.

## Capture the route

A view renders after the handler has run, and nothing in a template can read the matched route on its own. The
middleware `share_current_route` stores the route when a request enters a route. `BreadcrumbsServiceProvider`
appends it to the `web` group. A route in another group needs it too:

```rust
use oxblade_breadcrumbs::share_current_route;

fn routes(route: &mut laravel::routing::Router) {
    route.middleware(share_current_route).group(|route| {
        route.get("/photos/{photo}", photos::show);
    });
}
```

`photos::show` is the handler of the photo page, and its definition carries the same name.

The middleware keeps what a route-bound call needs, in the hidden context: the handler's path, the route's
parameters when a definition is bound to that handler, and the method and the URI pattern of a route without a
handler. The framework copies hidden values into the payloads of the jobs a request dispatches, so nothing
else is kept: the request's URL stays with the request. A definition registered while the request runs,
after the middleware, still gets the route's parameters: they are read from the request then, and nothing
more is stored. [Security](security.md) has the detail.


A handler can also capture its own route, before rendering:

```rust
use laravel::container::Inject;
use laravel::http::Request;
use oxblade_breadcrumbs::{Breadcrumbs, capture_current_route};

async fn show(breadcrumbs: Inject<Breadcrumbs>, request: Request) -> laravel::Result<laravel::view::Html> {
    capture_current_route(&request);
    breadcrumbs.render(None, &[])?.render()
}
```

`Request` reads the request body, so it must be the last argument of a handler. An injected service such
as `Inject<Breadcrumbs>` comes before it.

Capturing by hand keeps everything, the request's full URL included, in the hidden context, so the jobs that
request dispatches carry it.


Without a captured route, a route-bound call on a route that did match fails with `Error::RouteNotCaptured`,
whose message names the handler and the middleware. Place `share_current_route` before any middleware that
renders a view.

## Pass a parameter

A handler that loads a model can still make a named call. Pass what the definition reads; `photos::show` reads the route's parameter, a string:

```rust
use laravel::container::Inject;
use laravel::http::Request;
use oxblade_breadcrumbs::Breadcrumbs;
use serde_json::json;

async fn show(breadcrumbs: Inject<Breadcrumbs>, request: Request) -> laravel::Result<laravel::view::View> {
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
```

`nest` attaches the rendered trail to the page as trusted markup, so the view prints it with `{{ trail }}`.

## When no route or no definition matches

| The request | The call without a name | With the switch off |
| --- | --- | --- |
| Matched no route, as on a 404 page | takes the name `errors.404` | the same |
| Matched a route without a handler, such as a redirect | fails with `Error::UnnamedRoute` | renders nothing |
| Has a route, but no definition matches it | fails with `Error::InvalidBreadcrumb` | renders nothing |

"Renders nothing" gives an empty trail, so the bundled views print an empty string; the JSON-LD view prints an
empty list. The switches are `unnamed_route_exception` and `missing_route_bound_breadcrumb_exception` in
[Reference](reference.md).

## Override the route

`set_current_route` makes route-bound calls use a name and parameters of your choosing, until the end of the
request or a call to `clear_current_route`:

```rust
use oxblade_breadcrumbs::Breadcrumbs;

fn preview(breadcrumbs: &Breadcrumbs, id: &str) {
    breadcrumbs.set_current_route("photos::show", &[serde_json::json!(id)]);
    // ... every route-bound call of this request renders `photos::show`
    breadcrumbs.clear_current_route();
}
```

The name is looked up as it is given: no module suffix applies to it. The override lasts for the web request it
was set in, and does nothing in a command, a job or a test: pass the name to the call there. PHP keeps it until
it is cleared, also across requests of the same process.

## Next

[Views](views.md) shows the bundled views, your own view and JSON-LD.

[Cookbook](cookbook.md) puts this to work, with one layout for every page.
