//! Epi Info Analysis commands on datasets: FREQ first, then TABLES, MEANS,
//! and the rest (see the README's roadmap).

pub mod freq;

pub use freq::{freq, FreqOptions, FreqRow, FreqTable};
