//! All line numbers are 1-based.

#[cfg(feature = "json")]
mod line_map;
mod location;
mod mapping;
mod source_map;
mod splice;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    #[cfg(feature = "json")]
    pub mod source_map;
}

#[cfg(feature = "json")]
pub use line_map::LineMap;
pub use location::Location;
pub use mapping::Mapping;
pub use source_map::SourceMap;
