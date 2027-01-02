//! The server, being moved here from the Python in `server/` piece by piece. Each piece has to give the same answers.
//!
//! link: one player's connection. host: everybody's connections, and the way to the rules of the game.
//! codec: how the game writes numbers and blocks. interest: things in the world and changes to them.
//! part: what those things are made of. version: the differences between the game's updates.
// The two with macros come first: the others use them.
#[macro_use]
pub mod wire;
pub mod zone;
#[macro_use]
pub mod data;
pub mod devmenu;
pub mod ability;
pub mod arms;
pub mod combat;
#[cfg(test)]
mod combat_check;
pub mod control;
#[cfg(test)]
mod control_check;
pub mod fire;
pub mod heights;
pub mod hits;
pub mod hope;
pub mod ice;
pub mod rage;
pub mod ram;
pub mod area;
pub mod arena;
pub mod area_holds;
pub mod areas;
pub mod avatar;
pub mod bar;
pub mod daytime;
pub mod bag;
pub mod bodies;
pub mod bosses;
pub mod calls;
pub mod cast;
pub mod character;
pub mod citizens;
pub mod city;
pub mod city_story;
pub mod characters;
pub mod conn;
pub mod creation;
pub mod entity;
pub mod entity_cast;
pub mod entity_hurt;
pub mod entity_report;
pub mod doors;
mod duel;
pub mod sea;
pub mod facing;
pub mod fields;
pub mod game;
pub mod instance;
pub mod instance_story;
pub mod item;
pub mod jobs;
pub mod journal;
pub mod knockout;
pub mod login;
pub mod looks;
pub mod lookup;
pub mod menus;
pub mod might;
pub mod news;
pub mod patrol;
pub mod peers;
pub mod powers;
pub mod replay;
pub mod scene;
pub mod shops;
pub mod shots;
pub mod ship;
pub mod ship_story;
pub mod skills;
pub mod props;
pub mod roles;
pub mod roster;
pub mod social;
pub mod spar;
pub mod spells;
pub mod store;
pub mod streets;
pub mod traffic;
pub mod story;
pub mod story_main;
pub mod story_script;
pub mod up;
pub mod styles;
pub mod villains;
pub mod wardrobe;
pub mod world_dist;
pub mod world_push;
pub mod world_script;
pub mod clock;
pub mod codec;
pub mod hero;
pub mod holds;
pub mod host;
pub mod interest;
pub mod lineups;
pub mod link;
pub mod numbers;
pub mod part;
pub mod version;
pub mod wrecks;
