//! The SQL that differs between databases, for the few expressions the query builder doesn't
//! model: casts, `lower`, and the occurrence count that orders a search by relevance.
//!
//! Identifiers are quoted here and text with the connection's `escape`, so no input reaches the
//! SQL unescaped.

use laravel::db::sqlx::AssertSqlSafe;
use laravel::db::{self, AnyConnection, Condition, Driver, Expr, Raw};

use crate::columns::TextColumn;

/// The database a search runs on.
#[derive(Clone, Debug)]
pub(crate) struct Dialect {
    connection: AnyConnection,
}

impl Dialect {
    pub(crate) const fn new(connection: AnyConnection) -> Self {
        Self { connection }
    }

    pub(crate) fn driver(&self) -> Driver {
        self.connection.driver()
    }

    pub(crate) fn is_postgres(&self) -> bool {
        self.driver() == Driver::Postgres
    }

    pub(crate) fn is_sqlite(&self) -> bool {
        self.driver() == Driver::Sqlite
    }

    /// Quote a column qualified with its table, such as `posts.title`, as the query builder does.
    ///
    /// The names come from `#[model]`, not from input, but are quoted all the same.
    fn quote(&self, qualified: &str) -> String {
        let quote = match self.driver() {
            // SQLite reads a double-quoted name that isn't a column as text, so it gets backticks too.
            Driver::MySql | Driver::MariaDb | Driver::Sqlite => '`',
            Driver::Postgres => '"',
        };
        let mut sql = String::with_capacity(qualified.len() + 4);
        for (index, part) in qualified.split('.').enumerate() {
            if index > 0 {
                sql.push('.');
            }
            sql.push(quote);
            for character in part.chars() {
                if character == quote {
                    sql.push(quote);
                }
                sql.push(character);
            }
            sql.push(quote);
        }
        sql
    }

    fn text(&self, text: &str) -> laravel::Result<String> {
        Ok(self.connection.escape(text)?.as_str().to_owned())
    }

    /// The column that orders the combined rows. PostgreSQL combines the rows of a union only when
    /// each column has one type, so it reads the column as text there, as the PHP package does.
    pub(crate) fn order_column(&self, qualified: &str) -> Expr {
        if self.is_postgres() {
            raw(format!("cast({} as text)", self.quote(qualified))).into()
        } else {
            db::col(qualified)
        }
    }

    /// The column's value equals `term`, ignoring case, as `lower(column) = 'term'`.
    pub(crate) fn equals_ignoring_case(&self, column: &TextColumn, term: &str) -> Condition {
        let lower = raw(format!("lower({})", self.quote(&column.qualified())));
        db::expr(lower).eq(term.to_lowercase())
    }

    /// The number of times each of `terms` appears in each of `columns`, ignoring case, summed.
    ///
    /// Each count is `length(lower(column)) - length(replace(lower(column), 'term', 'erm'))`: the
    /// replacement drops one character for each time the term appears.
    pub(crate) fn occurrences<'a>(
        &self,
        columns: impl IntoIterator<Item = &'a TextColumn>,
        terms: &[String],
    ) -> laravel::Result<Raw> {
        let length = if self.is_sqlite() {
            "length"
        } else {
            "char_length"
        };
        let mut counts = Vec::new();
        for column in columns {
            let column = self.quote(&column.qualified());
            for term in terms {
                let term = term.to_lowercase();
                let shorter: String = term.chars().skip(1).collect();
                counts.push(format!(
                    "coalesce({length}(lower({column})) - {length}(replace(lower({column}), {}, {})), 0)",
                    self.text(&term)?,
                    self.text(&shorter)?,
                ));
            }
        }
        if counts.is_empty() {
            return Ok(raw("0".to_owned()));
        }

        Ok(raw(counts.join(" + ")))
    }
}

/// SQL that the dialect built from quoted identifiers, escaped text, and numbers.
pub(crate) fn raw(sql: String) -> Raw {
    db::raw!(AssertSqlSafe(sql))
}

/// A number written into the SQL, such as a model's position in a union.
pub(crate) fn number(number: usize) -> Raw {
    raw(number.to_string())
}

/// SQL `null`.
pub(crate) fn null() -> Raw {
    raw("null".to_owned())
}
