//! Epi Info Analysis commands on datasets: FREQ first, then TABLES, MEANS,
//! and the rest (see the README's roadmap).

pub mod freq;
pub mod tables;
mod values;

pub use freq::{freq, FreqOptions, FreqRow, FreqTable};
pub use tables::{crosstab, CrossTab, TableStats};
