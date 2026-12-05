//! Rust port of diglactic/laravel-breadcrumbs: rust port of diglactic/laravel-breadcrumbs: breadcrumb trails for Laravel for Rust, with bundled templates rendered by oxblade.
//!
//! Upstream: <https://github.com/diglactic/laravel-breadcrumbs>
//!
//! ```
//! assert_eq!(oxblade_breadcrumbs::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// The version of this crate.
///
/// ```
/// assert!(!oxblade_breadcrumbs::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
