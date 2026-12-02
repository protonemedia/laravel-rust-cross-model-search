# Cross Model Search for Laravel Rust

> [!WARNING]
> This package is in beta, like Laravel Rust itself. Releases before 1.0 may include breaking changes to its API.

Cross Model Search lets you search through multiple models at once. It supports sorting, pagination, scoped queries, eager loading, and searching through single or multiple columns, and it returns the results of every model as one list.

Using Laravel PHP? Use [Laravel Cross Eloquent Search](https://github.com/protonemedia/laravel-cross-eloquent-search) instead.

## Documentation

**Read the documentation at [protone.media/open-source-docs/laravel-cross-model-search](https://protone.media/open-source-docs/laravel-cross-model-search/introduction).**

It covers installation, searching, sorting, pagination, relationships, full-text search, and eager loading. Its source lives in the [`docs`](docs) directory.

## Installation

```bash
cargo add laravel-cross-model-search@0.1.0-beta.2
```

The package requires Rust 1.99 or higher and Laravel Rust 0.1, with MySQL 8.0+, PostgreSQL 12+, or SQLite 3.

## Usage

Declare an enum with a variant for each model you search through, and derive `SearchResult` on it. It sits next to your models, such as in `src/models/hit.rs`:

```rust
// src/models/hit.rs
use cross_model_search::SearchResult;
use serde::Serialize;

use crate::models::{Post, Video};

#[derive(SearchResult, Serialize)]
#[serde(tag = "type")]
pub enum Hit {
    Post(Post),
    Video(Video),
}
```

Then start a search with the search term, add the columns of each model to search through, and run it:

```rust
let hits = Hit::search("howto")
    .add(Post::title)
    .add(Video::title)
    .get()
    .await?;

for hit in &hits {
    match hit {
        Hit::Post(post) => println!("Post: {}", post.title),
        Hit::Video(video) => println!("Video: {}", video.title),
    }
}
```

The [documentation](https://protone.media/open-source-docs/laravel-cross-model-search/searching) covers everything else a search may do, from wildcards and sorting to pagination and relationships.

## Testing

```bash
cargo test
```

The tests run against in-memory SQLite, and compare the SQL that a search compiles for MySQL and PostgreSQL. The documentation's [Community](https://protone.media/open-source-docs/laravel-cross-model-search/community#testing) page describes the checks of the documentation itself.

## License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.
