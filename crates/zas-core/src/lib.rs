//! Platform independent core of Zas.
//!
//! `domain` depends on nothing else in the project; `application` depends on `domain`;
//! `infrastructure` holds the adapters that need only the standard library.

pub mod application;
pub mod domain;
pub mod infrastructure;
