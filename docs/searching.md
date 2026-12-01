---
title: Searching
description: Search several models at once, match terms with wildcards or exactly, sort the combined results, and paginate them.
---

# Searching

## Basic Usage {#basic-usage}

Start your search by adding one or more models to search through. Call the `add` method with the model and the column you'd like to search through, then run the search with the search term.

In Laravel PHP, `add` takes the model's class name, and the `search` method takes the term and returns an Eloquent collection. In Laravel Rust, the term starts the search, `add` takes the model's query and its typed column, and the `get` method returns a `Vec` of your [result type](/installation#declaring-the-result-type):

::: code-group

```php [Laravel PHP]
use ProtoneMedia\LaravelCrossEloquentSearch\Search;

$results = Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->search('howto');
```

```rust [Laravel Rust]
let hits = Hit::search("howto")
    .add(Post::query(), Post::title)
    .add(Video::query(), Video::title)
    .get()
    .await?;
```

:::

The results are sorted in ascending order by the *updated* column by default, which is the `updated_at` column in most cases. Models without timestamps are sorted by their primary key. You may also [order by another column](#ordering-by-a-column).

Laravel PHP reads the *updated* column from the model, so a [customized](https://laravel.com/docs/master/eloquent#timestamps) `UPDATED_AT` constant or `getUpdatedAtColumn` method changes it. Laravel Rust uses the model's `updated_at` field.

<a id="starting-with-new"></a>

### Starting a Search {#starting-a-search}

To keep your indentation consistent, you may start a Laravel PHP search with the `new` method on the facade. In Laravel Rust, `Search::new` does the same as your result type's `search` function, which helps when the type implements [`SearchResult` by hand](/how-it-works#implementing-searchresult-by-hand):

::: code-group

```php [Laravel PHP]
Search::new()
    ->add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->search('howto');
```

```rust [Laravel Rust]
use cross_model_search::Search;

Search::<Hit>::new("howto")
    .add(Post::query(), Post::title)
    .add(Video::query(), Video::title)
    .get()
    .await?;
```

:::

### Handling the Results {#handling-the-results}

A Laravel PHP search returns the models themselves. A Laravel Rust search returns a variant of your enum for each result, so you handle each model with a `match`. The compiler reports a model that you add to the enum but forget to handle:

::: code-group

```php [Laravel PHP]
foreach ($results as $result) {
    echo match (true) {
        $result instanceof Post => "Post: {$result->title}",
        $result instanceof Video => "Video: {$result->title}",
    };
}
```

```rust [Laravel Rust]
for hit in &hits {
    match hit {
        Hit::Post(post) => println!("Post: {}", post.title),
        Hit::Video(video) => println!("Video: {}", video.title),
        Hit::Comment(comment) => println!("Comment: {}", comment.body),
        Hit::Blog(blog) => println!("Blog: {}", blog.title),
        Hit::Page(page) => println!("Page: {}", page.title),
    }
}
```

:::

### Conditional Clauses {#conditional-clauses}

The `when` method applies clauses only when a condition is true. For example, you may search posts only for verified users and videos only for admins:

::: code-group

```php [Laravel PHP]
// $user is the authenticated user.
Search::new()
    ->when($user->isVerified(), fn ($search) => $search->add(Post::class, 'title'))
    ->when($user->isAdmin(), fn ($search) => $search->add(Video::class, 'title'))
    ->search('howto');
```

```rust [Laravel Rust]
// user is the authenticated user.
Hit::search("howto")
    .when(user.is_verified(), |search| search.add(Post::query(), Post::title))
    .when(user.is_admin(), |search| search.add(Video::query(), Video::title))
    .get()
    .await?;
```

:::

A search without any models fails, as described in [Errors](/how-it-works#errors).

To apply clauses with an optional value, pass the value to `when` in Laravel PHP, which hands it to the closure when it's truthy. Laravel Rust has the `when_some` method for an `Option`:

::: code-group

```php [Laravel PHP]
// $minimumViews is an optional filter, such as a query parameter.
Search::add(Post::class, 'title')
    ->when($minimumViews, fn ($search, $views) => $search->add(Video::where('views', '>=', $views), 'title'))
    ->search('howto');
```

```rust [Laravel Rust]
// minimum_views is an optional filter, such as a query parameter.
Hit::search("howto")
    .add(Post::query(), Post::title)
    .when_some(minimum_views, |search, views| {
        search.add(Video::query().filter(Video::views.ge(views)), Video::title)
    })
    .get()
    .await?;
```

:::

### Reusing a Search {#tapping-into-the-searcher}

In Laravel PHP, the `tap` method hands the searcher to a closure in the middle of a chain. In Laravel Rust, a search is a plain value, so you may write a function that takes and returns it, and call that function wherever the same clauses apply:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->tap(fn ($searcher) => $searcher->orderByDesc())
    ->search('laravel');
```

<!-- rust-check: run latest("laravel") -->
```rust [Laravel Rust]
use cross_model_search::Search;

fn newest_first(search: Search<Hit>) -> Search<Hit> {
    search.order_by_desc()
}

pub async fn latest(terms: &str) -> laravel::Result<Vec<Hit>> {
    newest_first(
        Hit::search(terms)
            .add(Post::query(), Post::title)
            .add(Video::query(), Video::title),
    )
    .get()
    .await
}
```

:::

A Laravel Rust search may also be cloned and run more than once, and its `Debug` output lists its terms, models, and options.

## Matching Terms {#matching-terms}

The search splits the search term into keywords and matches each keyword in each column. The options below change how a keyword matches.

### Wildcards {#wildcards}

By default, each keyword gets a wildcard at its end, for partial matching. The search term `apple ios` matches values that start with `apple` or with `ios`. To match a keyword anywhere in a value, call the `beginWithWildcard` method, which matches `%apple%` and `%ios%`:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->beginWithWildcard()
    ->search('os');
```

```rust [Laravel Rust]
Hit::search("os")
    .add(Post::query(), Post::title)
    .add(Video::query(), Video::title)
    .begin_with_wildcard(true)
    .get()
    .await?;
```

:::

*Note: in version 1 of the Laravel PHP package, this method was called `startWithWildcard`.*

To stop adding a wildcard to the end of each keyword, call the `endWithWildcard` method with `false`. This example matches titles that end with *os*, such as *macOS*:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->beginWithWildcard()
    ->endWithWildcard(false)
    ->search('os');
```

```rust [Laravel Rust]
Hit::search("os")
    .add(Post::query(), Post::title)
    .add(Video::query(), Video::title)
    .begin_with_wildcard(true)
    .end_with_wildcard(false)
    .get()
    .await?;
```

:::

The Laravel PHP methods take `true` by default, and the Laravel Rust methods take the `bool` you pass.

The two implementations treat a few terms differently:

| | Laravel PHP | Laravel Rust |
| --- | --- | --- |
| `%` and `_` in a term | Wildcards, so `100%` also matches `1000` | Match only themselves |
| Case | Ignored on MySQL and SQLite with their default collations. Compared on PostgreSQL, unless you call [`ignoreCase`](#ignoring-case). | Ignored on every database. PostgreSQL uses `ilike`. |
| Both wildcards off | `column LIKE 'term'` | `lower(column) = lower(term)` |

### Exact Match {#exact-match}

To match only values that equal a keyword, call the `exactMatch` method. It turns off both wildcards and compares with `=` instead of `LIKE`, so only records with the title "Laravel" match, not titles that contain "Laravel":

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->exactMatch()
    ->search('Laravel');
```

```rust [Laravel Rust]
Hit::search("Laravel")
    .add(Post::query(), Post::title)
    .add(Video::query(), Video::title)
    .exact_match()
    .get()
    .await?;
```

:::

The database's collation decides whether case matters for `=`. The default collations of PostgreSQL and SQLite compare case, and MySQL's don't.

### Ignoring Case {#ignoring-case}

The `ignoreCase` method lowercases each keyword and compares it with the lowercased column. Combined with an exact match, it finds *Laravel*, *laravel*, and *LARAVEL*, but not *Laravel tips*:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->exactMatch()
    ->ignoreCase()
    ->search('laravel');
```

```rust [Laravel Rust]
Hit::search("laravel")
    .add(Post::query(), Post::title)
    .exact_match()
    .ignore_case(true)
    .get()
    .await?;
```

:::

Laravel Rust's other matches already ignore case, so `ignore_case` only changes exact matches there. In Laravel PHP, it also makes `LIKE` matches ignore case on PostgreSQL.

### Multi-word Search {#multi-word-search}

Multi-word search is supported out of the box. Wrap a phrase in double quotes to search for it as one keyword:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->search('"macos big sur"');
```

```rust [Laravel Rust]
Hit::search("\"macos big sur\"")
    .add(Post::query(), Post::title)
    .add(Video::query(), Video::title)
    .get()
    .await?;
```

:::

To search for the whole term as one keyword without quotes, call the `dontParseTerm` method:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->dontParseTerm()
    ->search('macos big sur');
```

```rust [Laravel Rust]
Hit::search("macos big sur")
    .add(Post::query(), Post::title)
    .add(Video::query(), Video::title)
    .dont_parse_term()
    .get()
    .await?;
```

:::

Both implementations split terms as PHP's `str_getcsv` does: spaces separate the keywords, and double quotes keep a phrase together. The [standalone parser](/results#standalone-parser) runs the same parser on its own.

## Sorting {#sorting}

The database sorts the combined results of every model, so a page of results is in the right order even when it mixes models.

### Ordering by a Column {#ordering-by-a-column}

To sort the results by another column, pass the column to the `add` method as its third argument in Laravel PHP, or call the `order_by` method in Laravel Rust. Call the `orderByDesc` method to sort the results in descending order:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title', 'published_at')
    ->add(Video::class, 'title', 'released_at')
    ->orderByDesc()
    ->search('learn');
```

```rust [Laravel Rust]
Hit::search("learn")
    .add(Post::query(), Post::title)
    .add(Video::query(), Video::title)
    .order_by(Post::published_at)
    .order_by(Video::released_at)
    .order_by_desc()
    .get()
    .await?;
```

:::

Laravel Rust's `order_by` orders the model that the column belongs to, so `Post::published_at` orders the posts. The model must be in the search, and a search that adds the same model twice orders the one added last.

The search compares the order columns of all models with each other, so give them comparable types, such as each model's publication date. On PostgreSQL, the order columns are compared as text, because PostgreSQL combines the rows of a union only when each column has one type. Dates and times sort correctly as text, but numbers don't: `10` sorts before `9`.

Laravel Rust breaks ties between equal values by the order in which you added the models, and then by their keys, so each page holds the same results every time. Laravel PHP leaves the order of ties to the database.

### Ordering by Relevance {#ordering-by-relevance}

The `orderByRelevance` method sorts the results by the number of occurrences of the search terms. Imagine these two sentences:

* Apple introduces iPhone 13 and iPhone 13 mini
* Apple unveils new iPad mini with breakthrough performance in stunning new design

A search for *Apple iPad* puts the second sentence first, as it holds more matches of the search terms:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->beginWithWildcard()
    ->orderByRelevance()
    ->search('Apple iPad');
```

```rust [Laravel Rust]
Hit::search("Apple iPad")
    .add(Post::query(), Post::title)
    .begin_with_wildcard(true)
    .order_by_relevance()
    .get()
    .await?;
```

:::

Ordering by relevance is *not* supported when you search through (nested) relationships. Such a search fails, as described in [Errors](/how-it-works#errors).

Laravel PHP counts term occurrences for every model, including models you add with `addFullText`. Laravel Rust orders a model added with [`add_full_text`](/columns-and-relationships#full-text-search) by the database's own score on MySQL and PostgreSQL. That score uses another scale than the occurrence count, so a Laravel Rust search that orders `add` and `add_full_text` models by relevance together may mix them unevenly.

### Ordering by Model Type {#ordering-by-model-type}

To sort the results by model type, call the `orderByModel` method with your preferred order of the models. Laravel Rust takes the models as a tuple type:

::: code-group

```php [Laravel PHP]
Search::new()
    ->add(Comment::class, ['body'])
    ->add(Post::class, ['title'])
    ->add(Video::class, ['title', 'description'])
    ->orderByModel([
        Post::class, Video::class, Comment::class,
    ])
    ->search('Artisan School');
```

```rust [Laravel Rust]
Hit::search("Artisan School")
    .add(Comment::query(), Comment::body)
    .add(Post::query(), Post::title)
    .add(Video::query(), (Video::title, Video::description))
    .order_by_model::<(Post, Video, Comment)>()
    .get()
    .await?;
```

:::

Models you leave out come last. Within each model, the results keep the regular order, or the relevance order when you also call `orderByRelevance`.

## Pagination {#pagination}

We highly recommend paginating your results. Call the `paginate` method to get one page of the results, with a paginator that knows the total number of results.

In Laravel PHP, call `paginate` before `search`, which then returns an instance of `\Illuminate\Contracts\Pagination\LengthAwarePaginator`. Its arguments are [the same](https://laravel.com/docs/master/pagination#introduction) as those of Laravel's database paginator, with 15 results per page by default. In Laravel Rust, `paginate` takes the number of results per page and returns a page that you `.await` for a `Paginator`:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->paginate()
    ->search('build');
```

```rust [Laravel Rust]
Hit::search("build")
    .add(Post::query(), Post::title)
    .add(Video::query(), Video::title)
    .paginate(15)
    .await?;
```

:::

Both read the current page from the request's `page` query parameter. You may choose another parameter name and page number. Laravel PHP takes them as the second and third arguments of `paginate`, and Laravel Rust through the `page_name` and `page` methods:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->paginate($perPage = 15, $pageName = 'page', $page = 1)
    ->search('build');
```

```rust [Laravel Rust]
Hit::search("build")
    .add(Post::query(), Post::title)
    .add(Video::query(), Video::title)
    .paginate(15)
    .page_name("page")
    .page(1)
    .await?;
```

:::

### Simple Pagination {#simple-pagination}

You may also use [simple pagination](https://laravel.com/docs/master/pagination#simple-pagination), which skips counting the results. Laravel PHP returns an instance of `\Illuminate\Contracts\Pagination\Paginator`, and Laravel Rust a `SimplePaginator`. Neither is length aware:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->simplePaginate()
    ->search('build');
```

```rust [Laravel Rust]
Hit::search("build")
    .add(Post::query(), Post::title)
    .add(Video::query(), Video::title)
    .simple_paginate(15)
    .await?;
```

:::

Simple pagination takes the same page name and page number as `paginate`.

### Query String Parameters {#query-string-parameters}

Laravel Rust's page links keep the request's whole query string, so page 2 of `/search?q=build` links to `/search?q=build&page=2`. Laravel PHP keeps the query string once you call the `withQueryString` method, which reads the current request's query string by default:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->paginate(15)
    ->withQueryString()
    ->search('build');
```

```rust [Laravel Rust]
Hit::search("build")
    .add(Post::query(), Post::title)
    .add(Video::query(), Video::title)
    .paginate(15)
    .await?;
```

:::

To add your own parameters to the page links, pass them to `withQueryString` in Laravel PHP, which then uses them instead of the request's query string. In Laravel Rust, call the paginator's `appends` method, which adds them to the request's query string:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->paginate(15)
    ->withQueryString(['filter' => 'active', 'sort' => 'date'])
    ->search('build');
```

```rust [Laravel Rust]
Hit::search("build")
    .add(Post::query(), Post::title)
    .add(Video::query(), Video::title)
    .paginate(15)
    .await?
    .appends([("filter", "active"), ("sort", "date")]);
```

:::
