//! Rules the server and the client both run.
//!
//! Anything here is computed identically on both sides: fixed-point math, the counter-based
//! random rolls, the eight stats and what they do, the four classes, and one step of movement.
//! That is what lets a client predict its own character and be right, instead of guessing and
//! being corrected. Nothing secret lives here: no world state, no resident AI, no economy.
//!
//! It also reads the content pack (`content`): the shots, enemies, skins and dungeons that
//! make one game out of the engine. Those are files, not code.

pub mod abyss;
pub mod acquisition;
pub mod dens;
pub mod device;
pub mod class;
pub mod content;
pub mod dummy;
pub mod dungeon;
pub mod form;
pub mod feat;
pub mod legacy;
pub mod loot;
pub mod set;
pub mod fx;
pub mod gather;
pub mod item;
pub mod itemdef;
pub mod journey;
pub mod layout;
pub mod json;
pub mod live;
pub mod monster;
pub mod pak;
pub mod pet;
pub mod pricing;
pub mod progression;
pub mod report;
pub mod rng;
pub mod shot;
pub mod status;
pub mod terrain;
pub mod town;
pub mod tune;
pub mod workshop;
pub mod zones;
