mod codec;
mod command;
mod image_offset;
mod layout;
mod scene;
mod schema;
mod snapshot;
mod transaction;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod terminal_extension;
}

pub use codec::{Batch, BatchError, CommandBatch, Compression, LineSequence, ResponseMinor};
pub use command::CommandError;
pub use image_offset::ImageOffsetReader;
pub use layout::{Region, RegionLayout, TerminalSize};
pub use scene::{
    FrameImage, FrameObject, LevelCamera, LevelGeometry, LevelSettings, LevelVertex, ObjectContent,
    Rgba, SceneCamera, SceneFrame, SceneImage, SceneModel, SceneObject, SceneSettings,
};
pub use schema::{
    Area, BlendPixel, Column, Command, DockSide, Failure, FailureEntry, FailureHistory, FlatPlace,
    InputSection, Key, KeyHistory, KeyPress, KeyRelease, LevelPlace, Line, MeshTriangle,
    MeshVertex, Placement, Point, Response, SceneKind, SceneRectangle, ShapeArea, SnapshotSection,
    SpacePlace, Span, StatsSection, TerminalSection, TransactionHistory, TransactionResult,
    TransactionStatus,
};
pub use snapshot::{SnapshotRecorder, SnapshotSectionSet, TerminalKey, TerminalState};
pub use transaction::{TransactionBuffer, TransactionStep};
