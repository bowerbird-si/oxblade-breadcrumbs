# Reference

Reference tables for oxblade-breadcrumbs configuration, Rust APIs, template helpers, `Error` variants and depth limits.

Full signatures are on [`oxblade_breadcrumbs` on docs.rs](https://docs.rs/oxblade-breadcrumbs).

## Configuration

The provider registers the defaults. Replace them in the application's configuration, before it boots:

```rust
use oxblade_breadcrumbs::BreadcrumbsConfig;

let builder = laravel::Application::configure().with_config(|config, _| {
    config.set(BreadcrumbsConfig {
        view: "breadcrumbs::tailwind".to_owned(),
        ..BreadcrumbsConfig::default()
    });
});
```

| Key | Default | PHP's `config/breadcrumbs.php` key | What it decides |
| --- | --- | --- | --- |
| `view` | `"breadcrumbs::bootstrap5"` | `view` | The view `render` uses. `""` and `"0"` make `render` fail with `Error::ViewNotSet`. |
| `unnamed_route_exception` | `true` | `unnamed-route-exception` | A call without a name on a route that has no handler: `true` fails with `Error::UnnamedRoute`, `false` gives an empty trail. |
| `missing_route_bound_breadcrumb_exception` | `true` | `missing-route-bound-breadcrumb-exception` | A call without a name on a route whose handler has no definition, or whose definition lacks a parent: `true` fails with `Error::InvalidBreadcrumb`, `false` gives an empty trail. |
| `invalid_named_breadcrumb_exception` | `true` | `invalid-named-breadcrumb-exception` | A call with a name that no definition has, or whose definition lacks a parent: `true` fails with `Error::InvalidBreadcrumb`, `false` gives an empty trail. |

PHP has three more keys, for files and classes to load. They have no equivalent here:
[Migrating from PHP](migrating-from-php.md#configuration-keys).

## The registry

`Breadcrumbs` is PHP's `Manager`. A provider takes it with `app.resolve::<Breadcrumbs>().await?`, a handler
with `Inject<Breadcrumbs>`. A clone shares the definitions, the hooks and the generator.

| Call | PHP | What it does |
| --- | --- | --- |
| `for_(name, definition)` | `Breadcrumbs::for` | Registers what one page adds to a trail. |
| `before(hook)`, `after(hook)` | `Breadcrumbs::before`, `after` | Registers a closure that runs around every trail. |
| `definitions()` | | The definitions and hooks of this moment. |
| `exists(name)` | `Breadcrumbs::exists` | Whether a definition has the name. `None` asks about the current route. |
| `generate(name, params)` | `Breadcrumbs::generate` | Builds the trail: a `Vec<Breadcrumb>`. |
| `view(view, name, params)` | `Breadcrumbs::view` | Makes a view of the trail with the view named. |
| `render(name, params)` | `Breadcrumbs::render` | Makes a view of the trail with the configured view. |
| `current()` | `Breadcrumbs::current` | The last breadcrumb whose `current` data is not `false`. |
| `set_current_route(name, params)` | `Breadcrumbs::setCurrentRoute` | Makes calls without a name use this name and these parameters, for the rest of the web request. The name is looked up as it is given; outside a web request, the call does nothing. |
| `clear_current_route()` | `Breadcrumbs::clearCurrentRoute` | Ends the override. |

`name` is `Option<&str>`: `None` takes the name and the parameters from the current route and ignores
`params`. Parameters are `&[serde_json::Value]`. [Defining breadcrumbs](defining-breadcrumbs.md) shows
each call in context.

## Trail and parameters

A definition receives `&mut Trail` and `&Params`. [Defining breadcrumbs](defining-breadcrumbs.md) has the
examples.

| On a trail | PHP's `Generator` | Adds |
| --- | --- | --- |
| `push(title)` | `push($title)` | A breadcrumb without a link. |
| `push_link(title, url)` | `push($title, $url)` | A linked breadcrumb. |
| `push_with(title, url, data)` | `push($title, $url, $data)` | A breadcrumb with custom data. |
| `parent(name, params)` | `parent($name, ...$params)` | Another definition's breadcrumbs, first. |
| `crumbs()` | | The breadcrumbs added so far. |

| On parameters | Returns | Fails with |
| --- | --- | --- |
| `get(index)` | The value, or `None` | never |
| `value(index)` | The value | `Error::MissingParameter` |
| `string(index)` | A string | `Error::MissingParameter`, `Error::NotAString` |
| `typed::<T>(index)` | `T`, deserialized | `Error::MissingParameter`, `Error::WrongParameter` |

A `Breadcrumb` has `title`, `url` and `data`. To a view it is an object with the same fields as in PHP: the
custom data in its order, and `title` and `url` after it, or in the place of data keys of the same name.

## Template helpers

They stand for PHP's `Breadcrumbs::` facade and work in any oxblade template:

| Helper | Returns | PHP |
| --- | --- | --- |
| `breadcrumbs::render(name?, params..)` | The HTML of the configured view | `Breadcrumbs::render` |
| `breadcrumbs::view(view, name?, params..)` | The HTML of the view named | `Breadcrumbs::view` |
| `breadcrumbs::generate(name?, params..)` | The trail as a list of objects | `Breadcrumbs::generate` |
| `breadcrumbs::exists(name?)` | A `bool` | `Breadcrumbs::exists` |
| `breadcrumbs::current()` | The current breadcrumb, or `null` | `Breadcrumbs::current` |
| `breadcrumbs::json_ld(breadcrumbs)` | The JSON-LD document of a trail, for a `<script type="application/ld+json">` element | the `breadcrumbs::json-ld` view |

The first argument is the trail's name, or `null` for the current route; the rest are its parameters. The
two that render a view return trusted HTML, which `{{ }}` prints as it is. A helper that fails stops the
template with the [error's](#errors) message.

`breadcrumbs::view` renders any view the application can resolve and returns what it prints as trusted
HTML. Keep the view names a template passes fixed; see [Security](security.md).

## Errors

Every call returns `oxblade_breadcrumbs::Result`. The first four variants are the PHP package's exceptions
and carry their messages; the others are what Rust adds.

| `Error::` | PHP's exception | When |
| --- | --- | --- |
| `DuplicateBreadcrumb { name }` | `DuplicateBreadcrumbException` | `for_` was given a registered name. |
| `InvalidBreadcrumb { name, route_bound }` | `InvalidBreadcrumbException` | No definition has the name, or a parent's name. `route_bound` tells whether the call took its name from the route. |
| `UnnamedRoute { method, uri }` | `UnnamedRouteException` | A call without a name on a route that has no handler. |
| `ViewNotSet` | `ViewNotSetException` | `render` was called while the configured view is `""` or `"0"`. |
| `RecursionLimit { name }` | | A definition's parents nest deeper than [`MAX_PARENT_DEPTH`](#limits). |
| `MissingParameter { index }` | | A definition read a parameter the call did not supply. |
| `NotAString { index }` | | `string` was called on a parameter that is not one. |
| `WrongParameter { index, message }` | | `typed` could not turn the parameter into the type. |
| `Callback(error)` | | A definition or a hook returned an error of its own, wrapped in `Callback`. |
| `Framework(error)` | | The framework failed, for example while rendering a view. |
| `Encode(error)` | | JSON could not be encoded. |
| `NestedRenderLimit` | | The template helpers rendered views more than [`MAX_NESTED_RENDERS`](#limits) levels deep. |
| `RouteNotCaptured { handler }` | | A route matched, but [`share_current_route`](#provider-and-middleware) did not run for it. |

The enum is `#[non_exhaustive]`: match other variants with a final `_` arm.

## Limits

| Constant | Value | Reached |
| --- | --- | --- |
| `MAX_PARENT_DEPTH` | 32 | `Error::RecursionLimit`. PHP has no limit and runs out of memory on a cycle. |
| `MAX_NESTED_RENDERS` | 8 | `Error::NestedRenderLimit`, when a view rendered by a helper renders another. |

Nothing limits how many breadcrumbs one definition pushes, as in PHP.

## Provider and middleware

| Item | What it does |
| --- | --- |
| `BreadcrumbsServiceProvider::new()` | Registers a provider with an empty registry and the default generator. |
| `BreadcrumbsServiceProvider::with_breadcrumbs(registry)` | Registers one built with `Breadcrumbs::new` or `Breadcrumbs::with_generator`. |
| `share_current_route` | The middleware that keeps the matched route: its handler's path, its parameters when a definition is bound to that handler, and the method and the URI pattern of a route without a handler. The provider appends it to the `web` group; add it to a group of your own. |
| `capture_current_route(&request)` | The capture by hand, from a handler that takes `Request`: it keeps the route with its parameters and the request's full URL. |
| `parameter_names(domain, uri)` | The parameter names of a route pattern, in the order a request fills them. |
| `json_ld(breadcrumbs, full_url)` | The JSON-LD document of a trail, without a view. |
| `json_ld_of(breadcrumbs, full_url)` | The same for a trail held as JSON, as the `breadcrumbs::json_ld` helper builds it. |

The provider also registers the handle in the container, the `breadcrumbs::` views, the template helpers and
the configuration defaults.

## Where things live

| What | Where |
| --- | --- |
| The eight bundled views | `crates/oxblade-breadcrumbs/resources/views/`, as `breadcrumbs::<name>` |
| A view that replaces a bundled one | `resources/views/vendor/breadcrumbs/<name>.blade.html` in the application |
| The current route | A hidden value of the request's context, written by `share_current_route` and read only during a web request. Queued jobs carry it in their payloads. |
| The request's URL | With the request's handling only: not stored, and in no job payload. |

## Next

[Migrating from PHP](migrating-from-php.md) maps every call of the PHP package and lists what differs.
