//! Fits LightCraft's own develop settings (no LUT) to a 3D LUT, and evaluates LightCraft's own colour stages.
pub mod cineon;
pub mod color;
pub mod cube;
pub mod fit;
pub mod highlights;
pub mod library;
pub mod model;
pub mod skin;
#[cfg(target_arch = "wasm32")]
mod web;
