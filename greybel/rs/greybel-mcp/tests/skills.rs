use std::collections::BTreeSet;
use std::path::Path;

use greybel_mcp::skills::{BundledSkill, SkillLibrary};
use serde_json::{Value, json};

use crate::support::skills::{
    SKILL_WORD_ALLOWLIST, collect_schema_model_words, collect_schema_words,
    extract_backticked_words, extract_game_queries, extract_json_examples, fetch_guide_chapter_ids,
    iter_texts, list_every_tool,
};
use crate::support::{Client, create_options, run};

#[test]
fn should_bundle_valid_skills_named_after_their_folders() {
    let skills = SkillLibrary::create_mcp_skills();

    rmcp::model::validate_skills(&skills).expect("valid skills");

    for skill in SkillLibrary::SKILLS {
        let frontmatter = skill.parse_frontmatter();
        let description = &frontmatter.description;

        assert_eq!(frontmatter.name, skill.name);
        assert!(frontmatter.is_generated(), "{}", skill.name);
        assert!(
            (1..=1024).contains(&description.chars().count()),
            "{}: {} characters",
            skill.name,
            description.chars().count()
        );
        assert!(
            !description.contains(": ") && !description.contains(" #"),
            "{}'s description must be a plain YAML scalar: {description}",
            skill.name
        );
        assert!(
            skill.manifest().text.lines().count() < 500,
            "{}",
            skill.name
        );
    }
}

#[test]
fn should_bundle_exactly_the_references_each_skill_links() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/references");
    let mut sources: BTreeSet<String> = std::fs::read_dir(folder)
        .expect("the references folder")
        .map(|entry| {
            format!(
                "references/{}",
                entry.expect("an entry").file_name().to_string_lossy()
            )
        })
        .collect();

    for skill in SkillLibrary::SKILLS {
        let linked_paths: BTreeSet<&str> = skill
            .manifest()
            .text
            .split("](")
            .skip(1)
            .filter_map(|link| link.split(')').next())
            .collect();
        let bundled_paths: BTreeSet<&str> = skill.files[1..].iter().map(|file| file.path).collect();

        assert_eq!(linked_paths, bundled_paths, "{}", skill.name);

        for path in bundled_paths {
            sources.remove(path);
        }
    }

    assert!(sources.is_empty(), "references no skill links: {sources:?}");
}

#[test]
fn should_cover_every_tool_and_name_only_known_words() {
    run(async {
        let tools = list_every_tool().await;
        let names: BTreeSet<String> = tools
            .iter()
            .map(|tool| tool["name"].as_str().expect("a name").to_owned())
            .collect();
        let mentioned_words: BTreeSet<String> =
            iter_texts().flat_map(extract_backticked_words).collect();
        let mut known_words = names.clone();

        for tool in &tools {
            collect_schema_words(&tool["inputSchema"], &mut known_words);
        }

        collect_schema_model_words(&mut known_words);
        known_words.extend(SKILL_WORD_ALLOWLIST.iter().map(|word| (*word).to_owned()));
        known_words.extend(fetch_guide_chapter_ids().await);

        let unmentioned_tools: Vec<&String> = names.difference(&mentioned_words).collect();
        let unknown_words: Vec<&String> = mentioned_words.difference(&known_words).collect();

        assert!(
            unmentioned_tools.is_empty(),
            "tools no skill mentions: {unmentioned_tools:?}"
        );
        assert!(
            unknown_words.is_empty(),
            "words that name no tool, field or setting: {unknown_words:?}"
        );
    });
}

#[test]
fn should_use_valid_and_mandatory_fields_in_examples() {
    run(async {
        let tools = list_every_tool().await;

        for example in extract_json_examples() {
            let is_compatible = tools.iter().any(|tool| {
                let schema = &tool["inputSchema"];
                let properties = schema["properties"].as_object();
                let has_fields = example.as_object().is_some_and(|fields| {
                    fields.keys().all(|key| {
                        properties.is_some_and(|properties| properties.contains_key(key))
                    })
                });
                let has_required = schema["required"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .all(|field| example.get(field).is_some());

                has_fields && has_required
            });

            assert!(is_compatible, "no tool takes {example}");
        }
    });
}

#[test]
fn should_list_the_skills_through_mcp() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let listed_response = client.request("skills/list", json!({})).await;
        let uris: Vec<&str> = listed_response["skills"]
            .as_array()
            .expect("skills")
            .iter()
            .filter_map(|skill| skill["uri"].as_str())
            .collect();
        let coder = client
            .request(
                "skills/get",
                json!({ "uri": "skill://greyscript-coder/SKILL.md" }),
            )
            .await;
        let reference = client
            .request(
                "resources/read",
                json!({ "uri": "skill://greyscript-qa/references/testing.md" }),
            )
            .await;
        let resources = client.request("resources/list", json!({})).await;

        assert_eq!(
            uris,
            SkillLibrary::SKILLS
                .iter()
                .map(|skill| skill.format_uri(BundledSkill::MANIFEST))
                .collect::<Vec<_>>()
        );
        assert_eq!(coder["skill"]["frontmatter"]["name"], "greyscript-coder");
        assert_eq!(
            reference["contents"][0]["text"],
            SkillLibrary::find_file("skill://greyscript-qa/references/testing.md")
                .expect("the file")
                .1
                .text
        );
        assert_eq!(
            resources["resources"].as_array().map(Vec::len),
            Some(SkillLibrary::SKILLS.len())
        );
    });
}

#[test]
fn should_run_the_game_queries_in_the_simulated_world() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        for query in extract_game_queries() {
            let (text, _) = client.call("run", json!({ "code": query })).await;

            assert!(
                text.starts_with("The program completed.\n\nTerminal:\n")
                    && !text.contains("No router answers")
                    && !text.contains("can't be reached")
                    && !text.contains("There is no such"),
                "{query}\n{text}"
            );
        }
    });
}
