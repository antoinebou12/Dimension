//! Data structures, one module per page.

mod b_plus_tree;
mod cache;
mod compression;
mod ecs;
mod hash_table;
mod morton;
mod quadtree;
mod search_tree;
mod sorting;
mod string_search;

/// The error for a name that the page should not have sent.
fn unknown<T>(what: &str, name: &str) -> Result<T, String> {
    Err(format!("unknown {what} {name}"))
}

/// Takes a number from JavaScript if it is in a range.
fn within(what: &str, value: u32, range: std::ops::RangeInclusive<u32>) -> Result<usize, String> {
    if range.contains(&value) {
        Ok(value as usize)
    } else {
        let (from, to) = range.into_inner();
        Err(format!("{what} must be from {from} to {to}, got {value}"))
    }
}
