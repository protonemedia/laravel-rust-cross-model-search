//! The type a search returns: an enum with a variant for each model it may return.

use std::any::Any;
use std::fmt;

use laravel::db::{AnyRow, Builder};
use laravel::model::Model;

/// A type that holds one search result, which is a model of one of several types.
///
/// Derive it on an enum with a variant for each model the search may return. Each variant holds
/// one model, and each model has one variant:
///
/// ```
/// use cross_model_search::SearchResult;
/// use serde::Serialize;
/// # use laravel::model::{HasMany, model};
/// # #[model] pub struct Post { pub id: i64, pub video_id: Option<i64>, pub title: String, #[has_many] pub comments: HasMany<Comment> }
/// # #[model] pub struct Comment { pub id: i64, pub post_id: i64, pub body: String }
/// # #[model] pub struct Video { pub id: i64, pub title: String, pub subtitle: Option<String>, #[has_many] pub posts: HasMany<Post>, #[has_many] pub blogs: HasMany<Blog> }
/// # #[model] pub struct Blog { pub id: i64, pub video_id: Option<i64>, pub title: String, pub subtitle: String, pub body: String }
///
/// #[derive(SearchResult, Serialize)]
/// #[serde(tag = "type")]
/// enum Hit {
///     Post(Post),
///     Video(Video),
/// }
/// ```
///
/// A search then returns `Vec<Hit>`, or a `Paginator<Hit>`, which you `match` exhaustively.
/// Serde's `#[serde(tag = "type")]` adds the model type to each result's JSON, as PHP's
/// `includeModelType` does, and `#[serde(rename = "..")]` on a variant changes its type.
///
/// The derive implements this trait and [`FromModel`] for each variant. To implement them by
/// hand, number the variants from 0, decode each variant's key with [`Key::decode`], and start
/// each model's query with its `query` method:
///
/// ```
/// use cross_model_search::{Key, SearchResult, FromModel};
/// use laravel::db::{AnyRow, Builder};
/// # use laravel::model::{HasMany, model};
/// # #[model] pub struct Post { pub id: i64, pub video_id: Option<i64>, pub title: String, #[has_many] pub comments: HasMany<Comment> }
/// # #[model] pub struct Comment { pub id: i64, pub post_id: i64, pub body: String }
/// # #[model] pub struct Video { pub id: i64, pub title: String, pub subtitle: Option<String>, #[has_many] pub posts: HasMany<Post>, #[has_many] pub blogs: HasMany<Blog> }
/// # #[model] pub struct Blog { pub id: i64, pub video_id: Option<i64>, pub title: String, pub subtitle: String, pub body: String }
/// # enum Hit { Post(Post), Video(Video) }
/// # impl FromModel<Video> for Hit {
/// #     const VARIANT: usize = 1;
/// #     fn from_model(model: Video) -> Self { Self::Video(model) }
/// #     fn query() -> Builder<Video> { Video::query() }
/// # }
///
/// impl SearchResult for Hit {
///     fn decode_key(variant: usize, row: &AnyRow, column: &str) -> laravel::Result<Key> {
///         match variant {
///             0 => Key::decode::<Post>(row, column),
///             _ => Key::decode::<Video>(row, column),
///         }
///     }
/// }
///
/// impl FromModel<Post> for Hit {
///     const VARIANT: usize = 0;
///
///     fn from_model(model: Post) -> Self {
///         Self::Post(model)
///     }
///
///     fn query() -> Builder<Post> {
///         Post::query()
///     }
/// }
/// ```
pub trait SearchResult: Sized + Send + 'static {
    /// Decode the key of a model of the variant numbered `variant` from `column` of `row`.
    ///
    /// # Errors
    ///
    /// Returns an error when the value doesn't decode as the model's key.
    fn decode_key(variant: usize, row: &AnyRow, column: &str) -> laravel::Result<Key>;
}

/// A [`SearchResult`] type that holds models of type `M` in the variant numbered `VARIANT`.
pub trait FromModel<M: Model>: SearchResult {
    /// The variant's number. Each model of a [`SearchResult`] type has a different one.
    const VARIANT: usize;

    /// Wrap a model in its variant.
    fn from_model(model: M) -> Self;

    /// Start a query of every model `M`, such as `Post::query()`, which [`add`](crate::Search::add)
    /// searches through.
    fn query() -> Builder<M>;
}

/// The key of a model of one of a [`SearchResult`] type's variants, read from a search's combined
/// rows.
pub struct Key(Box<dyn Any + Send + Sync>);

impl Key {
    /// Decode the key of a model `M` from `column` of `row`.
    ///
    /// # Errors
    ///
    /// Returns an error when the value doesn't decode as `M`'s key.
    pub fn decode<M: Model>(row: &AnyRow, column: &str) -> laravel::Result<Self> {
        Ok(Self(Box::new(row.try_get::<M::Key>(column)?)))
    }

    /// The key of a model `M`, or `None` when it's the key of another model.
    pub(crate) fn of<M: Model>(&self) -> Option<&M::Key> {
        self.0.downcast_ref()
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Key(..)")
    }
}
