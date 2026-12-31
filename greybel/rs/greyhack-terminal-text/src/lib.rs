#[cfg(feature = "image")]
mod image;
pub mod protocol;
mod renderer;
mod report;
mod text;
mod view;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod terminal_text_provider;
}

#[cfg(feature = "image")]
pub use image::TerminalImage;
pub use renderer::Renderer;
pub use report::{OverlapExemption, TerminalReport};
pub use text::{render_ansi_text, render_plain_text};
pub use text_mesh_core::{LineLimits, LineSplitRule};
#[cfg(feature = "image")]
pub use text_mesh_raster::{ImageRegion, ImageTransform, RgbaImage};
pub use view::{TerminalView, ViewLine};
