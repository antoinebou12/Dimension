//! Data structures, and the algorithms that work on them.
//!
//! Functions with a name that ends in `_watched` do the same work as the ones without. They also
//! tell a closure about every step, to count the steps or to draw them.

pub mod astar;
pub mod b_plus_tree;
pub mod bloom_filter;
pub mod cache;
pub mod compression;
pub mod hash_table;
pub mod hashing;
pub mod morton;
pub mod multigrid_broadphase;
pub mod quadtree;
pub mod search_tree;
pub mod sorting;
pub mod string_search;
