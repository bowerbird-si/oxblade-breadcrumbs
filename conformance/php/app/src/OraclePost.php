<?php
namespace BreadcrumbsOracle;
use Illuminate\Database\Eloquent\Model;
/** A record for route binding that needs no database: `findOrFail` and `where()` build it from the key. */
class OraclePost extends Model
{
    public function __construct($id = null)
    {
        parent::__construct();
        $this->id = $id;
        $this->title = "Post $id";
    }
    public static function findOrFail($id): static
    {
        return new static($id);
    }
    public function where($column, $value): object
    {
        return new class($value) {
            public function __construct(private readonly mixed $id) {}
            public function first(): OraclePost { return new OraclePost($this->id); }
            public function firstOrFail(): OraclePost { return new OraclePost($this->id); }
        };
    }
}
