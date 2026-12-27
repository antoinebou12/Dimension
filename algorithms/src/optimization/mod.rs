//! The best choice: the lowest point of a function, the shortest tour, the right stake, and the
//! best way to play a game.
//!
//! For a bowl with many unknowns there is [`conjugate_gradient`]. If it also has kinks, take
//! [`proximal`], and if the unknowns have limits, [`pgs`].

pub mod annealing;
pub mod arbitrage;
pub mod conjugate_gradient;
pub mod descent;
pub mod kelly;
pub mod landscape;
pub mod minimax;
pub mod newton;
pub mod pgs;
pub mod proximal;
