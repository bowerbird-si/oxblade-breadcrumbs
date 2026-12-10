# Views

A view turns a trail into HTML. Eight views ship with the package, seven with PHP's exact output and one for
JSON-LD, which escapes `<` and `>`. You can also render a trail with a view of your own.

Every bundled view lives in the `breadcrumbs::` namespace and receives the trail as `breadcrumbs`, a list of
objects with `title`, `url` and any custom data.

| View | Markup | The last breadcrumb | A breadcrumb without a URL |
| --- | --- | --- | --- |
| `breadcrumbs::bootstrap5` (the default) | `<nav aria-label="breadcrumb"><ol class="breadcrumb">` | plain text, `active`, `aria-current="page"` | the same |
| `breadcrumbs::bootstrap4` | the same list without `aria-current` | plain text, `active` | the same |
| `breadcrumbs::bulma` | `<nav class="breadcrumb"><ul>` | a link when it has a URL, `is-active` | `is-active`, a link without `href` |
| `breadcrumbs::foundation6` | `<nav aria-label="You are here:"><ul class="breadcrumbs">` | `current`, with hidden text `Current:` | `disabled` |
| `breadcrumbs::materialize` | `<nav><div class="nav-wrapper">` | a `<span class="breadcrumb">` | the same |
| `breadcrumbs::tailwind` | `<nav class="container mx-auto"><ol>` with a `/` between items | plain text | plain text |
| `breadcrumbs::uikit` | `<ul class="uk-breadcrumb">` | a `<span>` | `uk-disabled` |
| `breadcrumbs::json-ld` | a `<script type="application/ld+json">` block | | |

A trail with no breadcrumbs renders an empty string, except JSON-LD, which renders an empty list.

## Choose a view

`render` uses the configured view and `view` takes the name of one:

```rust
use oxblade_breadcrumbs::{Breadcrumbs, Error};

fn render(breadcrumbs: &Breadcrumbs, params: &[serde_json::Value]) -> Result<laravel::view::View, Error> {
    breadcrumbs.view("breadcrumbs::tailwind", Some("photos.show"), params)
}
```

In a template:

```blade
{{ breadcrumbs::render('photos.show', photo) }}
{{ breadcrumbs::view('breadcrumbs::tailwind', 'photos.show', photo) }}
```

To change the default for the whole application, set `view` in the configuration; see
[Reference](reference.md#configuration).

## Write your own view

A view of your own receives `breadcrumbs` and is written like any oxblade template. This is the one the examples
render as `partials.crumbs`:

```blade
@unless (breadcrumbs.is_empty())
    <nav class="crumbs" aria-label="Breadcrumb">
        <ol>
            @foreach (crumb in breadcrumbs)
                @if (!loop.last && php::boolval(crumb.url))
                    <li><a href="{{ crumb.url }}">{{ crumb.title }}</a></li>
                @else
                    <li>{{ crumb.title }}</li>
                @endif
            @endforeach
        </ol>
    </nav>
@endunless
```

`php::boolval` is PHP's truthiness: a missing URL, `""` and `"0"` are false. Render it with
`breadcrumbs::view('partials.crumbs', 'photos.show', photo)`.

The helpers that return data let a template build its own markup:

```blade
@if (breadcrumbs::exists())
    <p>{{ breadcrumbs::generate().len() }} breadcrumbs</p>
@endif
```

`breadcrumbs::generate` returns the trail as a list of objects, `breadcrumbs::exists` tells whether the current
route has a definition, and `breadcrumbs::current` returns the last breadcrumb whose `current` data is not
`false`, or `null`.

## Override a bundled view

To change a bundled view for the whole application, put a file with the same name in
`resources/views/vendor/breadcrumbs/`, for example `bootstrap5.blade.html`. The application's file is used
everywhere the package's would be.

## JSON-LD structured data

`breadcrumbs::json-ld` prints a `BreadcrumbList` for search engines. It is usually added to the `<head>` next to
the visible view:

```blade
<head>
    {{ breadcrumbs::view('breadcrumbs::json-ld', 'photos.show', photo) }}
</head>
<body>
    {{ breadcrumbs::render('photos.show', photo) }}
</body>
```

Each item takes the breadcrumb's URL, or the request's full URL for a breadcrumb without one, and the `image` of
its custom data:

```rust
use oxblade_breadcrumbs::{Breadcrumbs, Error, Params, Trail};

#[derive(serde::Deserialize)]
struct Photo {
    id: u64,
    title: String,
}

fn define(breadcrumbs: &Breadcrumbs) -> Result<(), Error> {
    breadcrumbs.for_("photos.show", |trail: &mut Trail, params: &Params| {
        let photo = params.typed::<Photo>(0)?;
        trail.parent("photos.index", &[])?.push_with(
            photo.title,
            Some(format!("/photos/{}", photo.id)),
            [("image", serde_json::json!(format!("/images/{}.jpg", photo.id)))],
        );
        Ok(())
    })
}
```

A view of your own can add the same block with `breadcrumbs::json_ld(breadcrumbs)`. Without a template,
`json_ld(&trail, full_url)` builds the document as a string, and `json_ld_of` does the same for a trail a
template holds, as JSON.

The request's full URL is PHP's `Request::fullUrl()`, query string included. It reaches every view that
renders while a request is handled inside the `web` group, an error page included, and a route captured
with `capture_current_route`. Elsewhere, on a 404 page, in a test or a command, or in a task that runs
under the application's context and no request, a breadcrumb without a URL names the application's
origin. Code with no application context cannot name it: `laravel::url::to`, which builds the origin,
panics there, as it does for any call of the framework.

The JSON is what PHP's `json_encode` writes, with one difference: `<` and `>` are written as `\u003C` and `\u003E`,
so a title cannot change how the browser parses the rest of the page. When the document cannot be encoded, the
element is left empty, as PHP leaves it.

## Next

[Cookbook](cookbook.md) puts these together in complete recipes.
