mod frontmatter;
mod install;
mod library;
mod mcp;

pub use frontmatter::SkillFrontmatter;
pub use install::{SkillInstallError, SkillInstallation};
pub use library::{BundledFile, BundledSkill, SkillLibrary};
