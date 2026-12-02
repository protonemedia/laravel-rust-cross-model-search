//! The search: the models it looks through, how it matches and orders them, and running it.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::future::{Future, IntoFuture};
use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::Arc;

use laravel::db::{
    self, AnyConnection, AnyRow, Builder, Condition, Expr, FromRow, Order, Selection, Sql,
};
use laravel::model::{Column, Model, ModelList};
use laravel::pagination::{Paginator, SimplePaginator};

use crate::columns::{ColumnKind, IntoColumns, Pattern, TextColumn};
use crate::error::{MissingModelError, NoModelsError, OrderByRelevanceError};
use crate::result::{FromModel, Key, SearchResult};
use crate::sql::{self, Dialect};
use crate::terms::{Matching, Terms, sqlite_full_text_terms};

type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The names of the columns that each model's query selects for the union.
const REGISTRATION: &str = "__registration";
const VARIANT: &str = "__variant";
const ORDER: &str = "__order";
const RANK: &str = "__rank";
const RELEVANCE: &str = "__relevance";

/// The column that holds the key of the models of the variant numbered `variant`.
fn key_column(variant: usize) -> String {
    format!("__key_{variant}")
}

/// A search through several models at once, which returns one list of `H`, ordered and
/// optionally paginated.
///
/// `H` is the [`SearchResult`] enum with a variant for each model. Start the search with the
/// terms, add each model's query with the columns to search through, then run the search with
/// [`get`](Self::get), [`paginate`](Self::paginate), or [`count`](Self::count):
///
/// ```no_run
/// use cross_model_search::{Search, SearchResult};
/// # use laravel::model::{HasMany, model};
/// # #[model] pub struct Post { pub id: i64, pub video_id: Option<i64>, pub title: String, #[has_many] pub comments: HasMany<Comment> }
/// # #[model] pub struct Comment { pub id: i64, pub post_id: i64, pub body: String }
/// # #[model] pub struct Video { pub id: i64, pub title: String, pub subtitle: Option<String>, #[has_many] pub posts: HasMany<Post>, #[has_many] pub blogs: HasMany<Blog> }
/// # #[model] pub struct Blog { pub id: i64, pub video_id: Option<i64>, pub title: String, pub subtitle: String, pub body: String }
/// # #[derive(SearchResult)] enum Hit { Post(Post), Video(Video) }
/// # async fn example() -> laravel::Result<()> {
///
/// let hits = Hit::search("howto")
///     .add(Post::title)
///     .add((Video::title, Video::subtitle))
///     .order_by_desc()
///     .get()
///     .await?;
/// # Ok(()) }
/// ```
///
/// Each model's query selects its key, its order column, and which model it is, the queries are
/// combined with `union all`, and the database orders and paginates the combined rows. The search
/// then loads the models of each type with one query each, through the query you passed to
/// [`add`](Self::add), so its eager loads apply, and returns them in the union's order.
///
#[must_use = "a search does nothing until you call `get`, `paginate`, or `count`"]
pub struct Search<H> {
    terms: String,
    entries: Vec<Arc<dyn Entry<H>>>,
    options: Options,
}

impl<H> Clone for Search<H> {
    fn clone(&self) -> Self {
        Self {
            terms: self.terms.clone(),
            entries: self.entries.clone(),
            options: self.options.clone(),
        }
    }
}

impl<H> fmt::Debug for Search<H> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Search")
            .field("terms", &self.terms)
            .field(
                "models",
                &self
                    .entries
                    .iter()
                    .map(|entry| entry.describe())
                    .collect::<Vec<_>>(),
            )
            .field("options", &self.options)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Direction {
    Asc,
    Desc,
    Relevance,
}

#[derive(Clone, Debug)]
struct Options {
    direction: Direction,
    /// The variants in the order that `order_by_model` gives them.
    model_order: Option<Vec<usize>>,
    /// The order column of each variant that `order_by` sets, qualified with its table.
    order_columns: BTreeMap<usize, String>,
    begin_with_wildcard: bool,
    end_with_wildcard: bool,
    exact: bool,
    ignore_case: bool,
    parse: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            direction: Direction::Asc,
            model_order: None,
            order_columns: BTreeMap::new(),
            begin_with_wildcard: false,
            end_with_wildcard: true,
            exact: false,
            ignore_case: false,
            parse: true,
        }
    }
}

