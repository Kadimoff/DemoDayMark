//! Pure domain logic for munsif.im: no I/O, no clocks, no database.
//!
//! * [`ranking`]: individual and team score formula with programme weights.
//! * [`skills`]: skill profile (radar) from module and task contributions.
//! * [`map`]: knowledge map unlock logic, prerequisite cycles, module completion.
//! * [`rubric`]: rubric score validation and aggregation.
//! * [`task`]: task status machine.
//! * [`milestone`]: milestone gate readiness.

pub mod map;
pub mod milestone;
pub mod ranking;
pub mod rubric;
pub mod skills;
pub mod task;
