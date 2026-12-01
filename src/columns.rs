//! The columns a search looks through: a model's own text columns, and columns of related models
//! that it reaches through typed relations.

use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc;

use laravel::db::Condition;
use laravel::model::{Column, Model, Relation};

/// A column that a search looks through for a model `M`.
///
/// It is either one of `M`'s own text columns, such as `Post::title`, or columns of a related model
/// that [`through`] reaches by a relation, such as `through(Video::posts, Post::title)`. You rarely
/// name this type: [`Search::add`](crate::Search::add) takes a column, a tuple of columns, or an
/// array of them, and converts each.
pub struct SearchColumn<M> {
    pub(crate) kind: ColumnKind,
    model: PhantomData<fn() -> M>,
}

impl<M> Clone for SearchColumn<M> {
    fn clone(&self) -> Self {
        Self::of(self.kind.clone())
    }
}

impl<M> fmt::Debug for SearchColumn<M> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind.fmt(formatter)
    }
}

impl<M> SearchColumn<M> {
    const fn of(kind: ColumnKind) -> Self {
        Self {
            kind,
            model: PhantomData,
        }
    }
}

/// A search column, without its model type.
#[derive(Clone)]
pub(crate) enum ColumnKind {
    Own(TextColumn),
    Through {
        /// The relation's name, for debugging.
        relation: &'static str,
        /// Wraps a condition on the related model in the relation's `exists` subquery.
        exists: Arc<dyn Fn(Condition) -> Condition + Send + Sync>,
        columns: Vec<ColumnKind>,
    },
}

impl fmt::Debug for ColumnKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Own(column) => write!(formatter, "{}.{}", column.table, column.name),
            Self::Through {
                relation, columns, ..
            } => formatter.debug_tuple(relation).field(columns).finish(),
        }
    }
}

