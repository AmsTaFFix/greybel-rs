use greybel_mcp::skills::SkillLibrary;

use crate::support::Project;

#[test]
fn should_install_every_skill_into_the_project_and_replace_its_own_ones() {
    let project = Project::new(&[]);
    let first = project.run(&["skill", "install"], "");
    let again = project.run(&["skill", "install"], "");

    assert!(first.success(), "{first:?}");
    assert!(again.success(), "{again:?}");

    let folder = std::path::Path::new(".agents").join("skills");

    assert!(
        first
            .stdout()
            .starts_with(&format!("Installed 6 skills in {}:\n", folder.display())),
        "{first:?}"
    );

    for skill in SkillLibrary::SKILLS {
        for file in skill.files {
            assert_eq!(
                project.read(format!(".agents/skills/{}/{}", skill.name, file.path)),
                file.text
            );
        }
    }
}

#[test]
fn should_require_force_to_replace_a_skill_folder_from_another_source() {
    let project = Project::new(&[("skills/greyscript-qa/SKILL.md", "my own skill\n")]);
    let without_force = project.run(&["skill", "install", "--dir", "skills"], "");
    let original = project.read("skills/greyscript-qa/SKILL.md");
    let with_force = project.run(&["skill", "install", "--dir", "skills", "--force"], "");

    assert!(!without_force.success(), "{without_force:?}");
    assert_eq!(original, "my own skill\n");
    assert!(with_force.success(), "{with_force:?}");
    assert!(
        project
            .read("skills/greyscript-qa/SKILL.md")
            .starts_with("---\nname: greyscript-qa\n")
    );
}
