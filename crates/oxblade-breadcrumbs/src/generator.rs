use crate::{Breadcrumb, Definitions, Params, Result, Trail};

/// How a definition becomes a trail. PHP's `breadcrumbs.generator-class` replaces it with a
/// subclass of `Generator`; here a [`Breadcrumbs`](crate::Breadcrumbs) is built with
/// [`with_generator`](crate::Breadcrumbs::with_generator).
pub trait Generator: Send + Sync {
    /// Builds the trail of the definition `name`.
    ///
    /// # Errors
    ///
    /// Whatever a definition or hook returns, and `Error::InvalidBreadcrumb` when no definition
    /// has the name.
    fn generate(
        &self,
        definitions: &Definitions,
        name: &str,
        params: &Params<'_>,
    ) -> Result<Vec<Breadcrumb>>;
}

/// The default generator, PHP's `Generator::generate`: the `before` hooks, the definition, then
/// the `after` hooks, each adding to one trail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrailGenerator;

impl Generator for TrailGenerator {
    fn generate(
        &self,
        definitions: &Definitions,
        name: &str,
        params: &Params<'_>,
    ) -> Result<Vec<Breadcrumb>> {
        let mut trail = Trail::new(definitions);
        for hook in definitions.before() {
            hook(&mut trail)?;
        }
        definitions.call(name, params, &mut trail)?;
        for hook in definitions.after() {
            hook(&mut trail)?;
        }
        Ok(trail.into_crumbs())
    }
}