impl<H: SearchResult> Search<H> {
    /// Start a search for `terms` that returns `H`.
    ///
    /// A [`SearchResult`] derive gives `H` a `search` function that does the same, so
    /// `Hit::search("howto")` and `Search::<Hit>::new("howto")` start the same search. An empty
    /// `terms` matches every model.
    pub fn new(terms: impl Into<String>) -> Self {
        Self {
            terms: terms.into(),
            entries: Vec::new(),
            options: Options::default(),
        }
    }
}

impl<H: SearchResult> Search<H> {
    fn adding<M: Model>(mut self, entry: ModelEntry<M, H>) -> Self
    where
        H: FromModel<M>,
    {
        self.entries.push(Arc::new(entry));
        self
    }

    /// Search through every model of `columns`, matching the terms in them.
    ///
    /// `columns` is a text column (`Post::title`), a [`through`](crate::through) column, or a tuple
    /// of them, and the search adds the model they belong to. To filter the models or eager load
    /// their relations, use [`add_query`](Self::add_query).
    ///
    /// The results are ordered by the model's `updated_at` column, or by its key when the model has
    /// no `updated_at`. Set another column with [`order_by`](Self::order_by).
    #[allow(
        clippy::should_implement_trait,
        reason = "`add` adds a model, as Laravel PHP's `add` does"
    )]
    pub fn add<M: Model>(self, columns: impl IntoColumns<M>) -> Self
    where
        H: FromModel<M>,
    {
        self.add_query(<H as FromModel<M>>::query(), columns)
    }

    /// Search through the models that `query` returns, matching the terms in `columns`.
    ///
    /// `query` is a model query, such as `Post::query().filter(Post::is_published())`, which may
    /// filter the models and eager load relations with `with` or `with_count`. The search finds the
    /// models' keys with it, and loads the models with it. `columns` is what [`add`](Self::add)
    /// takes, or `()` for none.
    pub fn add_query<M: Model>(self, query: Builder<M>, columns: impl IntoColumns<M>) -> Self
    where
        H: FromModel<M>,
    {
        self.adding(ModelEntry::new(query, columns, None))
    }

    /// Search through every model of `columns` with the database's full-text search on them.
    ///
    /// On PostgreSQL and MySQL, the own columns of the model are one [`db::search`], and so are the
    /// columns of each [`through`](crate::through) relation, so each group needs one full-text
    /// index. The database reads the search as it's given, unparsed. SQLite has no full-text
    /// search, so there a term must appear in one of the columns, and a term with a `-` in front
    /// must appear in none.
    pub fn add_full_text<M: Model>(self, columns: impl IntoColumns<M>) -> Self
    where
        H: FromModel<M>,
    {
        self.add_full_text_query(<H as FromModel<M>>::query(), columns)
    }

    /// Like [`add_full_text`](Self::add_full_text), for the models that `query` returns, as
    /// [`add_query`](Self::add_query) takes it.
    pub fn add_full_text_query<M: Model>(
        self,
        query: Builder<M>,
        columns: impl IntoColumns<M>,
    ) -> Self
    where
        H: FromModel<M>,
    {
        self.add_full_text_query_with(query, columns, |search| search)
    }

    /// Like [`add_full_text`](Self::add_full_text), with `configure` choosing how the database
    /// reads the terms, such as `db::Search::boolean` on MySQL or `db::Search::websearch` on
    /// PostgreSQL. SQLite ignores it.
    pub fn add_full_text_with<M: Model>(
        self,
        columns: impl IntoColumns<M>,
        configure: impl Fn(db::Search) -> db::Search + Send + Sync + 'static,
    ) -> Self
    where
        H: FromModel<M>,
    {
        self.add_full_text_query_with(<H as FromModel<M>>::query(), columns, configure)
    }

    /// Like [`add_full_text_with`](Self::add_full_text_with), for the models that `query` returns,
    /// as [`add_query`](Self::add_query) takes it.
    pub fn add_full_text_query_with<M: Model>(
        self,
        query: Builder<M>,
        columns: impl IntoColumns<M>,
        configure: impl Fn(db::Search) -> db::Search + Send + Sync + 'static,
    ) -> Self
    where
        H: FromModel<M>,
    {
        self.adding(ModelEntry::new(query, columns, Some(Arc::new(configure))))
    }

    /// Order the results from the lowest value of each model's order column to the highest. This
    /// is the default.
    pub fn order_by_asc(mut self) -> Self {
        self.options.direction = Direction::Asc;
        self
    }

    /// Order the results from the highest value of each model's order column to the lowest.
    pub fn order_by_desc(mut self) -> Self {
        self.options.direction = Direction::Desc;
        self
    }

    /// Order the results by how often the terms appear in each model's columns, most often first.
    ///
    /// A full-text search on PostgreSQL or MySQL orders by the database's relevance score
    /// instead. A search without terms orders by the order column, lowest first. The search fails
    /// with [`OrderByRelevanceError`] when a model's columns include a [`through`](crate::through)
    /// relation.
    pub fn order_by_relevance(mut self) -> Self {
        self.options.direction = Direction::Relevance;
        self
    }

    /// Order the results by model first, in the order of the tuple `O`, such as
    /// `order_by_model::<(Post, Video)>()`. Models that `O` leaves out come last. Within a model,
    /// the other ordering applies.
    pub fn order_by_model<O: ModelOrder<H>>(mut self) -> Self {
        self.options.model_order = Some(O::variants());
        self
    }

    /// Search for the whole search as one term, instead of splitting it into words. Searching for
    /// a phrase in double quotes does the same for that phrase.
    pub fn dont_parse_term(mut self) -> Self {
        self.options.parse = false;
        self
    }

    /// Make an [`exact_match`](Self::exact_match) ignore case. Other matches already ignore case
    /// as the database's `like` does: always on PostgreSQL, and with the default collations on
    /// MySQL and SQLite.
    pub fn ignore_case(mut self) -> Self {
        self.options.ignore_case = true;
        self
    }

    /// Put a wildcard before each term, so it matches anywhere in a value rather than only at its
    /// start.
    pub fn begin_with_wildcard(mut self) -> Self {
        self.options.begin_with_wildcard = true;
        self
    }

    /// Leave out the wildcard after each term, so it no longer matches just the start of a value.
    /// With [`begin_with_wildcard`](Self::begin_with_wildcard), a term then matches the end of a
    /// value. Without it, a term matches a value that is the whole term, ignoring case.
    pub fn dont_end_with_wildcard(mut self) -> Self {
        self.options.end_with_wildcard = false;
        self
    }

    /// Match values that equal a term exactly, with `=` instead of `like`, so `foo` doesn't match
    /// `foobar`. Case matters, unless [`ignore_case`](Self::ignore_case) is on.
    pub fn exact_match(mut self) -> Self {
        self.options.exact = true;
        self.options.begin_with_wildcard = false;
        self.options.end_with_wildcard = false;
        self
    }

    /// Apply `clauses` to the search when `condition` is true, such as adding a model only for
    /// some users.
    pub fn when(self, condition: bool, clauses: impl FnOnce(Self) -> Self) -> Self {
        if condition { clauses(self) } else { self }
    }

    /// Apply `clauses` to the search with the value inside `value` when it's `Some`, such as a
    /// model to search through that a request may ask for.
    pub fn when_some<V>(self, value: Option<V>, clauses: impl FnOnce(Self, V) -> Self) -> Self {
        match value {
            Some(value) => clauses(self, value),
            None => self,
        }
    }

    /// Return the results a page at a time, `per_page` results per page, with a [`Paginator`] that
    /// knows the total number of results. Awaiting it runs the search.
    ///
    /// The page number comes from the request's `page` query parameter, and the page links keep
    /// the request's whole query string, so page 2 of `/search?q=rust` keeps `q=rust`. Call
    /// [`page_name`](PaginatedSearch::page_name) or [`page`](PaginatedSearch::page) before
    /// awaiting to change either.
    pub fn paginate(&self, per_page: u64) -> PaginatedSearch<H> {
        PaginatedSearch {
            search: self.clone(),
            page: PageOptions::new(per_page),
        }
    }

    /// Return the results a page at a time, as [`paginate`](Self::paginate) does, with a
    /// [`SimplePaginator`] that only knows whether another page follows, which saves counting
    /// every result.
    pub fn simple_paginate(&self, per_page: u64) -> SimplePaginatedSearch<H> {
        SimplePaginatedSearch {
            search: self.clone(),
            page: PageOptions::new(per_page),
        }
    }

    /// Run the search and return every result, in order.
    ///
    /// # Errors
    ///
    /// Returns [`NoModelsError`] when the search has no models, [`OrderByRelevanceError`] when it
    /// orders by relevance through a relation, [`MissingModelError`] when a model disappears
    /// between the search and loading it, and an error when a query fails.
    pub async fn get(&self) -> laravel::Result<Vec<H>> {
        let rows: Vec<Row<H>> = self.compiled()?.get().await?;
        self.hydrate(rows).await
    }

    /// Count the results, without loading them.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`get`](Self::get).
    pub async fn count(&self) -> laravel::Result<u64> {
        self.compiled()?.count().await
    }

    /// The SQL of the query that finds the results, on the connection of the first model, for
    /// debugging and tests.
    ///
    /// # Errors
    ///
    /// Returns an error when the search has no models, the connection can't be resolved, or the
    /// query doesn't compile for its database.
    pub fn to_sql(&self) -> laravel::Result<Sql> {
        self.compiled()?.to_sql()
    }

    /// The union of each model's query, ordered.
    fn compiled(&self) -> laravel::Result<Builder> {
        let terms = self.terms.as_str();
        let first = self.entries.first().ok_or(NoModelsError)?;
        let dialect = Dialect::new(first.connection()?);
        let terms = Terms::new(terms, self.options.parse, self.options.ignore_case);
        let options = &self.options;
        let relevance = options.direction == Direction::Relevance && !terms.is_empty();

        // A key column for each model type. PostgreSQL types a bare `null` as text, so a column
        // that is `null` in two queries of the union wouldn't combine with a key in a third.
        let mut keys = BTreeMap::new();
        for entry in &self.entries {
            let variant = entry.variant();
            keys.entry(variant).or_insert_with(|| {
                if dialect.is_postgres() {
                    entry.typed_null(key_column(variant))
                } else {
                    sql::null().alias(key_column(variant))
                }
            });
        }

        let plan = Plan {
            dialect,
            terms: &terms,
            matching: Matching::new(
                options.begin_with_wildcard,
                options.end_with_wildcard,
                options.exact,
            ),
            ignore_case: options.ignore_case,
            relevance,
            keys,
        };
        let queries = self
            .entries
            .iter()
            .enumerate()
            .map(|(registration, entry)| {
                let rank = options.model_order.as_ref().map(|order| {
                    order
                        .iter()
                        .position(|variant| *variant == entry.variant())
                        .unwrap_or(order.len())
                });
                match options.order_columns.get(&entry.variant()) {
                    Some(column) => {
                        entry
                            .ordered_by(column.clone())
                            .query(&plan, registration, rank)
                    }
                    None => entry.query(&plan, registration, rank),
                }
            })
            .collect::<laravel::Result<Vec<_>>>()?;

        let direction = match options.direction {
            Direction::Desc => db::Direction::Desc,
            Direction::Asc | Direction::Relevance => db::Direction::Asc,
        };
        let mut union = db::union_all(queries);
        if options.model_order.is_some() {
            union = union.order_by(ordered(RANK, direction));
        }
        if relevance {
            union = union.order_by(db::col(RELEVANCE).desc());
        }
        union = union.order_by(ordered(ORDER, direction));

        // Rows that tie keep the order in which the models were added, and then their keys, so
        // that a page holds the same rows each time.
        union = union.order_by(db::col(REGISTRATION).asc());
        for variant in plan.keys.keys() {
            union = union.order_by(db::col(key_column(*variant)).asc());
        }

        Ok(union)
    }

    /// Load the model of each row, in the rows' order.
    async fn hydrate(&self, rows: Vec<Row<H>>) -> laravel::Result<Vec<H>> {
        let count = rows.len();
        let mut groups: Vec<Vec<(usize, Key)>> = self.entries.iter().map(|_| Vec::new()).collect();
        for (position, row) in rows.into_iter().enumerate() {
            groups
                .get_mut(row.registration)
                .ok_or_else(|| mismatch("a row names a model that the search didn't add"))?
                .push((position, row.key));
        }

        let mut hits: Vec<Option<H>> = (0..count).map(|_| None).collect();
        for (entry, keys) in self.entries.iter().zip(groups) {
            if keys.is_empty() {
                continue;
            }
            for (position, hit) in entry.load(keys).await? {
                hits[position] = Some(hit);
            }
        }

        // Each load returns a hit for each of its keys or fails, so every position is filled.
        hits.into_iter()
            .map(|hit| hit.ok_or_else(|| mismatch("the search loaded no model for a row")))
            .collect()
    }
}

