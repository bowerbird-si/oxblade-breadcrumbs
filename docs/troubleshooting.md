# Troubleshooting

Diagnose oxblade-breadcrumbs failures by error message, cause and fix across routes, definitions and views.

Every message matches an `Error` variant listed in [Reference](reference.md#errors).

## The trail fails

### `Breadcrumb not found with name "app::http::handlers::photos::show"`

A call without a name looked for a definition named after the route's handler. The definition is `photos.show`,
and a name without `::` is never bound to a route.

Name it after the handler's module and function, `photos::show`, or pass the name in the call:
`breadcrumbs::render('photos.show', photo)`. [Route-bound breadcrumbs](route-bound.md#name-a-definition-after-its-handler)
has the rule.

### `The current route (app::pages::show) was not captured; add ShareCurrentRoute to its middleware group`

`Error::RouteNotCaptured`. The route matched, but `share_current_route` did not run for it: the route is
outside the `web` group, or a middleware before it rendered a view or ended the request.

Add the middleware to the group, first:

```rust
use oxblade_breadcrumbs::share_current_route;

fn routes(route: &mut laravel::routing::Router) {
    route.middleware(share_current_route).group(|route| {
        route.get("/photos/{photo}", show);
    });
}
```

A handler can capture its own route before it renders, with `capture_current_route(&request)`.

### `The current route (GET /contact) is not named`

`Error::UnnamedRoute`. The request matched a route without a handler, such as a view or a redirect route, so
it has no name to find a definition by.

Give the route a handler, or set `unnamed_route_exception` to `false` to get an empty trail there.

### `Breadcrumb not found with name "errors.404"`

A call without a name ran where no route is captured, and no definition has that name. Three places do
that: a request that matched no route, code outside a web request such as a console command or a queued
job, and a test that renders a view without a request.

On a 404 page, register `errors.404`, as [the cookbook](cookbook.md#a-404-page-with-its-trail) does.
Elsewhere, name the trail: `breadcrumbs.render(Some("home"), &[])`. `set_current_route` does nothing
there.

### `Breadcrumb name "home" has already been registered`

`Error::DuplicateBreadcrumb`, while the application boots. Two providers, or a provider and a test's
setup, register the same name.

Leave each name to one provider. A module prefixes its names with its own, as `admin::dashboard` does.

### `Breadcrumb "category" nests its parents deeper than 32 levels`

`Error::RecursionLimit`. `parent` calls a definition that calls it back, directly or through others, or a
chain of parents is longer than 32.

Break the cycle: the parent of a category page cannot be `category` itself without an end. Nest a
category under a fixed parent, such as the index page, and add the nested ones with `push_link`, as
[Call a parent](defining-breadcrumbs.md#call-a-parent) shows.

### `Breadcrumb views were rendered more than 8 levels deep`

`Error::NestedRenderLimit`. A view that `breadcrumbs::render` or `breadcrumbs::view` renders calls the
same helper again, directly or through another view.

Do not render breadcrumbs from a view named in a `breadcrumbs::` helper. Render the trail once, in the
layout or the page, and give the custom view only the loop.

## A parameter fails

### `Breadcrumb parameter 0 is not a string`

`Error::NotAString`. The definition calls `params.string(0)`, and the parameter is something else: often a
record passed as an object where the definition reads the route's `{photo}`, a string.

Read it with `params.typed::<Photo>(0)?` when the call passes a record, or pass `json!(photo.id.to_string())`
when the definition reads the route's parameter.

### `Breadcrumb parameter 1 is missing`

`Error::MissingParameter`. The call passed fewer parameters than the definition reads. An optional route
parameter that the request left out is not missing: it is `null`.

Check with `params.get(1)` before you read an optional one.

### `Breadcrumb parameter 0 could not be used: invalid type: string "7", expected struct Photo`

`Error::WrongParameter`. The parameter's JSON does not fit the type `typed` asks for. On a route-bound
call the parameters are the route's, as strings: `"7"` is not a `Photo`.

A definition bound to a route reads strings. Load the record in the handler and pass it to a call that
names the trail: [Category and photo pages](cookbook.md#category-and-photo-pages).

## The view fails

### `Breadcrumbs view not specified (set the breadcrumbs view)`

`Error::ViewNotSet`. `render` was called while the configured view is `""` or `"0"`.

Set `view` in the configuration to a bundled view or one of your own, or call `view` with the name.

### The template fails on a `breadcrumbs::` call

`BreadcrumbsServiceProvider` is missing, so the helpers are not registered.

Add it, and `oxblade_laravel::BladeServiceProvider`, to the application's providers:
[Getting started](getting-started.md#set-up-the-application).

### The 404 page shows the framework's error page

With `app.debug` on, as it is in tests and development, the framework shows its own error page instead of
`errors::404`. Turn debugging off to see the view.

## The trail is not what you expected

### Nothing prints

- The trail is empty: the definition pushed nothing, or the route had no definition and
  `missing_route_bound_breadcrumb_exception` is `false`. Every bundled view prints an empty string then.
- The override of `set_current_route` points elsewhere, or was set outside a web request, where it does
  nothing.

`breadcrumbs::generate().len()` in the template shows how many breadcrumbs there are.

### `set_current_route` seems ignored

It lasts for the web request it was set in, and does nothing in a console command, a queued job, a test or
any other code outside a web request: there, pass the name to the call. Its name is looked up as it is
given, as PHP looks it up: `set_current_route("unregistered::home", &[])` fails with
`Error::InvalidBreadcrumb` even when `home` is registered.

### The HTML has blank lines and odd indentation

The bundled views are translations of the PHP package's templates, whitespace included, so their output
matches PHP's byte for byte. A browser ignores it. For different markup, write a view of your own.

### The JSON-LD differs from PHP's

`<` and `>` are written as `\u003C` and `\u003E` here, so that a title cannot change how the browser parses
the page. A search engine reads both the same way.

### JSON-LD names the application's home page for a breadcrumb without a URL

The request's URL did not reach the view. It reaches every view that renders while a request is handled
inside the `web` group, an error page included. It does not reach a 404 page, where no route ran the
middleware, a test, a command, or a task that runs under the application's context and no request: there
a breadcrumb without a URL gets the application's origin, and PHP would name the request. In code with no
application context at all, `laravel::url::to` panics instead: run such code under `Application::scope`.

Give the breadcrumb a URL, or capture the route by hand with `capture_current_route(&request)`, which keeps
the URL for the request.

### The page shows another route's trail

One handler behind two routes gets one trail: the definition with the longest name that matches the
handler. When the pages need different trails, pass the name with `breadcrumbs.render(Some("name"), &[])`
or `set_current_route`.
