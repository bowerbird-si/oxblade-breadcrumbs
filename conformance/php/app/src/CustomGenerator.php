<?php
namespace BreadcrumbsOracle;
use Diglactic\Breadcrumbs\Generator;
use Illuminate\Support\Collection;
/** Replaces generation, as `breadcrumbs.generator-class` asks. */
class CustomGenerator extends Generator
{
    public function generate(array $callbacks, array $before, array $after, string $name, array $params): Collection
    {
        return new Collection(['custom-generator']);
    }
}