/// A text column of a model's table, with the typed conditions that match a term in it.
#[derive(Clone)]
pub(crate) struct TextColumn {
    pub(crate) table: &'static str,
    pub(crate) name: &'static str,
    matches: Arc<dyn Fn(Pattern<'_>) -> Condition + Send + Sync>,
}

/// A typed condition on a text column. The framework escapes `%` and `_` in the text of the `like`
/// patterns, and compares case as each database's `like` does.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Pattern<'a> {
    StartsWith(&'a str),
    EndsWith(&'a str),
    Contains(&'a str),
    /// The column doesn't contain the text, which a `NULL` doesn't either.
    Lacks(&'a str),
    Equals(&'a str),
}

impl TextColumn {
    pub(crate) fn matches(&self, pattern: Pattern<'_>) -> Condition {
        (self.matches)(pattern)
    }

    /// The column qualified with its table, as `posts.title`.
    pub(crate) fn qualified(&self) -> String {
        format!("{}.{}", self.table, self.name)
    }
}

macro_rules! text_column {
    ($type:ty, $lacks:expr) => {
        impl<M: Model> From<Column<M, $type>> for SearchColumn<M> {
            fn from(column: Column<M, $type>) -> Self {
                Self::of(ColumnKind::Own(TextColumn {
                    table: M::META.table,
                    name: column.name(),
                    matches: Arc::new(move |pattern| match pattern {
                        Pattern::StartsWith(text) => column.starts_with(text),
                        Pattern::EndsWith(text) => column.ends_with(text),
                        Pattern::Contains(text) => column.contains(text),
                        Pattern::Lacks(text) => $lacks(column, text),
                        Pattern::Equals(text) => column.eq(text),
                    }),
                }))
            }
        }
    };
}

text_column!(String, |column: Column<M, String>, text| !column
    .contains(text));
text_column!(Option<String>, |column: Column<M, Option<String>>, text| {
    column.is_null() | !column.contains(text)
});

/// Search `columns` of the models that `relation` relates to, such as the bodies of a post's
/// comments with `through(Post::comments, Comment::body)`.
///
/// The search matches a model when at least one related model matches, as an `exists` subquery.
/// Nest `through` to follow several relations, as PHP's dot notation `posts.comments.body` does:
///
/// ```
/// use cross_model_search::{SearchColumn, through};
/// # use laravel::model::{HasMany, model};
/// # #[model] pub struct Post { pub id: i64, pub video_id: Option<i64>, pub title: String, #[has_many] pub comments: HasMany<Comment> }
/// # #[model] pub struct Comment { pub id: i64, pub post_id: i64, pub body: String }
/// # #[model] pub struct Video { pub id: i64, pub title: String, pub subtitle: Option<String>, #[has_many] pub posts: HasMany<Post>, #[has_many] pub blogs: HasMany<Blog> }
/// # #[model] pub struct Blog { pub id: i64, pub video_id: Option<i64>, pub title: String, pub subtitle: String, pub body: String }
///
/// let comments: SearchColumn<Video> = through(Video::posts, through(Post::comments, Comment::body));
/// let blogs: SearchColumn<Video> = through(Video::blogs, (Blog::title, Blog::subtitle, Blog::body));
/// ```
///
/// A full-text search ([`add_full_text`](crate::Search::add_full_text)) searches the columns
/// that one `through` lists together, so they need one full-text index on the related table.
///
/// # Panics
///
/// Building a search condition panics when `relation` isn't a relation method that `#[model]`
/// generated, as [`Relation::exists_where`] does.
pub fn through<M, R>(relation: R, columns: impl IntoColumns<R::Related>) -> SearchColumn<M>
where
    M: Model,
    R: Relation<M>,
{
    SearchColumn::of(ColumnKind::Through {
        relation: std::any::type_name::<R>(),
        exists: Arc::new(move |condition| relation.exists_where(condition)),
        columns: columns
            .into_columns()
            .into_iter()
            .map(|column| column.kind)
            .collect(),
    })
}

/// One or more columns that a search looks through for the model `M`.
///
/// A text column of `M` (`String` or `Option<String>`), a [`through`] column, a tuple of up to
/// twelve of them, an array or `Vec` of them, or `()` for none. Without columns, a search doesn't
/// filter the model, which suits a search without terms.
pub trait IntoColumns<M> {
    /// The columns, in order.
    fn into_columns(self) -> Vec<SearchColumn<M>>;
}

impl<M> IntoColumns<M> for () {
    fn into_columns(self) -> Vec<SearchColumn<M>> {
        Vec::new()
    }
}

impl<M> IntoColumns<M> for SearchColumn<M> {
    fn into_columns(self) -> Vec<SearchColumn<M>> {
        vec![self]
    }
}

impl<M: Model> IntoColumns<M> for Column<M, String> {
    fn into_columns(self) -> Vec<SearchColumn<M>> {
        vec![self.into()]
    }
}

impl<M: Model> IntoColumns<M> for Column<M, Option<String>> {
    fn into_columns(self) -> Vec<SearchColumn<M>> {
        vec![self.into()]
    }
}

impl<M, C: Into<SearchColumn<M>>> IntoColumns<M> for Vec<C> {
    fn into_columns(self) -> Vec<SearchColumn<M>> {
        self.into_iter().map(Into::into).collect()
    }
}

impl<M, C: Into<SearchColumn<M>>, const N: usize> IntoColumns<M> for [C; N] {
    fn into_columns(self) -> Vec<SearchColumn<M>> {
        self.into_iter().map(Into::into).collect()
    }
}

macro_rules! tuple_columns {
    ($($item:ident),+) => {
        impl<M, $($item: Into<SearchColumn<M>>),+> IntoColumns<M> for ($($item,)+) {
            #[allow(non_snake_case)]
            fn into_columns(self) -> Vec<SearchColumn<M>> {
                let ($($item,)+) = self;
                vec![$($item.into()),+]
            }
        }
    };
}

tuple_columns!(A);
tuple_columns!(A, B);
tuple_columns!(A, B, C);
tuple_columns!(A, B, C, D);
tuple_columns!(A, B, C, D, E);
tuple_columns!(A, B, C, D, E, F);
tuple_columns!(A, B, C, D, E, F, G);
tuple_columns!(A, B, C, D, E, F, G, H);
tuple_columns!(A, B, C, D, E, F, G, H, I);
tuple_columns!(A, B, C, D, E, F, G, H, I, J);
tuple_columns!(A, B, C, D, E, F, G, H, I, J, K);
tuple_columns!(A, B, C, D, E, F, G, H, I, J, K, L);
