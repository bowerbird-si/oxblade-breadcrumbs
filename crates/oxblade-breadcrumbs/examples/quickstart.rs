//! Quick start: the README shows this program, and CI builds and runs it.
//!
//! It builds a Laravel for Rust application with oxblade, defines two breadcrumbs, and renders
//! the trail of the second with the bundled Bootstrap 5 view.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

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
