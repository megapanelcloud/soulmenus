//! How a menu item looks: read from the file ([`Look`]) and filled in for a viewer
//! ([`Rendered`], plain data that compares).

mod look;
mod material;
mod render;
#[cfg(test)]
mod tests;

pub use look::{KEYS, Look, LoreMode, ModelData};
pub use material::Material;
pub use render::{Base, Rendered, Wearer, parse_color};
