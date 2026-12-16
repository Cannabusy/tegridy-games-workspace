//! Living-world simulation kernel (Phase 0).
//!
//! Pure, deterministic game rules. Nothing in this crate touches a socket, a file or a clock,
//! which is what lets a world run headless at many times real speed and replay bit for bit.
//!
//! Layering, lowest first:
//! - `fx`, `rng`, `class`  shared with the client (crate `lw-shared`): math, rolls, stats, classes
//! - `grid`               spatial index
//! - `config`             every balance value and tuning constant
//! - `market`             order books
//! - `world`              the authoritative rules and the 30 Hz tick
//! - `brain`, `director`  residents: seeded personas that play through the public world API
//! - `seats`              the fixed-population rule
//! - `harness`            a world plus residents plus scripted stand-in visitors, for tests and soaks

pub mod brain;
pub mod config;
pub mod director;
pub mod exchange;
pub mod grid;
pub mod harness;
pub mod market;
pub mod nav;
pub mod prof;
pub mod seats;
pub mod sources;
pub mod world;

pub use lw_shared::{acquisition, class, content, device, dummy, dungeon, feat, form, fx, gather, item, journey, layout, legacy, live, loot, monster, pet, pricing, progression, report, rng, set, shot, status, terrain, town, tune, workshop};
