use std::io;
use std::path::{Path, PathBuf};

use super::{BundledSkill, SkillFrontmatter, SkillLibrary};

#[derive(Debug, thiserror::Error)]
pub enum SkillInstallError {
    #[error(
        "{} exists and wasn't written by Greybel; pass --force to replace it.",
        folder.display()
    )]
    UnmanagedSkill { folder: PathBuf },
    #[error("Couldn't write {}: {source}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

#[derive(Debug, Clone)]
pub struct SkillInstallation {
    pub folder: PathBuf,
    pub force: bool,
}

impl SkillInstallation {
    #[must_use]
    pub fn resolve_skills_folder(base: &Path) -> PathBuf {
        base.join(".agents").join("skills")
    }

    /// Checks every folder before writing any; a folder Greybel didn't write is replaced only with [`Self::force`].
    pub fn install(&self) -> Result<Vec<PathBuf>, SkillInstallError> {
        for skill in SkillLibrary::SKILLS {
            let folder = self.folder.join(skill.name);

            if folder.exists() && !self.force && !Self::is_generated(&folder) {
                return Err(SkillInstallError::UnmanagedSkill { folder });
            }
        }

        SkillLibrary::SKILLS
            .iter()
            .map(|skill| self.write(skill))
            .collect()
    }

    fn write(&self, skill: &BundledSkill) -> Result<PathBuf, SkillInstallError> {
        let folder = self.folder.join(skill.name);
        let create_write_error = |path: &Path| {
            let path = path.to_owned();

            move |source| SkillInstallError::Write { path, source }
        };

        if folder.exists() {
            std::fs::remove_dir_all(&folder).map_err(create_write_error(&folder))?;
        }

        for file in skill.files {
            let path = folder.join(file.path);

            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(create_write_error(parent))?;
            }

            std::fs::write(&path, file.text).map_err(create_write_error(&path))?;
        }

        Ok(folder)
    }

    fn is_generated(folder: &Path) -> bool {
        std::fs::read_to_string(folder.join(BundledSkill::MANIFEST))
            .is_ok_and(|text| SkillFrontmatter::parse(&text).is_generated())
    }
}
