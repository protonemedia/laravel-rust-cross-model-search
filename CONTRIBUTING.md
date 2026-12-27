# Contributing

Contributions are **welcome** and will be fully **credited**.

Please read and understand the contribution guide before creating an issue or pull request.

## Etiquette

This project is open source, and as such, the maintainers give their free time to build and maintain the source code
held within. They make the code freely available in the hope that it will be of use to other developers. It would be
extremely unfair for them to suffer abuse or anger for their hard work.

Please be considerate towards maintainers when raising issues or presenting pull requests. Let's show the
world that developers are civilized and selfless people.

It's the duty of the maintainer to ensure that all submissions to the project are of sufficient
quality to benefit the project. Many developers have different skillsets, strengths, and weaknesses. Respect the maintainer's decision, and do not be upset or abusive if your submission is not used.

## Viability

Before requesting or submitting a new feature, consider whether it might be useful to others. Open
source projects are used by many developers, who may have entirely different needs to your own. Think about
whether or not your feature is likely to be used by other users of the project.

## Procedure

Before filing an issue:

- Attempt to replicate the problem, to ensure that it wasn't a coincidental incident.
- Check to make sure your feature suggestion isn't already present within the project.
- Check the pull requests tab to ensure that the bug doesn't have a fix in progress.
- Check the pull requests tab to ensure that the feature isn't already in progress.

Before submitting a pull request:

- Check the codebase to ensure that your feature doesn't already exist.
- Check the pull requests to ensure that another person hasn't already submitted the feature or fix.

## Requirements

The CI workflow runs the following checks. Run them locally before you open a pull request. The tests use in-memory SQLite and need no database server.

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo clippy --locked --workspace --all-targets --no-default-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --workspace --all-features --features laravel/database-sqlite
cargo test --locked --workspace --all-features
```

CI also runs the tests on PostgreSQL, MySQL, and MariaDB. To run them on one of those, set `TEST_DATABASE_URL` to a scratch database. The tests drop and create their tables in it:

```sh
TEST_DATABASE_URL=postgres://postgres:testing@127.0.0.1:5432/search cargo test --locked --workspace --all-features
TEST_DATABASE_URL=mysql://root:testing@127.0.0.1:3306/search cargo test --locked --workspace --all-features
TEST_DATABASE_URL=mariadb://root:testing@127.0.0.1:3307/search cargo test --locked --workspace --all-features
```

The documentation lives in the [Laravel PHP package](https://github.com/protonemedia/laravel-cross-eloquent-search/tree/master/docs), whose CI compiles and runs every Laravel Rust example against this crate's `main` branch. The [Community](https://protone.media/open-source-docs/laravel-cross-model-search/community#testing-the-documentation) page describes its checks.

- **Add tests!** - Your patch won't be accepted if it doesn't have tests. Check that a new test can fail: break the behavior it covers, run `cargo test --no-fail-fast`, and see it go red before you revert.

- **Document every public item** - The `missing_docs` lint requires a doc comment on every public item, and every public type implements `Debug`.

- **Document any change in behaviour** - Make sure the `CHANGELOG.md` is kept up-to-date, and open a pull request on the [documentation](https://github.com/protonemedia/laravel-cross-eloquent-search/tree/master/docs) when a change affects it.

- **Consider our release cycle** - We try to follow [SemVer v2.0.0](https://semver.org/). Randomly breaking public APIs is not an option. The crate supports every `laravel-rust` 0.5, 0.6 and 0.7 release, and CI tests the lowest and newest of them.

- **One pull request per feature** - If you want to do more than one thing, send multiple pull requests.

- **Send coherent history** - Make sure each individual commit in your pull request is meaningful. Please [squash](https://www.git-scm.com/book/en/v2/Git-Tools-Rewriting-History#Changing-Multiple-Commit-Messages) any intermediate commits you made while developing before submitting.

**Happy coding**!
