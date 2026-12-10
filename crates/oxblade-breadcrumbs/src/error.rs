//! The errors of the port: the PHP package's four exceptions and what Rust adds.

use std::fmt;

/// A failed breadcrumb operation.
///
/// The first four variants are the PHP package's exceptions: `DuplicateBreadcrumbException`,
/// `InvalidBreadcrumbException`, `UnnamedRouteException` and `ViewNotSetException`. Their messages
/// are PHP's, except that `ViewNotSet` names the setting instead of a configuration file.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Error {
    /// `Breadcrumbs::for` was called with a name that is registered already.
    DuplicateBreadcrumb {
        /// The name.
        name: String,
    },
    /// No definition has the name, or a parent's name.
    InvalidBreadcrumb {
        /// The missing name.
        name: String,
        /// The call took its name from the current route, as PHP's `setIsRouteBound` records.
        route_bound: bool,
    },
    /// A route-bound call found a route without a handler, so without a name.
    UnnamedRoute {
        /// The request's method, such as `GET`.
        method: String,
        /// The route's URI pattern.
        uri: String,
    },
    /// `render` was called while no view is configured.
    ViewNotSet,
    /// A definition's parents nest deeper than [`MAX_PARENT_DEPTH`]. PHP runs until it runs out
    /// of memory there.
    RecursionLimit {
        /// The name that was being called at the limit.
        name: String,
    },
    /// A definition read a parameter the call did not supply.
    MissingParameter {
        /// The zero-based position of the parameter.
        index: usize,
    },
    /// A parameter that should be a string is not one.
    NotAString {
        /// The zero-based position of the parameter.
        index: usize,
    },
    /// A parameter could not be converted to the requested type.
    WrongParameter {
        /// The zero-based position of the parameter.
        index: usize,
        /// Why the conversion failed.
        message: String,
    },
    /// A definition or a hook failed with an error of its own.
    Callback(std::sync::Arc<dyn std::error::Error + Send + Sync>),
    /// The framework failed, for example while rendering a view.
    Framework(laravel::Error),
    /// JSON could not be encoded.
    Encode(oxblade::encode::EncodeError),
    /// A template helper rendered a view more than [`MAX_NESTED_RENDERS`] levels deep.
    NestedRenderLimit,
    /// A route matched, but [`share_current_route`](crate::share_current_route) did not run for it, so its name and
    /// parameters are unknown.
    RouteNotCaptured {
        /// The path of the route's handler.
        handler: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateBreadcrumb { name } => {
                write!(out, "Breadcrumb name \"{name}\" has already been registered")
            }
            Self::InvalidBreadcrumb { name, .. } => {
                write!(out, "Breadcrumb not found with name \"{name}\"")
            }
            Self::UnnamedRoute { method, uri } => {
                let uri = uri.trim_start_matches('/');
                write!(out, "The current route ({method} /{uri}) is not named")
            }
            Self::ViewNotSet => out.write_str("Breadcrumbs view not specified (set the breadcrumbs view)"),
            Self::RecursionLimit { name } => {
                write!(
                    out,
                    "Breadcrumb \"{name}\" nests its parents deeper than {MAX_PARENT_DEPTH} levels"
                )
            }
            Self::MissingParameter { index } => {
                write!(out, "Breadcrumb parameter {index} is missing")
            }
            Self::NotAString { index } => {
                write!(out, "Breadcrumb parameter {index} is not a string")
            }
            Self::WrongParameter { index, message } => {
                write!(out, "Breadcrumb parameter {index} could not be used: {message}")
            }
            Self::Callback(source) => write!(out, "A breadcrumb definition failed: {source}"),
            Self::Framework(source) => write!(out, "{source}"),
            Self::Encode(source) => write!(out, "{source}"),
            Self::NestedRenderLimit => write!(
                out,
                "Breadcrumb views were rendered more than {MAX_NESTED_RENDERS} levels deep"
            ),
            Self::RouteNotCaptured { handler } => write!(
                out,
                "The current route ({handler}) was not captured; add ShareCurrentRoute to its middleware group"
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Callback(source) => Some(source.as_ref()),
            Self::Framework(_) => None,
            Self::Encode(source) => Some(source),
            _ => None,
        }
    }
}

impl From<laravel::Error> for Error {
    fn from(error: laravel::Error) -> Self {
        Self::Framework(error)
    }
}

impl From<oxblade::encode::EncodeError> for Error {
    fn from(error: oxblade::encode::EncodeError) -> Self {
        Self::Encode(error)
    }
}

/// How many parents a definition may call. A trail is never this deep; a cycle is.
pub const MAX_PARENT_DEPTH: usize = 32;

/// How many views a template helper may render inside each other.
pub const MAX_NESTED_RENDERS: usize = 8;