/// The error for rows that don't fit the search, which `SearchResult` implementations that number
/// their variants differently from their `FromModel` implementations cause.
fn mismatch(message: &str) -> laravel::Error {
    laravel::Error::msg(format!(
        "{message}; check that `SearchResult::decode_key` numbers the variants as `FromModel::VARIANT` does"
    ))
}

impl<H: SearchResult> Search<H> {
    /// Order the results of model `M` by `column`, instead of its `updated_at` column or key.
    /// The column orders every `M` the search adds, before or after this call, and a search that
    /// doesn't add `M` ignores it, so a model added only under a condition may still have its
    /// order column.
    ///
    /// The search compares the order columns of all models with each other, so give them
    /// comparable types, such as each model's publication date. PostgreSQL compares them as
    /// text, which orders dates and times correctly, but not numbers.
    pub fn order_by<M: Model, T>(mut self, column: Column<M, T>) -> Self
    where
        H: FromModel<M>,
    {
        self.options.order_columns.insert(
            <H as FromModel<M>>::VARIANT,
            format!("{}.{}", M::META.table, column.name()),
        );
        self
    }
}

fn ordered(column: &str, direction: db::Direction) -> Order {
    match direction {
        db::Direction::Asc => db::col(column).asc(),
        db::Direction::Desc => db::col(column).desc(),
    }
}

