//! Search through several models at once, and get one ordered and paginated list of mixed models.
//!
//! This is Cross Model Search for Laravel Rust. Declare an enum with a variant for each model, add
//! each model's query and the columns to search through, and run the search:
//!
//! ```no_run
//! use cross_model_search::{SearchResult, through};
//! use serde::Serialize;
//! # use laravel::model::{HasMany, model};
//! # #[model] pub struct Post { pub id: i64, pub video_id: Option<i64>, pub title: String, #[has_many] pub comments: HasMany<Comment> }
//! # #[model] pub struct Comment { pub id: i64, pub post_id: i64, pub body: String }
//! # #[model] pub struct Video { pub id: i64, pub title: String, pub subtitle: Option<String>, #[has_many] pub posts: HasMany<Post>, #[has_many] pub blogs: HasMany<Blog> }
//! # #[model] pub struct Blog { pub id: i64, pub video_id: Option<i64>, pub title: String, pub subtitle: String, pub body: String }
//!
//! #[derive(SearchResult, Serialize)]
//! #[serde(tag = "type")]
//! enum Hit {
//!     Post(Post),
//!     Video(Video),
//! }
//!
//! # async fn example() -> laravel::Result<()> {
//! let hits = Hit::search("laravel eloquent")
//!     .add_query(Post::query().with(Post::comments), (Post::title, through(Post::comments, Comment::body)))
//!     .add(Video::title)
//!     .order_by_desc()
//!     .paginate(15)
//!     .await?;
//!
//! for hit in hits.items() {
//!     match hit {
//!         Hit::Post(post) => println!("post {}", post.title),
//!         Hit::Video(video) => println!("video {}", video.title),
//!     }
//! }
//! # Ok(()) }
//! ```
//!
//! The [documentation](https://protone.media/open-source-docs/laravel-cross-model-search/introduction) covers each feature in Laravel PHP, Laravel Rust, and Laravel Go.

#![warn(missing_docs)]

mod columns;
mod error;
mod result;
mod search;
mod sql;
mod terms;

pub use self::columns::{IntoColumns, SearchColumn, through};
pub use self::error::{MissingModelError, NoModelsError};
pub use self::result::{FromModel, Key, SearchResult};
pub use self::search::{ModelOrder, PaginatedSearch, Search, SimplePaginatedSearch};
pub use self::terms::parse_terms;

/// Derive [`SearchResult`], [`FromModel`], and a `search` function on an enum whose variants each
/// hold one model.
///
/// ```
/// use cross_model_search::SearchResult;
/// # use laravel::model::{HasMany, model};
/// # #[model] pub struct Post { pub id: i64, pub video_id: Option<i64>, pub title: String, #[has_many] pub comments: HasMany<Comment> }
/// # #[model] pub struct Comment { pub id: i64, pub post_id: i64, pub body: String }
/// # #[model] pub struct Video { pub id: i64, pub title: String, pub subtitle: Option<String>, #[has_many] pub posts: HasMany<Post>, #[has_many] pub blogs: HasMany<Blog> }
/// # #[model] pub struct Blog { pub id: i64, pub video_id: Option<i64>, pub title: String, pub subtitle: String, pub body: String }
///
/// #[derive(SearchResult)]
/// enum Hit {
///     Post(Post),
///     Video(Video),
/// }
///
/// let search = Hit::search("howto");
/// ```
pub use cross_model_search_macros::SearchResult;

#[doc(hidden)]
pub mod __private {
    pub use laravel::Result;
    pub use laravel::db::{Builder, Row};

    use crate::Key;

    /// The error for a variant number that a `SearchResult` type doesn't have.
    pub fn unknown_variant<H>(variant: usize) -> Result<Key> {
        Err(laravel::Error::new(
            500,
            UnknownVariant {
                searchable: std::any::type_name::<H>(),
                variant,
            },
        ))
    }

    #[derive(Debug, thiserror::Error)]
    #[error("`{searchable}` has no variant number {variant}")]
    struct UnknownVariant {
        searchable: &'static str,
        variant: usize,
    }
}
