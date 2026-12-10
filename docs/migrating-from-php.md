# Migrating from PHP

Each call, configuration key and exception of diglactic/laravel-breadcrumbs, mapped to this crate, with
the 19 abilities that differ on purpose and the traps to watch.

The crate follows [diglactic/laravel-breadcrumbs](https://github.com/diglactic/laravel-breadcrumbs)
10.1.0. The trail it builds is the same: 40 of the PHP package's 59 abilities behave as PHP does, each
proven against a fixture that PHP generated. The other 19 need a change in the application.

## Before and after

The definitions of the PHP package's README, in `routes/breadcrumbs.php`:

```php
use Diglactic\Breadcrumbs\Breadcrumbs;
use Diglactic\Breadcrumbs\Generator as BreadcrumbTrail;

// Home
Breadcrumbs::for('home', function (BreadcrumbTrail $trail) {
    $trail->push('Home', route('home'));
});

// Home > Blog
Breadcrumbs::for('blog', function (BreadcrumbTrail $trail) {
    $trail->parent('home');
    $trail->push('Blog', route('blog'));
});

// Home > Blog > [Category]
Breadcrumbs::for('category', function (BreadcrumbTrail $trail, $category) {
    $trail->parent('blog');
    $trail->push($category->title, route('category', $category));
});
```

And in a Blade view:

```blade
{{ Breadcrumbs::render('category', $category) }}
```

The same definitions in Rust, registered from a provider's `boot` as [Getting started](getting-started.md)
shows:

```rust
use oxblade_breadcrumbs::{Breadcrumbs, Error, Params, Trail};

#[derive(serde::Deserialize)]
struct Category {
    id: u64,
    title: String,
}

fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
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
```

```rust
/// Home > Blog > [Category]
fn category(trail: &mut Trail, params: &Params<'_>) -> Result<(), Error> {
    let category = params.typed::<Category>(0)?;
    trail.parent("blog", &[])?.push_link(category.title, format!("/categories/{}", category.id));
    Ok(())
}
```

And in the view:

```blade
{{ breadcrumbs::render('category', category) }}
```

Three things moved. `Breadcrumbs::for` is `for_`, because `for` is a Rust keyword. `route('home')` became a
path, because Laravel for Rust has no route names to build a URL from. The closure of `category` is a
function, so a provider can register it and a test can call it; an inline closure works as well.

## Calls

`Breadcrumbs` is PHP's `Manager`. In Rust every call returns a `Result`, and parameters are JSON values.

| PHP | Rust |
| --- | --- |
| `Breadcrumbs::for('home', $callback)` | `breadcrumbs.for_("home", callback)?` |
| `Breadcrumbs::before($callback)` | `breadcrumbs.before(callback)` |
| `Breadcrumbs::after($callback)` | `breadcrumbs.after(callback)` |
| `Breadcrumbs::generate()` | `breadcrumbs.generate(None, &[])?` |
| `Breadcrumbs::generate('category', $category)` | `breadcrumbs.generate(Some("category"), &[json!(category)])?` |
| `Breadcrumbs::view('partials.crumbs', 'category', $category)` | `breadcrumbs.view("partials.crumbs", Some("category"), &[json!(category)])?` |
| `Breadcrumbs::render()` | `breadcrumbs.render(None, &[])?` |
| `Breadcrumbs::render('category', $category)` | `breadcrumbs.render(Some("category"), &[json!(category)])?` |
| `Breadcrumbs::exists('category')` | `breadcrumbs.exists(Some("category"))` |
| `Breadcrumbs::exists()` | `breadcrumbs.exists(None)` |
| `Breadcrumbs::current()` | `breadcrumbs.current()?` |
| `Breadcrumbs::setCurrentRoute('category', $category)` | `breadcrumbs.set_current_route("category", &[json!(category)])` |
| `Breadcrumbs::clearCurrentRoute()` | `breadcrumbs.clear_current_route()` |
| `Breadcrumbs::macro()`, `mixin()`, `hasMacro()`, `flushMacros()` | [No macros](#no-macros) |

A callback receives the trail and the parameters:

| PHP closure | Rust closure |
| --- | --- |
| `function ($trail)` | `\|trail: &mut Trail, _: &Params\| { ..; Ok(()) }` |
| `function ($trail, $category)` | `\|trail: &mut Trail, params: &Params\| { let category = params.typed::<Category>(0)?; ..; Ok(()) }` |
| `$trail->push('Home')` | `trail.push("Home");` |
| `$trail->push('Home', '/')` | `trail.push_link("Home", "/");` |
| `$trail->push('Home', '/', ['icon' => 'home.png'])` | `trail.push_with("Home", Some("/".to_owned()), [("icon", json!("home.png"))]);` |
| `$trail->parent('blog')` | `trail.parent("blog", &[])?;` |
| `$trail->parent('category', $category)` | `trail.parent("category", &[json!(category)])?;` |

`generate` returns a `Vec<Breadcrumb>` where PHP returns a `Collection`. PHP's
`Breadcrumbs::generate()->where('current', '!==', false)->last()` is `breadcrumbs.current()?`.

To recover from one error, match its variant:

```rust
use oxblade_breadcrumbs::{Breadcrumbs, Error};

fn render(breadcrumbs: &Breadcrumbs, category: &serde_json::Value) -> Result<laravel::view::View, Error> {
    match breadcrumbs.render(Some("category"), std::slice::from_ref(category)) {
        Ok(view) => Ok(view),
        Err(Error::InvalidBreadcrumb { name, .. }) if name == "category" => breadcrumbs.render(Some("home"), &[]),
        Err(error) => Err(error),
    }
}
```

## Templates

The facade becomes the `breadcrumbs::` namespace. View data loses its `$`, and `->` becomes `.`:

| PHP Blade | oxblade |
| --- | --- |
| `{{ Breadcrumbs::render() }}` | `{{ breadcrumbs::render() }}` |
| `{{ Breadcrumbs::render('category', $category) }}` | `{{ breadcrumbs::render('category', category) }}` |
| `{{ Breadcrumbs::view('partials.crumbs', 'category', $category) }}` | `{{ breadcrumbs::view('partials.crumbs', 'category', category) }}` |
| `{{ Breadcrumbs::view('breadcrumbs::json-ld', 'category', $category) }}` | `{{ breadcrumbs::view('breadcrumbs::json-ld', 'category', category) }}` |
| `@include('partials.crumbs', ['breadcrumbs' => Breadcrumbs::generate('category', $category)])` | `{{ breadcrumbs::view('partials.crumbs', 'category', category) }}` |
| `Breadcrumbs::generate()` | `breadcrumbs::generate()`, a list with `.len()`, `.filter(..)` and the other list methods |
| `Breadcrumbs::exists('category')` | `breadcrumbs::exists('category')` |
| `Breadcrumbs::current()` | `breadcrumbs::current()`, an object or `null` |

A template file is `name.blade.html`, not `name.blade.php`. [Views](views.md) has the rest.

## Configuration keys

Set `BreadcrumbsConfig` in the application's configuration; [Reference](reference.md#configuration) lists
the defaults.

| PHP, in `config/breadcrumbs.php` | Rust |
| --- | --- |
| `'view' => 'breadcrumbs::bootstrap5'` | `BreadcrumbsConfig::view` |
| `'unnamed-route-exception' => true` | `BreadcrumbsConfig::unnamed_route_exception` |
| `'missing-route-bound-breadcrumb-exception' => true` | `BreadcrumbsConfig::missing_route_bound_breadcrumb_exception` |
| `'invalid-named-breadcrumb-exception' => true` | `BreadcrumbsConfig::invalid_named_breadcrumb_exception` |
| `'files' => [..]` | Nothing to load: definitions register from a provider's `boot`. |
| `'manager-class' => ..` | Nothing to swap: the registry is `Breadcrumbs`. |
| `'generator-class' => ..` | `Breadcrumbs::with_generator(..)` |

## Exceptions

| PHP | Rust |
| --- | --- |
| `DuplicateBreadcrumbException` | `Error::DuplicateBreadcrumb { name }` |
| `InvalidBreadcrumbException` | `Error::InvalidBreadcrumb { name, route_bound }` |
| `UnnamedRouteException` | `Error::UnnamedRoute { method, uri }` |
| `ViewNotSetException` | `Error::ViewNotSet` |
| `BaseException` | `oxblade_breadcrumbs::Error` |

The four messages are PHP's, with one [exception](#messages). `Error` also has variants for what Rust adds:
[Reference](reference.md#errors) lists them.

## Deliberate differences

Each of these is a `diverged` row in [`parity.toml`](https://github.com/bowerbird-si/oxblade-breadcrumbs/blob/main/parity.toml),
with a test that shows the port's behaviour.

### Route names

PHP names a route with `->name('posts.show')` and finds the trail by that name. Laravel for Rust has no
route names, so a definition matches a route by its handler's path, or by a module suffix of that path that
keeps a `::` of its own: `posts::show` finds the handler `show` of a module `posts`, while `show` alone is
for calls that name the trail. [Route-bound breadcrumbs](route-bound.md) has the rule.

What changes: one handler behind two routes gets one trail, a fallback route is named like any other, a
route without a handler has no name, and a missing definition is reported with the handler's path. When one
handler serves pages that need different trails, pass the name: `breadcrumbs.render(Some("posts.show"), ..)`
in the handler, or `set_current_route` in a middleware.

### Models are not on the route

PHP passes the models that route model binding resolved. A definition here receives the route's parameters
as strings: Laravel for Rust keeps a bound model on the handler, not on the route. Load the model in the
handler and pass it to a call that names the trail. [Category and photo pages](cookbook.md#category-and-photo-pages)
does that, and [Route-bound breadcrumbs](route-bound.md#pass-a-parameter) shows the other way.

### `setCurrentRoute` lasts for the request

PHP keeps the override until `clearCurrentRoute()` runs, across the requests of one process, and a test can
set it before `render()`. Here it lasts for the web request it was set in, so one request cannot change the
trail of another, and it does nothing in a command, a job or a test: there, pass the name to the call. Set it
again where each request needs it: a handler or a middleware. The name is looked up as it is given, as PHP
looks it up.

### JSON-LD escapes `<` and `>`

The `breadcrumbs::json-ld` view writes `<` and `>` as `\u003C` and `\u003E`. PHP writes them as they are,
so a title with a comment opener changes how the browser parses the rest of the page. Nothing to change:
the document means the same to a search engine.

### The request's URL does not reach every view

PHP's `Request::fullUrl()` names the request wherever a view renders. Here the request's URL reaches JSON-LD
while a request is handled inside the `web` group, an error page included, and on a route captured with
`capture_current_route`. It is kept out of the hidden context, which the framework copies into queued jobs.
On a 404 page, in a command, in a test or in a task that runs under the application's context and no
request, a breadcrumb without a URL names the application's origin. Code with no application context
cannot name it: `laravel::url::to` panics there. Give such a breadcrumb a URL, or capture the route by hand.

### A long chain of `parent` stops with an error

Parents may nest 32 levels deep, a cycle or not; deeper, `Error::RecursionLimit` names the definition. PHP
recurses until it runs out of memory on a cycle. A real trail is never that deep.

### No macros

The `Manager` of PHP is macroable: `macro`, `mixin`, `hasMacro` and `flushMacros` add methods to it at
runtime. Rust cannot add methods to a type at runtime, so write a function that takes the registry. This
one stands for the `Breadcrumbs::resource($name, $title)` example of the PHP package's README:

```rust
use oxblade_breadcrumbs::{Breadcrumbs, Params, Result, Trail};

fn resource(breadcrumbs: &Breadcrumbs, name: &str, title: &str) -> Result<()> {
    let (name, title) = (name.to_owned(), title.to_owned());
    let index = format!("{name}.index");

    // Home > [Title]
    breadcrumbs.for_(&index, {
        let name = name.clone();
        move |trail: &mut Trail, _: &Params| {
            trail.parent("home", &[])?.push_link(title.as_str(), format!("/{name}"));
            Ok(())
        }
    })?;

    // Home > [Title] > New
    breadcrumbs.for_(&format!("{name}.create"), move |trail: &mut Trail, _: &Params| {
        trail.parent(&index, &[])?.push_link("New", format!("/{name}/create"));
        Ok(())
    })
}
```

### The view cannot change at runtime

`Config::set('breadcrumbs.view', ..)` has no equivalent: the configuration is fixed after the application
boots. Set `view` in the configuration, or choose a view per call with `breadcrumbs.view(view, ..)`.

### No files or classes to load

`breadcrumbs.files`, `manager-class` and `generator-class` name PHP files and classes. Definitions are
Rust code that a provider registers in its `boot`, split over as many functions or modules as you like. The
registry is `Breadcrumbs`, and a generator is given at construction with `Breadcrumbs::with_generator`, in
[Replace the generator](defining-breadcrumbs.md#replace-the-generator). A generator here returns
breadcrumbs, not an arbitrary collection.

### The provider

| PHP | Here |
| --- | --- |
| Composer's `extra.laravel` registers the provider and the `Breadcrumbs` alias | The application adds `BreadcrumbsServiceProvider` to its providers and takes the registry with `Inject<Breadcrumbs>`. |
| The provider is deferred: the definition files load when the `Manager` is first resolved | Nothing waits: a provider registers its definitions when it boots. |
| `vendor:publish --tag=breadcrumbs-config` writes `config/breadcrumbs.php` | Set `BreadcrumbsConfig` in the application's configuration. |
| `vendor:publish --tag=breadcrumbs-views` copies the views | Put a file with a bundled view's name in `resources/views/vendor/breadcrumbs/`. |
| `ServiceProvider::registerBreadcrumbs()` loads the files | There is no loader: each provider calls `for_` for its own definitions. |
| A child class of the provider overrides `registerBreadcrumbs()` | An application provider that boots later registers its own definitions. |

[Definitions from a second module or package](cookbook.md#definitions-from-a-second-module-or-package) has
the last two in a recipe.

### Messages

`ViewNotSetException`'s message names `config/breadcrumbs.php`; `Error::ViewNotSet` says to set the
breadcrumbs view, because that file does not exist here. The PHP exceptions offer solutions for the Ignition
error page; Laravel for Rust has no Ignition, so the errors carry none.

## Migration traps

- **`for` is a keyword.** The call is `for_`.
- **A definition is synchronous.** It runs while a view renders, so it cannot `await`: no database, no
  HTTP. Load what it needs in the handler and pass it as a parameter, or store it in the request's context
  with `laravel::context::add_hidden`.
- **Parameters are JSON.** A route parameter is a string, `"7"`. A number you pass is a number, and
  `params.string(0)` rejects it with `Error::NotAString`: read it with `typed`, or pass text. PHP turns an
  integer into text when a closure interpolates it.
- **An optional route parameter is `null`, not missing.** Check `params.get(1)` before reading it.
- **Custom data keeps PHP's rules.** A key named `title` or `url` is overwritten by the arguments, and a key
  that is an integer, such as `"2"`, is numbered from zero.
- **Route-bound calls need the middleware.** `share_current_route` is in the `web` group. A route in
  another group fails with `Error::RouteNotCaptured`, whose message names the handler.
- **`breadcrumbs::current()` is route-bound too.** It takes no name, as in PHP.
- **An empty trail prints nothing** in the bundled views. The JSON-LD view prints an empty list.
- **A 404 page takes the name `errors.404`.** Register a definition with that name, and call
  `breadcrumbs::render()` from the error page's view.
- **Queued jobs carry a little of the request.** The framework copies hidden context values into the
  payloads of the jobs a request dispatches, and the package keeps the matched route there. That is the
  handler's path, and the route's parameters when a definition is bound to it. The request's URL is kept
  out of it. [Security](security.md) says what to mind, and `capture_current_route` is the one call that
  keeps the URL too.