/// A tuple of models, in the order that [`Search::order_by_model`] orders the results by.
pub trait ModelOrder<H> {
    /// The variants of the models, in order.
    fn variants() -> Vec<usize>;
}

macro_rules! model_order {
    ($($model:ident),+) => {
        impl<H, $($model: Model),+> ModelOrder<H> for ($($model,)+)
        where
            H: $(FromModel<$model> +)+
        {
            fn variants() -> Vec<usize> {
                vec![$(<H as FromModel<$model>>::VARIANT),+]
            }
        }
    };
}

model_order!(A);
model_order!(A, B);
model_order!(A, B, C);
model_order!(A, B, C, D);
model_order!(A, B, C, D, E);
model_order!(A, B, C, D, E, F);
model_order!(A, B, C, D, E, F, G);
model_order!(A, B, C, D, E, F, G, I);
model_order!(A, B, C, D, E, F, G, I, J);
model_order!(A, B, C, D, E, F, G, I, J, K);
model_order!(A, B, C, D, E, F, G, I, J, K, N);
model_order!(A, B, C, D, E, F, G, I, J, K, N, O);

#[derive(Clone, Debug)]
struct PageOptions {
    per_page: u64,
    name: Option<String>,
    page: Option<u64>,
}

impl PageOptions {
    const fn new(per_page: u64) -> Self {
        Self {
            per_page,
            name: None,
            page: None,
        }
    }
}

