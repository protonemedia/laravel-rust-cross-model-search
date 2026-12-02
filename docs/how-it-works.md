---
title: How It Works
description: See how a search combines several model queries into one union, the errors it may raise, how to inspect its SQL, and how to implement the result type by hand.
---

# How It Works

## Running a Search {#running-a-search}

Laravel PHP and Laravel Rust run a search in two steps:

1. **One union query finds the results.** Each model's query selects the model's key and its order column, filtered by the search term. A search that orders [by model type](/searching#ordering-by-model-type) or [by relevance](/searching#ordering-by-relevance) also selects a rank or a relevance score. The database combines the queries, sorts the combined rows, and paginates them.
2. **One query per model type loads the models.** The search loads the found keys of each model through the query you passed to `add` or `add_query`, so its constraints and [eager loads](/columns-and-relationships#eager-loading-relationships) apply, and returns the models in the order of the union.

The two implementations build the union differently:

| | Laravel PHP | Laravel Rust |
| --- | --- | --- |
| Union | `union`, which removes duplicate rows | `union all`, which skips that step, because each row holds its model's key and never repeats |
| Key columns | One key and one order column per added model, named after the model, such as `0_post_key` | One key column per model type, so each key keeps its own type, such as an integer, a UUID, or a string, and one order column for all models |
| PostgreSQL | Casts the order columns to text, and the key columns of the other models to `NULL::bigint` | Casts the order columns to text, and selects a `NULL` of each key's own type |
| Ties in the order | Left to the database | Broken by the order in which you added the models, and then by key |

## Errors {#errors}

A Laravel PHP search throws an exception. A Laravel Rust search returns a `laravel::Result`, whose error you may check with the `is` method:

| Situation | Laravel PHP | Laravel Rust |
| --- | --- | --- |
| [Ordering by relevance](/searching#ordering-by-relevance) while searching through a relationship | `OrderByRelevanceException` | `OrderByRelevanceError` |
| Running a search without adding a model | An `Error` from the empty union, `Call to a member function toBase() on null` | `NoModelsError` |
| A found model was deleted before the search loaded it | No error, and the results hold `null` in its place | `MissingModelError`, with the model's name and key |

Both relevance errors read *You can't order by relevance if you're searching through nested relations.* To fall back to the regular order, catch the exception or check the error:

::: code-group

```php [Laravel PHP]
use ProtoneMedia\LaravelCrossEloquentSearch\OrderByRelevanceException;

try {
    $results = Search::add(Post::class, ['comments.body'])
        ->orderByRelevance()
        ->search('solution');
} catch (OrderByRelevanceException $e) {
    $results = Search::add(Post::class, ['comments.body'])->search('solution');
}
```

```rust [Laravel Rust]
use cross_model_search::{OrderByRelevanceError, through};

let search = Hit::search("solution").add(through(Post::comments, Comment::body));

let hits = match search.clone().order_by_relevance().get().await {
    Err(error) if error.is::<OrderByRelevanceError>() => search.get().await?,
    result => result?,
};
```

:::

An uncaught exception or a returned error responds with a `500` status code.

## Debugging Queries {#debugging-queries}

To inspect the SQL that a search sends, record the queries with Laravel's query log in Laravel PHP, or call the `to_sql` method of the search in Laravel Rust:

::: code-group

```php [Laravel PHP]
use Illuminate\Support\Facades\DB;

DB::enableQueryLog();

Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->search('foo');

dump(DB::getQueryLog());
```

```rust [Laravel Rust]
let sql = Hit::search("foo")
    .add(Post::title)
    .add(Video::title)
    .to_sql()?;

println!("{}", sql.text());
```

:::

Laravel's query log lists every query that ran: the union, and then one query per model type that loads the models. Laravel Rust's `to_sql` compiles the union for the database of the search's connection without running it, and leaves out the queries that load the models.

## Implementing SearchResult by Hand {#implementing-searchresult-by-hand}

In Laravel Rust, `#[derive(SearchResult)]` on your [result type](/installation#declaring-the-result-type) implements two traits and the `search` function:

- `SearchResult`, which decodes the key of each variant's model from a row of the union
- `FromModel<M>` for each model, which numbers its variant, wraps the model in it, and starts the model's query

You may implement the traits yourself, numbering the variants from 0 in the order of the enum, and start searches with `Search::new`:

::: code-group

```rust [Laravel Rust]
use cross_model_search::{FromModel, Key, SearchResult};
use laravel::db::{AnyRow, Builder};

pub enum Hit {
    Post(Post),
    Video(Video),
}

impl SearchResult for Hit {
    fn decode_key(variant: usize, row: &AnyRow, column: &str) -> laravel::Result<Key> {
        match variant {
            0 => Key::decode::<Post>(row, column),
            _ => Key::decode::<Video>(row, column),
        }
    }
}

impl FromModel<Post> for Hit {
    const VARIANT: usize = 0;

    fn from_model(model: Post) -> Self {
        Self::Post(model)
    }

    fn query() -> Builder<Post> {
        Post::query()
    }
}

impl FromModel<Video> for Hit {
    const VARIANT: usize = 1;

    fn from_model(model: Video) -> Self {
        Self::Video(model)
    }

    fn query() -> Builder<Video> {
        Video::query()
    }
}
```

:::

This is what the derive generates for the enum above. The derive keeps the variant numbers in step with the enum when you add or reorder models, so prefer it for an enum.
