---
title: Results
description: Get results without searching, count them, add the model type to each result, and parse search terms on their own.
---

# Results

## Getting Results Without Searching {#getting-results-without-searching}

A search without a term returns every model of the queries you add. In this case, the models need no columns to search through. To set the column to sort by, call the `orderBy` method in Laravel PHP or the `order_by` method in Laravel Rust:

::: code-group

```php [Laravel PHP]
Search::add(Post::class)
    ->orderBy('published_at')
    ->add(Video::class)
    ->orderBy('released_at')
    ->search();
```

<!-- rust-check: differs Rows without a date tie, and Laravel Rust orders ties by the order of adding, then by key -->
```rust [Laravel Rust]
Hit::search("")
    .add(Post::query(), ())
    .add(Video::query(), ())
    .order_by(Post::published_at)
    .order_by(Video::released_at)
    .get()
    .await?;
```

:::

Laravel PHP's `orderBy` sets the order column of the model added last, which the third argument of `add` also does. In Laravel Rust, `()` stands for no columns, and `""` for no term.

A model without columns isn't filtered by the search term either. A search for "laravel" returns every row of a model added without columns.

## Counting Records {#counting-records}

The `count` method returns the number of results without loading the models:

::: code-group

```php [Laravel PHP]
Search::add(Post::published(), 'title')
    ->add(Video::where('views', '>', 2500), 'title')
    ->count('compile');
```

```rust [Laravel Rust]
Hit::search("compile")
    .add(Post::query().filter(Post::is_published()), Post::title)
    .add(Video::query().filter(Video::views.gt(2500)), Video::title)
    .count()
    .await?;
```

:::

Laravel PHP returns an `int`, and Laravel Rust returns a `u64`.

## Model Identifier {#model-identifier}

To add the model type to each result's JSON, call the `includeModelType` method in Laravel PHP. In Laravel Rust, every result is a variant of your enum, so your code always knows its model. Serde's `#[serde(tag = "type")]` on the enum adds the type to the JSON:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->includeModelType()
    ->paginate()
    ->search('foo');
```

<!-- rust-check: run search() -->
```rust [Laravel Rust]
use cross_model_search::SearchResult;
use laravel::pagination::Paginator;
use serde::Serialize;

#[derive(SearchResult, Serialize)]
#[serde(tag = "type")]
pub enum Hit {
    Post(Post),
    Video(Video),
}

pub async fn search() -> laravel::Result<Paginator<Hit>> {
    Hit::search("foo")
        .add(Post::query(), Post::title)
        .add(Video::query(), Video::title)
        .paginate(15)
        .await
}
```

:::

Both return a paginator that serializes as follows. The example leaves out the models' other columns and the paginator's other keys:

::: code-group

```json [Laravel PHP]
{
    "current_page": 1,
    "data": [
        {
            "id": 1,
            "title": "foo",
            "created_at": "2026-11-03T09:00:00.000000Z",
            "updated_at": "2026-11-03T09:00:00.000000Z",
            "type": "Post"
        },
        {
            "id": 1,
            "title": "foo",
            "created_at": "2026-11-03T09:01:00.000000Z",
            "updated_at": "2026-11-03T09:01:00.000000Z",
            "type": "Video"
        }
    ],
    "per_page": 15,
    "total": 2
}
```

```json [Laravel Rust]
{
    "current_page": 1,
    "data": [
        {
            "type": "Post",
            "id": 1,
            "title": "foo",
            "created_at": "2026-11-03T09:00:00Z",
            "updated_at": "2026-11-03T09:00:00Z"
        },
        {
            "type": "Video",
            "id": 1,
            "title": "foo",
            "created_at": "2026-11-03T09:01:00Z",
            "updated_at": "2026-11-03T09:01:00Z"
        }
    ],
    "per_page": 15,
    "total": 2
}
```

:::

Laravel PHP adds the type after the model's columns, and Laravel Rust before them.

### Customizing the Key and Value {#customizing-the-key-and-value}

The type is written to the `type` key by default. To use another key, pass it to `includeModelType` in Laravel PHP, such as `includeModelType('kind')`, or to Serde in Laravel Rust, such as `#[serde(tag = "kind")]`.

The value is the model's class base name in Laravel PHP and the variant's name in Laravel Rust. To change it, add a public `searchType` method to the Laravel PHP model, or rename the variant in Laravel Rust:

<!-- php-check: lint -->
::: code-group

```php [Laravel PHP]
class Video extends Model
{
    public function searchType()
    {
        return 'awesome_video';
    }
}
```

```rust [Laravel Rust]
use cross_model_search::SearchResult;
use serde::Serialize;

#[derive(SearchResult, Serialize)]
#[serde(tag = "type")]
pub enum Hit {
    Post(Post),
    #[serde(rename = "awesome_video")]
    Video(Video),
}
```

:::

Each video result then serializes with `"type": "awesome_video"`. To leave the type out of a Laravel Rust result's JSON, use `#[serde(untagged)]` instead of `tag`.

## Standalone Parser {#standalone-parser}

You may use the parser that splits a search term into keywords on its own, with the `parseTerms` method in Laravel PHP or the `parse_terms` function in Laravel Rust:

::: code-group

```php [Laravel PHP]
$terms = Search::parseTerms('drums guitar');
```

```rust [Laravel Rust]
use cross_model_search::parse_terms;

let terms = parse_terms("drums guitar");
```

:::

Both hold `drums` and `guitar`, in a collection in Laravel PHP and a `Vec<String>` in Laravel Rust. Double quotes keep a phrase together, so `"bass guitar" drums` gives `bass guitar` and `drums`.

To loop through each term, pass a callback as the second argument in Laravel PHP. In Laravel Rust, loop over the `Vec`, where `enumerate` gives the same zero-based key as the callback's `$key`:

::: code-group

```php [Laravel PHP]
Search::parseTerms('drums guitar', function ($term, $key) {
    //
});
```

<!-- rust-check: differs The Laravel Rust loop returns no value, and the Laravel PHP callback returns the terms -->
```rust [Laravel Rust]
use cross_model_search::parse_terms;

for (key, term) in parse_terms("drums guitar").iter().enumerate() {
    //
}
```

:::