/// A [`Search`] that returns a page of results with a [`Paginator`].
#[derive(Clone, Debug)]
#[must_use = "a page does nothing until you `.await` it"]
pub struct PaginatedSearch<H> {
    search: Search<H>,
    page: PageOptions,
}

impl<H: SearchResult> PaginatedSearch<H> {
    /// Read the page number from the query parameter `name` instead of `page`, and write it to
    /// that parameter in the page links. With different names, one page may show two paginated
    /// searches.
    pub fn page_name(mut self, name: impl Into<String>) -> Self {
        self.page.name = Some(name.into());
        self
    }

    /// Return page `page` instead of the page that the request asks for. `None` returns the
    /// request's page.
    pub fn page(mut self, page: impl Into<Option<u64>>) -> Self {
        self.page.page = page.into();
        self
    }
}

/// Awaiting the page runs the search.
///
/// # Errors
///
/// Fails as [`Search::get`] does.
impl<H: SearchResult> IntoFuture for PaginatedSearch<H> {
    type Output = laravel::Result<Paginator<H>>;
    type IntoFuture = BoxFuture<'static, Self::Output>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            let mut paginate = self
                .search
                .compiled()?
                .paginate::<Row<H>>(self.page.per_page)
                .page(self.page.page);
            if let Some(name) = &self.page.name {
                paginate = paginate.page_name(name.clone());
            }
            let page = paginate.await?;

