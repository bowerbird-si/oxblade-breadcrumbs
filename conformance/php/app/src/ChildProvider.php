<?php
namespace BreadcrumbsOracle;
use Diglactic\Breadcrumbs\ServiceProvider;
/** A child of the package provider that defines breadcrumbs in `registerBreadcrumbs`. */
class ChildProvider extends ServiceProvider
{
    public function registerBreadcrumbs(): void
    {
        \Breadcrumbs::for('home', function ($trail) {
            $trail->push('Home', '/');
        });
    }
}
