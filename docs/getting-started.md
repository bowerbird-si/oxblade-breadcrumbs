# Getting started

Add the crate to a Laravel for Rust application that renders with oxblade, define two breadcrumbs in a provider,
and print the trail of the second with the bundled Bootstrap 5 view.

## Prerequisites

An application on `laravel-rust` 0.2 with `oxblade-laravel` 0.3 as its view engine, so that `.blade.html` files
render through oxblade. Rust 1.99 or newer is needed.

## Install

The crate is not released yet. Until the first release, install it from Git:

```toml
[dependencies]
oxblade-breadcrumbs = { git = "https://github.com/bowerbird-si/oxblade-breadcrumbs" }
oxblade-laravel = "0.3"
```

## A first trail

This program builds an application, defines `home` and `blog` in a provider, and renders `blog`. It is the
package's quick start, and CI builds and runs it.

```rust
use laravel::{crypt::Encrypter, foundation::ServiceProvider};
use oxblade_breadcrumbs::{Breadcrumbs, BreadcrumbsServiceProvider, Trail};
use oxblade_laravel::{BladeEngine, BladeServiceProvider};

/// Defines the breadcrumbs once, from a provider's `boot`: PHP does this in `routes/breadcrumbs.php`.
struct BreadcrumbDefinitions;

impl ServiceProvider for BreadcrumbDefinitions {
    async fn boot(&self, app: &laravel::container::Container) -> laravel::Result<()> {
        let breadcrumbs = app.resolve::<Breadcrumbs>().await?;

        // Home
        breadcrumbs.for_("home", |trail: &mut Trail, _| {
            trail.push_link("Home", "/");
            Ok(())
        })?;

        // Home > Blog
        breadcrumbs.for_("blog", |trail, _| {
            trail.parent("home", &[])?.push_link("Blog", "/blog");
            Ok(())
        })?;

        Ok(())
    }
}

#[tokio::main]
async fn main() -> laravel::Result<()> {
    let app = laravel::Application::configure()
        .with_env("APP_BASE_PATH", env!("CARGO_MANIFEST_DIR"))
        .with_config(|config, _| {
            let cipher = config.app.cipher;
            config
                .app
                .key
                .get_or_insert_with(|| Encrypter::generate_key(cipher));
        })
        .with_providers(|providers| {
            providers
                .add(BreadcrumbsServiceProvider::new())
                .add(BreadcrumbDefinitions)
                .add(BladeServiceProvider::new(|_| BladeEngine::new()));
        })
        .create();
    app.boot().await?;

    app.scope(async || {
        let breadcrumbs = laravel::resolve::<Breadcrumbs>().await?;
        let html = breadcrumbs.render(Some("blog"), &[])?.render()?;
        print!("{}", html.as_str());
        Ok(())
    })
    .await
}
```

It prints the trail with Bootstrap 5's markup, the same bytes PHP's package produces:

```html
<nav aria-label="breadcrumb">
        <ol class="breadcrumb">

                                    <li class="breadcrumb-item"><a href="/">Home</a></li>


                                    <li class="breadcrumb-item active" aria-current="page">Blog</li>

                    </ol>
    </nav>
```

## What each part does

- `Breadcrumbs::for_("home", ..)` registers a definition: PHP's `Breadcrumbs::for('home', ..)`. `for` is a Rust
  keyword, hence the underscore. The closure receives a `Trail` and adds the page's breadcrumb with `push_link`.
- `trail.parent("home", &[])` runs another definition first, so its breadcrumbs come before this page's.
- `BreadcrumbsServiceProvider` registers the `breadcrumbs::` views, the template helpers, the registry in the
  container and the middleware that finds the current route.
- `Breadcrumbs` is PHP's `Manager`. Take it in a provider with `app.resolve::<Breadcrumbs>().await?`, or in a
  handler with `Inject<Breadcrumbs>`.

## Set up the application

In an application's `src/app.rs`, the same three providers go in `with_providers`, and the definitions live in a
provider of the application:

```rust
use laravel::Application;
use oxblade_breadcrumbs::{Breadcrumbs, BreadcrumbsServiceProvider, Params, Trail};
use oxblade_laravel::{BladeEngine, BladeServiceProvider};

struct BreadcrumbDefinitions;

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

fn app() -> Application {
    Application::configure()
        .with_providers(|providers| {
            providers
                .add(BreadcrumbsServiceProvider::new())
                .add(BreadcrumbDefinitions)
                .add(BladeServiceProvider::new(|_| BladeEngine::new()));
        })
        .create()
}
```

`BreadcrumbsServiceProvider::new()` starts with an empty registry. `with_breadcrumbs(registry)` registers one you
built yourself, for example with another generator.

## Configure

The defaults are PHP's. To change them, set `BreadcrumbsConfig` in the application's configuration:

```rust
use oxblade_breadcrumbs::BreadcrumbsConfig;

let builder = laravel::Application::configure().with_config(|config, _| {
    config.set(BreadcrumbsConfig {
        view: "breadcrumbs::tailwind".to_owned(),
        ..BreadcrumbsConfig::default()
    });
});
```

[Reference](reference.md) lists the keys.

## Next

[Defining breadcrumbs](defining-breadcrumbs.md) shows parents, parameters, custom data and hooks. To render
breadcrumbs from the current route, with one line in the layout, read [Route-bound breadcrumbs](route-bound.md).