            let mut rows = Vec::new();
            let page = page.map(|row| rows.push(row));
            let mut hits = self.search.hydrate(rows).await?.into_iter();

            Ok(page
                .map(|()| hits.next().expect("`hydrate` returns a hit for each row"))
                .with_query_string())
        })
    }
}

/// A [`Search`] that returns a page of results with a [`SimplePaginator`].
#[derive(Clone, Debug)]
#[must_use = "a page does nothing until you `.await` it"]
pub struct SimplePaginatedSearch<H> {
    search: Search<H>,
    page: PageOptions,
}

impl<H: SearchResult> SimplePaginatedSearch<H> {
    /// Read the page number from the query parameter `name` instead of `page`, and write it to
    /// that parameter in the page links. With different names, one page may show two paginated
    /// searches.
    pub fn page_name(mut self, name: impl Into<String>) -> Self {
        self.page.name = Some(name.into());
        self
    }

    /// Return page `page` instead of the page that the request asks for. `None` returns the
    /// request's page.
    pub fn page(mut self, page: impl Into<Option<u64>>) -> Self {
        self.page.page = page.into();
        self
    }
}

/// Awaiting the page runs the search.
///
/// # Errors
///
/// Fails as [`Search::get`] does.
impl<H: SearchResult> IntoFuture for SimplePaginatedSearch<H> {
    type Output = laravel::Result<SimplePaginator<H>>;
    type IntoFuture = BoxFuture<'static, Self::Output>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            let mut paginate = self
                .search
                .compiled()?
                .simple_paginate::<Row<H>>(self.page.per_page)
                .page(self.page.page);
            if let Some(name) = &self.page.name {
                paginate = paginate.page_name(name.clone());
            }
            let page = paginate.await?;

            let mut rows = Vec::new();
            let page = page.map(|row| rows.push(row));
            let mut hits = self.search.hydrate(rows).await?.into_iter();

            Ok(page
                .map(|()| hits.next().expect("`hydrate` returns a hit for each row"))
                .with_query_string())
        })
    }
}

/// A row of the union: which model it is and its key.
struct Row<H> {
    registration: usize,
    key: Key,
    hit: PhantomData<fn() -> H>,
}

impl<H: SearchResult> FromRow for Row<H> {
    fn from_row(row: &AnyRow) -> laravel::Result<Self> {
        let registration = usize::try_from(row.try_get::<i64>(REGISTRATION)?)?;
        let variant = usize::try_from(row.try_get::<i64>(VARIANT)?)?;

        Ok(Self {
            registration,
            key: H::decode_key(variant, row, &key_column(variant))?,
            hit: PhantomData,
        })
    }
}

/// What every model's query needs to know about the search.
struct Plan<'a> {
    dialect: Dialect,
    terms: &'a Terms,
    matching: Matching,
    ignore_case: bool,
    relevance: bool,
    /// The key column of each model type, as a model of another type selects it.
    keys: BTreeMap<usize, Selection>,
}

