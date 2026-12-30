//! Short messages about what the library does, for a program that wants to follow along.
//!
//! The library prints nothing by itself. Without a listener, no text is built either.
//!
//! # Examples
//!
//! ```
//! use mathlib::events::{self, Level};
//!
//! events::listen(|event| {
//!     if event.level >= Level::Info {
//!         eprintln!("{event}");
//!     }
//! });
//! ```

use std::fmt;
use std::sync::OnceLock;

/// How much an event matters, from the least to the most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// A single step, or the start of a calculation.
    Debug,
    /// A calculation is done.
    Info,
    /// The result may be worse than expected.
    Warn,
}

/// One message.
#[derive(Debug, Clone, Copy)]
pub struct Event<'a> {
    /// How much it matters.
    pub level: Level,
    /// The module that sent it, for example `mathlib::decomposition::svd`.
    pub target: &'static str,
    /// What happened, then the values as `name=value`.
    pub message: fmt::Arguments<'a>,
}

impl fmt::Display for Event<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} {}: {}", self.level, self.target, self.message)
    }
}

type Listener = Box<dyn Fn(&Event<'_>) + Send + Sync>;

static LISTENER: OnceLock<Listener> = OnceLock::new();

/// Calls `listener` for every event from now on, on the thread where it happens.
///
/// There can be only one. Returns false if a listener was there already, which then stays.
pub fn listen(listener: impl Fn(&Event<'_>) + Send + Sync + 'static) -> bool {
    LISTENER.set(Box::new(listener)).is_ok()
}

#[inline]
pub(crate) fn listener() -> Option<&'static Listener> {
    LISTENER.get()
}

/// Moves the values one by one into the brackets, then builds the text. `name = %value` is printed
/// with `{}`, and `name`, `?name` and `name = value` with `{:?}`.
macro_rules! event {
    ($level:ident [$($done:tt)*] $name:ident = % $value:expr, $($rest:tt)+) => {
        $crate::events::event!($level [$($done)* ($name "{}" $value)] $($rest)+)
    };
    ($level:ident [$($done:tt)*] $name:ident = $value:expr, $($rest:tt)+) => {
        $crate::events::event!($level [$($done)* ($name "{:?}" $value)] $($rest)+)
    };
    ($level:ident [$($done:tt)*] $(?)? $name:ident, $($rest:tt)+) => {
        $crate::events::event!($level [$($done)* ($name "{:?}" $name)] $($rest)+)
    };
    ($level:ident [$(($name:ident $form:literal $value:expr))*] $message:literal) => {
        if let Some(listener) = $crate::events::listener() {
            listener(&$crate::events::Event {
                level: $crate::events::Level::$level,
                target: module_path!(),
                message: format_args!(
                    concat!($message $(, " ", stringify!($name), "=", $form)*) $(, $value)*
                ),
            });
        }
    };
}

macro_rules! debug {
    ($($event:tt)+) => { $crate::events::event!(Debug [] $($event)+) };
}

macro_rules! info {
    ($($event:tt)+) => { $crate::events::event!(Info [] $($event)+) };
}

// `warn` alone would clash with the attribute of the same name.
macro_rules! warning {
    ($($event:tt)+) => { $crate::events::event!(Warn [] $($event)+) };
}

pub(crate) use {debug, event, info, warning as warn};
