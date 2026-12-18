#![cfg_attr(not(feature = "std"), no_std)]

//! NEURO-X cognitive core — no LLM, no cloud API.
//! Host tests use default `std`; kernel: `--no-default-features` + `alloc`.

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod event;
pub mod lang;
pub mod sha256;

#[cfg(feature = "alloc")]
pub mod memory;

#[cfg(feature = "alloc")]
pub mod logic;

#[cfg(feature = "alloc")]
pub mod nxm1;

#[cfg(feature = "alloc")]
pub mod nxm2;

#[cfg(feature = "alloc")]
pub mod nxl3;

#[cfg(feature = "alloc")]
pub mod nxw1;

#[cfg(feature = "alloc")]
pub mod nxr5;
#[cfg(feature = "alloc")]
pub mod envelope;

#[cfg(feature = "alloc")]
pub mod nxc6;

#[cfg(feature = "alloc")]
pub mod nxe7;

#[cfg(feature = "alloc")]
pub mod nxe8;

#[cfg(feature = "alloc")]
pub mod nxp9;

#[cfg(feature = "alloc")]
pub mod nxb1;

#[cfg(all(feature = "alloc", feature = "std"))]
pub mod nxb1_run;

#[cfg(all(feature = "alloc", feature = "std"))]
pub mod nxb1_catalog;

#[cfg(feature = "alloc")]
pub mod polarity;

#[cfg(feature = "alloc")]
pub mod autonomy;

#[cfg(feature = "alloc")]
pub mod html;

#[cfg(feature = "alloc")]
pub mod css;

#[cfg(feature = "alloc")]
pub mod js;

#[cfg(feature = "alloc")]
pub mod image;

#[cfg(feature = "alloc")]
pub mod http;

#[cfg(feature = "alloc")]
pub mod dns;

#[cfg(feature = "alloc")]
pub mod dnscache;

#[cfg(feature = "alloc")]
pub mod browser;

#[cfg(feature = "alloc")]
pub mod websearch;

#[cfg(feature = "alloc")]
pub mod claims;

#[cfg(feature = "alloc")]
pub mod cookies;

#[cfg(feature = "std")]
pub mod goal;
#[cfg(feature = "std")]
pub mod pattern;

pub const VERSION: &str = "NX-CORE 0.5.1 / memory ABI 1 (alloc)";
pub mod experience;
#[cfg(feature = "alloc")]
pub mod cognize;