impl Plan<'_> {
    /// Matches `term` in `column`.
    fn term(&self, column: &TextColumn, term: &str) -> Condition {
        match self.matching {
            Matching::StartsWith => column.matches(Pattern::StartsWith(term)),
            Matching::EndsWith => column.matches(Pattern::EndsWith(term)),
            Matching::Contains => column.matches(Pattern::Contains(term)),
            Matching::Exact if !self.ignore_case => column.matches(Pattern::Equals(term)),
            Matching::Whole | Matching::Exact => self.dialect.equals_ignoring_case(column, term),
        }
    }

    /// Matches any term in any of `columns`.
    fn like(&self, columns: &[ColumnKind]) -> Condition {
        db::any(columns.iter().map(|column| match column {
            ColumnKind::Own(column) => {
                db::any(self.terms.terms.iter().map(|term| self.term(column, term)))
            }
            ColumnKind::Through {
                exists, columns, ..
            } => exists(self.like(columns)),
        }))
    }

    /// The full-text search of `columns`, with each relation's columns searched in its own
    /// `exists` subquery.
    fn full_text(&self, columns: &[ColumnKind], configure: &Configure) -> Option<Condition> {
        let own = own_columns(columns);
        let mut conditions = Vec::new();
        if !own.is_empty() {
            conditions.push(if self.dialect.is_sqlite() {
                self.sqlite_full_text(&own)
            } else {
                configure(self.search(&own)).into()
            });
        }
        for column in columns {
            if let ColumnKind::Through {
                exists, columns, ..
            } = column
                && let Some(condition) = self.full_text(columns, configure)
            {
                conditions.push(exists(condition));
            }
        }

        (!conditions.is_empty()).then(|| db::any(conditions))
    }

    fn search(&self, columns: &[&TextColumn]) -> db::Search {
        db::search(
            columns.iter().map(|column| db::col(column.qualified())),
            self.terms.raw.clone(),
        )
    }

    /// SQLite has no full-text search, so each term must appear in one of the columns, and each
    /// term with a `-` in front must appear in none.
    fn sqlite_full_text(&self, columns: &[&TextColumn]) -> Condition {
        let (required, excluded) = sqlite_full_text_terms(&self.terms.raw);
        let required = required.into_iter().map(|term| {
            db::any(
                columns
                    .iter()
                    .map(|column| column.matches(Pattern::Contains(term))),
            )
        });
        let excluded = excluded.into_iter().flat_map(|term| {
            columns
                .iter()
                .map(move |column| column.matches(Pattern::Lacks(term)))
        });

        db::all(required.chain(excluded))
    }
}

fn own_columns(columns: &[ColumnKind]) -> Vec<&TextColumn> {
    columns
        .iter()
        .filter_map(|column| match column {
            ColumnKind::Own(column) => Some(column),
            ColumnKind::Through { .. } => None,
        })
        .collect()
}

type Configure = Arc<dyn Fn(db::Search) -> db::Search + Send + Sync>;

/// A model added to a search, without its type.
trait Entry<H>: Send + Sync {
    fn describe(&self) -> String;

    fn variant(&self) -> usize;

    /// The connection the model's queries run on.
    fn connection(&self) -> laravel::Result<AnyConnection>;

    /// The entry with another order column.
    fn ordered_by(&self, column: String) -> Arc<dyn Entry<H>>;

    /// A `null` with the type of the model's key, selected as `alias`.
    fn typed_null(&self, alias: String) -> Selection;

    /// The model's part of the union.
    fn query(
        &self,
        plan: &Plan<'_>,
        registration: usize,
        rank: Option<usize>,
    ) -> laravel::Result<Builder>;

    /// Load the models of `keys`, each paired with its position in the results.
    fn load(&self, keys: Vec<(usize, Key)>)
    -> BoxFuture<'static, laravel::Result<Vec<(usize, H)>>>;
}

struct ModelEntry<M: Model, H> {
    query: Builder<M>,
    columns: Vec<ColumnKind>,
    /// The order column, qualified with its table.
    order: String,
    full_text: Option<Configure>,
    hit: PhantomData<fn() -> H>,
}

impl<M: Model, H> Clone for ModelEntry<M, H> {
    fn clone(&self) -> Self {
        Self {
            query: self.query.clone(),
            columns: self.columns.clone(),
            order: self.order.clone(),
            full_text: self.full_text.clone(),
            hit: PhantomData,
        }
    }
}

impl<M: Model, H: FromModel<M>> ModelEntry<M, H> {
    fn new(query: Builder<M>, columns: impl IntoColumns<M>, full_text: Option<Configure>) -> Self {
        let order = M::META
            .updated_at
            .as_ref()
            .map_or_else(|| M::META.key.name(), |stamp| stamp.name);

        Self {
            query,
            columns: columns
                .into_columns()
                .into_iter()
                .map(|column| column.kind)
                .collect(),
            order: format!("{}.{order}", M::META.table),
            full_text,
            hit: PhantomData,
        }
    }

