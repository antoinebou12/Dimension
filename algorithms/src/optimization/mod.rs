//! The best choice: the lowest point of a function, the shortest tour, the right stake, and the
//! best way to play a game.
//!
//! For a bowl with many unknowns there is [`conjugate_gradient`]. If it also has kinks, take
//! [`proximal`], and if the unknowns have limits, [`pgs`].
//!
//! Some of these methods need the slope of a function or an exact plan. Others only compare answers
//! and search with chance and memory, so they work for almost any question, but without a promise.
//! They are called metaheuristics: [`annealing`], [`ant_colony`], [`genetic`], [`tabu`],
//! [`swarm`] and [`differential_evolution`]. [`guessing`] and [`terrain`] are there to measure them.

pub mod adam;
pub mod annealing;
pub mod ant_colony;
pub mod arbitrage;
pub mod conjugate_gradient;
pub mod corner_walk;
pub mod descent;
pub mod differential_evolution;
pub mod game_tree;
pub mod games;
pub mod genetic;
pub mod guessing;
pub mod interior_point;
pub mod kelly;
pub mod landscape;
pub mod minimax;
pub mod nelder_mead;
pub mod newton;
pub mod pgs;
pub mod proximal;
pub mod quasi_newton;
pub mod sudoku;
pub mod swarm;
pub mod tabu;
pub mod terrain;
pub mod trajectory;
pub mod trust_region;
