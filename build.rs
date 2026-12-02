//! Turns the `rust [Laravel Rust]` examples in `docs/` into functions that
//! `tests/documentation.rs` compiles, so the guide cannot drift from the API.
//!
//! Each example becomes the body of an async function that is never called. The
//! function receives the values the guide's examples start from, such as `user`.
//! Lines starting with `# ` are setup that compiles but that the guide hides.
//! The published crate leaves out `docs/`, so this writes an empty file there.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// The values the guide's examples start from, as the comments in `docs/searching.md` describe
/// them: the authenticated `user`, and `minimum_views`, an optional filter from the request.
const HARNESS: &str = "user: &crate::models::User, minimum_views: ::std::option::Option<i64>";

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let mut pages = Vec::new();
    let docs = Path::new("docs");
    if docs.is_dir() {
        // Watch the pages and section folders, not `docs/` itself, which holds `node_modules`.
        collect(docs, &mut pages);
    }
    pages.sort();

    let mut code = String::new();
    for page in &pages {
        println!("cargo::rerun-if-changed={}", page.display());
        let text = fs::read_to_string(page).expect("readable docs page");
        for (line, example) in examples(&text) {
            let name = page
                .strip_prefix(docs)
                .unwrap_or(page)
                .with_extension("")
                .to_string_lossy()
                .replace(|c: char| !c.is_ascii_alphanumeric(), "_");
            code.push_str(&format!(
                "// {page}:{line}\n#[allow(unused, non_local_definitions, clippy::all)]\nasync fn {name}_{line}({HARNESS}) -> ::laravel::Result<()> {{\n    let _ = {{\n{example}    }};\n    Ok(())\n}}\n\n",
                page = page.display(),
            ));
        }
    }
    fs::write(out.join("documentation.rs"), code).expect("writable OUT_DIR");
}

fn collect(dir: &Path, pages: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir)
        .expect("readable docs directory")
        .flatten()
    {
        let path = entry.path();
        let name = entry.file_name();
        if matches!(
            name.to_str(),
            Some("node_modules" | ".vitepress" | "public" | "dist" | "scripts")
        ) {
            continue;
        }
        if path.is_dir() {
            println!("cargo::rerun-if-changed={}", path.display());
            collect(&path, pages);
        } else if path.extension().is_some_and(|ext| ext == "md") {
            pages.push(path);
        }
    }
}

/// Returns each Rust example with the line number of its opening fence.
fn examples(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut current: Option<(usize, String)> = None;
    let lines: Vec<&str> = text.lines().collect();
    for (index, line) in lines.iter().copied().enumerate() {
        match &mut current {
            // `docs/scripts/rust-examples/prelude.rs` holds the blocks marked `in-prelude`, such as the
            // `Hit` enum, and `tests/documentation.rs` compiles it as `crate::models`.
            None if line.starts_with("```rust")
                && !in_prelude(&lines[index.saturating_sub(3)..index]) =>
            {
                current = Some((index + 1, String::new()));
            }
            Some(_) if line.starts_with("```") => found.extend(current.take()),
            Some((_, code)) => {
                // Hidden setup lines follow rustdoc: `# code` or a lone `#`. The docs site strips them.
                let line = if line == "#" {
                    ""
                } else {
                    line.strip_prefix("# ").unwrap_or(line)
                };
                code.push_str(line);
                code.push('\n');
            }
            None => {}
        }
    }
    assert!(current.is_none(), "unclosed Rust fence in the docs");
    found
}

/// Whether the lines before a fence mark its block `<!-- rust-check: in-prelude -->`, as
/// `docs/scripts/check-rust-examples.mjs` reads them.
fn in_prelude(before: &[&str]) -> bool {
    before
        .iter()
        .any(|line| line.trim() == "<!-- rust-check: in-prelude -->")
}