    /// How often the terms appear in the model's columns, or the database's full-text relevance.
    fn relevance(&self, plan: &Plan<'_>) -> laravel::Result<Expr> {
        if self
            .columns
            .iter()
            .any(|column| matches!(column, ColumnKind::Through { .. }))
        {
            return Err(OrderByRelevanceError.into());
        }
        let own = own_columns(&self.columns);
        match &self.full_text {
            Some(configure) if !plan.dialect.is_sqlite() && !own.is_empty() => {
                Ok(configure(plan.search(&own)).relevance())
            }
            _ => Ok(plan.dialect.occurrences(own, &plan.terms.terms)?.into()),
        }
    }

    fn condition(&self, plan: &Plan<'_>) -> Option<Condition> {
        if plan.terms.is_empty() || self.columns.is_empty() {
            return None;
        }
        match &self.full_text {
            Some(configure) => plan.full_text(&self.columns, configure),
            None => Some(plan.like(&self.columns)),
        }
    }
}

impl<M: Model, H: FromModel<M>> Entry<H> for ModelEntry<M, H> {
    fn describe(&self) -> String {
        format!("{} {:?}", M::META.name, self.columns)
    }

    fn variant(&self) -> usize {
        H::VARIANT
    }

    fn connection(&self) -> laravel::Result<AnyConnection> {
        match M::META.connection {
            Some(name) => db::connection(name),
            None => db::default_connection(),
        }
    }

    fn ordered_by(&self, column: String) -> Arc<dyn Entry<H>> {
        Arc::new(Self {
            order: column,
            ..self.clone()
        })
    }

    fn typed_null(&self, alias: String) -> Selection {
        // A subquery that finds no row is a `null` of the key column's type.
        self.query
            .clone()
            .filter(db::raw!("1 = 0"))
            .select_column(M::META.key)
            .alias(alias)
    }

    fn query(
        &self,
        plan: &Plan<'_>,
        registration: usize,
        rank: Option<usize>,
    ) -> laravel::Result<Builder> {
        let mut columns = vec![
            sql::number(registration).alias(REGISTRATION),
            sql::number(H::VARIANT).alias(VARIANT),
        ];
        for (variant, null) in &plan.keys {
            columns.push(if *variant == H::VARIANT {
                M::META.key.expr().alias(key_column(*variant))
            } else {
                null.clone()
            });
        }
        columns.push(plan.dialect.order_column(&self.order).alias(ORDER));
        if let Some(rank) = rank {
            columns.push(sql::number(rank).alias(RANK));
        }
        if plan.relevance {
            columns.push(self.relevance(plan)?.alias(RELEVANCE));
        }

        let query = self
            .query
            .clone()
            .select_column(M::META.key)
            .select(columns);

        Ok(match self.condition(plan) {
            Some(condition) => query.filter(condition),
            None => query,
        })
    }

    fn load(
        &self,
        keys: Vec<(usize, Key)>,
    ) -> BoxFuture<'static, laravel::Result<Vec<(usize, H)>>> {
        let query = self.query.clone();
        Box::pin(async move {
            let keys = keys
                .into_iter()
                .map(|(position, key)| {
                    let key = key
                        .of::<M>()
                        .ok_or_else(|| mismatch("a row's key isn't a key of its model"))?;
                    Ok((position, key.clone()))
                })
                .collect::<laravel::Result<Vec<(usize, M::Key)>>>()?;

            // How many results each model is, so the last one takes the model without a clone.
            let mut uses: HashMap<M::Key, usize> = HashMap::new();
            for (_, key) in &keys {
                *uses.entry(key.clone()).or_default() += 1;
            }
            let models = query
                .filter(M::META.key.is_in(uses.keys().cloned().collect::<Vec<_>>()))
                .get()
                .await?;
            let mut found: HashMap<M::Key, M> = models.keys().into_iter().zip(models).collect();

            keys.into_iter()
                .map(|(position, key)| {
                    let last = uses.get_mut(&key).is_some_and(|uses| {
                        *uses -= 1;
                        *uses == 0
                    });
                    let model = if last {
                        found.remove(&key)
                    } else {
                        found.get(&key).cloned()
                    };
                    let model = model.ok_or_else(|| MissingModelError {
                        model: M::META.name,
                        key: key.to_string(),
                    })?;

                    Ok((position, H::from_model(model)))
                })
                .collect()
        })
    }
}
