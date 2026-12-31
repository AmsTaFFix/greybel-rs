use rmcp::model::{
    ReadResourceResult, Resource, ResourceContents, Skill, SkillFrontmatter, SkillResource,
    SkillResources,
};

use super::{BundledSkill, SkillLibrary};

impl SkillLibrary {
    const MARKDOWN: &str = "text/markdown";

    #[must_use]
    pub fn create_mcp_skills() -> Vec<Skill> {
        Self::SKILLS.iter().map(Self::to_mcp_skill).collect()
    }

    #[must_use]
    pub fn create_manifest_resources() -> Vec<Resource> {
        Self::SKILLS
            .iter()
            .map(|skill| {
                let frontmatter = skill.parse_frontmatter();
                let manifest = skill.manifest();

                Resource::new(skill.format_uri(manifest.path), frontmatter.name)
                    .with_description(frontmatter.description)
                    .with_mime_type(Self::MARKDOWN)
                    .with_size(manifest.text.len() as u64)
            })
            .collect()
    }

    #[must_use]
    pub fn read(uri: &str) -> Option<ReadResourceResult> {
        let (_, file) = Self::find_file(uri)?;

        Some(ReadResourceResult::new(vec![
            ResourceContents::text(file.text, uri).with_mime_type(Self::MARKDOWN),
        ]))
    }

    fn to_mcp_skill(skill: &BundledSkill) -> Skill {
        let frontmatter_text = skill.parse_frontmatter();
        let mut frontmatter =
            SkillFrontmatter::new(frontmatter_text.name, frontmatter_text.description);

        if !frontmatter_text.metadata.is_empty() {
            frontmatter =
                frontmatter.with_field("metadata", serde_json::json!(frontmatter_text.metadata));
        }

        let mut files: Vec<SkillResource> = skill
            .files
            .iter()
            .map(|file| {
                SkillResource::from_bytes(skill.format_uri(file.path), file.text.as_bytes())
            })
            .collect();

        files.sort_by(|a, b| a.uri.cmp(&b.uri));

        Skill::new(
            skill.format_uri(BundledSkill::MANIFEST),
            frontmatter,
            SkillResources::Files(files),
        )
    }
}
