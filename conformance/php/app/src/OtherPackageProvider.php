<?php
namespace BreadcrumbsOracle;
use Diglactic\Breadcrumbs\Generator;
use Diglactic\Breadcrumbs\Manager;
use Illuminate\Support\ServiceProvider;
/** Another package defining a breadcrumb from its own provider's boot hook. */
class OtherPackageProvider extends ServiceProvider
{
    public function boot(Manager $breadcrumbs): void
    {
        $breadcrumbs->for('home', function (Generator $trail) {
            $trail->push('Home', '/');
        });
    }
}
