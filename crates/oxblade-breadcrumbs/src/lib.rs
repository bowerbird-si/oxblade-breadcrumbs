//! Rust port of [`diglactic/laravel-breadcrumbs`] 10.1.0: breadcrumb trails for Laravel for Rust,
//! with the bundled templates rendered by oxblade.
//!
//! A trail is built from definitions: one per page, each adding its page after its parents'.
//! Render it with one of the bundled views (`breadcrumbs::bootstrap5`, `breadcrumbs::tailwind`,
//! `breadcrumbs::json-ld`, ...) or with a view of your own, from Rust or from a template.
//!
//! ```no_run
//! use oxblade_breadcrumbs::{Breadcrumbs, Trail};
//!
//! # fn definitions(breadcrumbs: &Breadcrumbs) -> oxblade_breadcrumbs::Result<()> {
//! breadcrumbs.for_("home", |trail: &mut Trail, _| {
//!     trail.push_link("Home", "/");
//!     Ok(())
//! })?;
//! breadcrumbs.for_("blog", |trail, _| {
//!     trail.parent("home", &[])?.push_link("Blog", "/blog");
//!     Ok(())
//! })?;
//! # Ok(())
//! # }
//! ```
//!
//! Upstream: <https://github.com/diglactic/laravel-breadcrumbs>
//!
//! [`diglactic/laravel-breadcrumbs`]: https://github.com/diglactic/laravel-breadcrumbs
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod breadcrumb;
mod breadcrumbs;
mod error;
mod generator;
mod json_ld;
mod params;
mod provider;
mod registry;
mod route;
mod trail;

pub use breadcrumb::Breadcrumb;
pub use breadcrumbs::{Breadcrumbs, BreadcrumbsConfig};
pub use error::{Error, MAX_NESTED_RENDERS, MAX_PARENT_DEPTH};
pub use generator::{Generator, TrailGenerator};
pub use json_ld::{json_ld, json_ld_of};
pub use params::Params;
pub use provider::{BreadcrumbsServiceProvider, share_current_route};
pub use registry::{Definition, Definitions, Hook};
pub use route::{capture_current_route, parameter_names};
pub use trail::Trail;

/// The result of a breadcrumb operation.
pub type Result<T, E = Error> = std::result::Result<T, E>;
