use super::SkillFrontmatter;

#[derive(Debug, Clone, Copy)]
pub struct BundledFile {
    pub path: &'static str,
    pub text: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct BundledSkill {
    pub name: &'static str,
    pub files: &'static [BundledFile],
}

impl BundledSkill {
    pub const MANIFEST: &str = "SKILL.md";
    pub const URI_SCHEME: &str = "skill://";

    #[must_use]
    pub fn manifest(&self) -> &'static BundledFile {
        &self.files[0]
    }

    #[must_use]
    pub fn parse_frontmatter(&self) -> SkillFrontmatter {
        SkillFrontmatter::parse(self.manifest().text)
    }

    #[must_use]
    pub fn format_uri(&self, path: &str) -> String {
        format!("{}{}/{path}", Self::URI_SCHEME, self.name)
    }
}

pub struct SkillLibrary;

macro_rules! skill_file {
    ($path:literal) => {
        BundledFile {
            path: $path,
            text: include_str!(concat!("../../skills/", $path)),
        }
    };
    ($skill:literal, $path:literal) => {
        BundledFile {
            path: $path,
            text: include_str!(concat!("../../skills/", $skill, "/", $path)),
        }
    };
}

macro_rules! bundled_skill {
    ($name:literal, [$($reference:literal),* $(,)?]) => {
        BundledSkill {
            name: $name,
            files: &[skill_file!($name, "SKILL.md"), $(skill_file!($reference)),*],
        }
    };
}

impl SkillLibrary {
    pub const SKILLS: &[BundledSkill] = &[
        bundled_skill!(
            "greyscript-coder",
            [
                "references/mcp-basics.md",
                "references/api-and-guide.md",
                "references/diagnostics.md",
                "references/running.md",
                "references/sessions.md",
            ]
        ),
        bundled_skill!(
            "greyscript-reviewer",
            [
                "references/mcp-basics.md",
                "references/api-and-guide.md",
                "references/diagnostics.md",
                "references/navigation.md",
                "references/testing.md",
            ]
        ),
        bundled_skill!(
            "greyscript-qa",
            [
                "references/mcp-basics.md",
                "references/running.md",
                "references/testing.md",
                "references/diagnostics.md",
                "references/sessions.md",
            ]
        ),
        bundled_skill!(
            "greyscript-architect",
            [
                "references/mcp-basics.md",
                "references/building.md",
                "references/navigation.md",
                "references/api-and-guide.md",
            ]
        ),
        bundled_skill!(
            "greyhack-assistant",
            [
                "references/mcp-basics.md",
                "references/game.md",
                "references/building.md",
                "references/game-queries.md",
                "references/sessions.md",
            ]
        ),
        bundled_skill!(
            "greyhack-qa",
            [
                "references/mcp-basics.md",
                "references/game.md",
                "references/running.md",
                "references/testing.md",
                "references/sessions.md",
            ]
        ),
    ];

    #[must_use]
    pub fn find_file(uri: &str) -> Option<(&'static BundledSkill, &'static BundledFile)> {
        let (name, path) = uri
            .strip_prefix(BundledSkill::URI_SCHEME)?
            .split_once('/')?;
        let skill = Self::SKILLS.iter().find(|skill| skill.name == name)?;
        let file = skill.files.iter().find(|file| file.path == path)?;

        Some((skill, file))
    }
}
