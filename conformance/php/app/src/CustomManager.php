<?php
namespace BreadcrumbsOracle;
use Diglactic\Breadcrumbs\Manager;
use Illuminate\Support\Collection;
/** Replaces the manager, as `breadcrumbs.manager-class` asks. */
class CustomManager extends Manager
{
    public function generate(?string $name = null, ...$params): Collection
    {
        return new Collection(['custom-manager']);
    }
}
