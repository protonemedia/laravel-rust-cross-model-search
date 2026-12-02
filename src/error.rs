//! The errors of a search, which convert into `laravel::Error`.

/// A search needs at least one model to search through.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
#[error("Add a model to search through before running the search.")]
pub struct NoModelsError;

/// A model that the search found was gone when the search loaded it, because another request
/// deleted or changed it between the two queries.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
#[error("The `{model}` with the key `{key}` was gone when the search loaded it.")]
pub struct MissingModelError {
    /// The model's name, such as `Post`.
    pub model: &'static str,
    /// The model's key.
    pub key: String,
}
