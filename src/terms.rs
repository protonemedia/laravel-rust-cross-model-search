//! Splitting a search into terms, and how each term matches a column.

/// Split `terms` into the words to search for.
///
/// Spaces separate the terms, and double quotes keep a phrase together, so `"macos big sur" apple`
/// is two terms: `macos big sur` and `apple`. Inside quotes, two double quotes stand for one. Empty
/// terms are left out. This is the parser that [`Search::search`](crate::Search::search) uses,
/// unless [`dont_parse_term`](crate::Search::dont_parse_term) turns it off.
///
/// ```
/// use cross_model_search::parse_terms;
///
/// assert_eq!(parse_terms("drums guitar"), ["drums", "guitar"]);
/// assert_eq!(parse_terms(r#""bass guitar" drums"#), ["bass guitar", "drums"]);
/// ```
#[must_use]
pub fn parse_terms(terms: &str) -> Vec<String> {
    let mut parsed = Vec::new();
    let mut term = String::new();
    let mut characters = terms.chars().peekable();
    let mut quoted = false;
    // A quote opens a phrase only at the start of a term, as in a CSV field.
    let mut at_start = true;

    while let Some(character) = characters.next() {
        match character {
            '"' if quoted && characters.peek() == Some(&'"') => {
                characters.next();
                term.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if at_start => {
                quoted = true;
                at_start = false;
            }
            ' ' if !quoted => {
                if !term.is_empty() {
                    parsed.push(std::mem::take(&mut term));
                }
                at_start = true;
            }
            character => {
                term.push(character);
                at_start = false;
            }
        }
    }
    if !term.is_empty() {
        parsed.push(term);
    }

    parsed
}

/// How a term matches a column's value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Matching {
    /// The value starts with the term, as `like 'term%'`.
    StartsWith,
    /// The value ends with the term, as `like '%term'`.
    EndsWith,
    /// The value contains the term, as `like '%term%'`.
    Contains,
    /// The value is the term, ignoring case, as `like 'term'`.
    Whole,
    /// The value equals the term, as `= 'term'`.
    Exact,
}

impl Matching {
    pub(crate) const fn new(
        begin_with_wildcard: bool,
        end_with_wildcard: bool,
        exact: bool,
    ) -> Self {
        match (exact, begin_with_wildcard, end_with_wildcard) {
            (true, ..) => Self::Exact,
            (false, false, true) => Self::StartsWith,
            (false, true, false) => Self::EndsWith,
            (false, true, true) => Self::Contains,
            (false, false, false) => Self::Whole,
        }
    }
}

/// The terms of one search, after parsing.
#[derive(Clone, Debug)]
pub(crate) struct Terms {
    /// The search as given, which a full-text search reads itself.
    pub(crate) raw: String,
    /// The terms, lowercased when the search ignores case.
    pub(crate) terms: Vec<String>,
}

impl Terms {
    pub(crate) fn new(raw: &str, parse: bool, ignore_case: bool) -> Self {
        let terms = if parse {
            parse_terms(raw)
        } else if raw.is_empty() {
            Vec::new()
        } else {
            vec![raw.to_owned()]
        };
        let terms = terms
            .into_iter()
            .map(|term| {
                if ignore_case {
                    term.to_lowercase()
                } else {
                    term
                }
            })
            .collect();

        Self {
            raw: raw.to_owned(),
            terms,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }
}

/// The terms of a full-text search that SQLite, which has no full-text search, matches with
/// `like` instead: a term with a `-` in front must not appear, and any other term must.
pub(crate) fn sqlite_full_text_terms(raw: &str) -> (Vec<&str>, Vec<&str>) {
    let mut required = Vec::new();
    let mut excluded = Vec::new();
    for term in raw
        .split(' ')
        .map(str::trim)
        .filter(|term| !term.is_empty())
    {
        if let Some(term) = term.strip_prefix('-') {
            let term = term.trim_start_matches('-');
            if !term.is_empty() {
                excluded.push(term);
            }
        } else {
            let term = term.trim_start_matches('+');
            if !term.is_empty() {
                required.push(term);
            }
        }
    }

    (required, excluded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_words_and_phrases() {
        assert_eq!(parse_terms("foo"), ["foo"]);
        assert_eq!(parse_terms("foo "), ["foo"]);
        assert_eq!(parse_terms(" foo "), ["foo"]);
        assert_eq!(parse_terms("foo bar"), ["foo", "bar"]);
        assert_eq!(parse_terms("foo   bar"), ["foo", "bar"]);
        assert_eq!(parse_terms("\"foo bar\""), ["foo bar"]);
        assert_eq!(parse_terms("\"foo bar\" baz"), ["foo bar", "baz"]);
        assert_eq!(parse_terms("\"say \"\"hi\"\"\""), ["say \"hi\""]);
        assert_eq!(parse_terms("foo\"bar"), ["foo\"bar"]);
        assert!(parse_terms("").is_empty());
        assert!(parse_terms("   ").is_empty());
        assert!(parse_terms("\"\"").is_empty());
    }

    #[test]
    fn terms_can_stay_whole_and_ignore_case() {
        assert_eq!(Terms::new("Bar Bar", false, false).terms, ["Bar Bar"]);
        assert_eq!(Terms::new("Bar Bar", true, true).terms, ["bar", "bar"]);
        assert!(Terms::new("", false, false).is_empty());
    }

    #[test]
    fn wildcards_choose_how_terms_match() {
        assert_eq!(Matching::new(false, true, false), Matching::StartsWith);
        assert_eq!(Matching::new(true, false, false), Matching::EndsWith);
        assert_eq!(Matching::new(true, true, false), Matching::Contains);
        assert_eq!(Matching::new(false, false, false), Matching::Whole);
        assert_eq!(Matching::new(true, true, true), Matching::Exact);
    }

    #[test]
    fn sqlite_full_text_terms_split_required_and_excluded_words() {
        assert_eq!(
            sqlite_full_text_terms("framework  -css +php -"),
            (vec!["framework", "php"], vec!["css"])
        );
    }
}
