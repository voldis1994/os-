#![cfg_attr(not(feature = "std"), no_std)]

//! NEURO-X cognitive core — no LLM, no cloud API.
//! Host tests use default `std`; kernel: `--no-default-features`.

pub mod event;
pub mod lang;

#[cfg(feature = "std")]
pub mod goal;
#[cfg(feature = "std")]
pub mod logic;
#[cfg(feature = "std")]
pub mod memory;
#[cfg(feature = "std")]
pub mod pattern;

pub const VERSION: &str = "NX-DESKTOP 0.1.0 / memory ABI 1";
