use std::fmt::Write as _;

use greybel_api_reference::ApiReference;
use greybel_api_reference::protocol::{Member, Search, Section};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::request::into_tool_contents;

#[derive(Debug, thiserror::Error)]
enum ApiError {
    #[error("The API has no type \"{owner}\".{suggestion} Use api_search to find one.")]
    UnknownType { owner: String, suggestion: String },
    #[error("\"{owner}\" has no member \"{member}\".{suggestion}")]
    UnknownMember {
        owner: String,
        member: String,
        suggestion: String,
    },
}

into_tool_contents!(ApiError);

const LANGUAGE: &str = "greyscript";

struct ApiNameIndex<'a> {
    sections: &'a [Section],
}

impl<'a> ApiNameIndex<'a> {
    /// The most types a chain of `extends` is followed through, which also ends a cycle.
    const EXTENSION_LIMIT: usize = 16;
    const SUGGESTION_LIMIT: usize = 3;

    const fn new(sections: &'a [Section]) -> Self {
        Self { sections }
    }

    fn resolve(&self, name: &str) -> Result<String, ApiError> {
        let (owner, member) = match name.rsplit_once('.') {
            Some((owner, member)) => (owner, Some(member)),
            None => (name, None),
        };

        match member {
            None => self.resolve_type_or_global(owner),
            Some(member) => {
                if let Some(class) = self.find_module_class(name) {
                    return Ok(Self::write_page(class));
                }

                let section = self.section(owner)?;

                self.find_member(section, member)
                    .map(|(owner, member)| member.to_markdown(owner.member_owner(), LANGUAGE))
                    .ok_or_else(|| ApiError::UnknownMember {
                        suggestion: Self::format_name_suggestion(
                            member,
                            section.members.iter().map(|member| member.name.as_str()),
                        ),
                        owner: section.name.clone(),
                        member: member.to_owned(),
                    })
            }
        }
    }

    fn find_member<'b>(
        &'b self,
        section: &'b Section,
        name: &str,
    ) -> Option<(&'b Section, &'b Member)> {
        std::iter::successors(Some(section), |owner| {
            self.find_type(owner.extends.as_deref()?)
        })
        .take(Self::EXTENSION_LIMIT)
        .find_map(|owner| {
            owner
                .members
                .iter()
                .find(|member| member.name == name)
                .map(|member| (owner, member))
        })
    }

    fn find_type(&self, name: &str) -> Option<&'a Section> {
        let reference = ApiReference::instance();

        self.sections
            .iter()
            .find(|section| section.name == name)
            .or_else(|| {
                reference.overview().libraries.iter().find_map(|library| {
                    reference
                        .module_sections(&library.name)
                        .find(|section| section.name == name)
                })
            })
    }

    fn resolve_type_or_global(&self, owner: &str) -> Result<String, ApiError> {
        if let Some(section) = self
            .sections
            .iter()
            .find(|section| section.name.eq_ignore_ascii_case(owner))
        {
            return Ok(Self::write_page(section));
        }

        let mut matches: Vec<_> = self
            .sections
            .iter()
            .flat_map(|section| {
                section
                    .members
                    .iter()
                    .filter(move |member| member.name == owner)
                    .map(move |member| (section, member))
            })
            .collect();
        let libraries = &ApiReference::instance().overview().libraries;
        let is_library =
            |section: &Section| libraries.iter().any(|entry| entry.name == section.name);

        // A bare name is a global first, such as `poll_input` rather than `greybel.poll_input`.
        if matches.iter().any(|(section, _)| !is_library(section)) {
            matches.retain(|(section, _)| !is_library(section));
        }

        if let [(section, member)] = matches.as_slice() {
            return Ok(member.to_markdown(section.member_owner(), LANGUAGE));
        }

        let suggestion = if matches.is_empty() {
            Self::format_name_suggestion(
                owner,
                self.sections.iter().map(|section| section.name.as_str()),
            )
        } else {
            let names = matches
                .iter()
                .map(|(section, _)| format!("`{}.{}`", section.name, owner))
                .take(Self::SUGGESTION_LIMIT)
                .collect::<Vec<_>>();

            Self::format_suggestions(&names)
        };

        Err(ApiError::UnknownType {
            owner: owner.to_owned(),
            suggestion,
        })
    }

    fn write_page(section: &Section) -> String {
        let mut text = section.to_markdown(LANGUAGE);

        for type_section in ApiReference::instance().module_sections(&section.name) {
            text.push('\n');
            text.push_str(&type_section.to_markdown(LANGUAGE));
        }

        text
    }

    /// An exact type name or a library module's binding, such as `scene` for `greybel:scene`, comes before a type
    /// whose name differs only in case, such as `Scene`.
    fn section(&self, owner: &str) -> Result<&Section, ApiError> {
        self.sections
            .iter()
            .find(|section| section.name == owner)
            .or_else(|| {
                self.sections
                    .iter()
                    .find(|section| section.binding.as_deref() == Some(owner))
            })
            .or_else(|| self.find_module_class(owner))
            .or_else(|| {
                self.sections
                    .iter()
                    .find(|section| section.name.eq_ignore_ascii_case(owner))
            })
            .ok_or_else(|| ApiError::UnknownType {
                suggestion: Self::format_name_suggestion(
                    owner,
                    self.sections.iter().map(|section| section.name.as_str()),
                ),
                owner: owner.to_owned(),
            })
    }

    fn find_module_class(&self, owner: &str) -> Option<&Section> {
        let (binding, class) = owner.rsplit_once('.')?;
        let module = self
            .sections
            .iter()
            .find(|section| section.binding.as_deref() == Some(binding))?;

        ApiReference::instance()
            .module_sections(&module.name)
            .find(|section| section.name == class)
    }

    fn compute_edit_distance(a: &str, b: &str) -> usize {
        let a: Vec<char> = a.chars().collect();
        let b: Vec<char> = b.chars().collect();
        let mut previous: Vec<usize> = (0..=b.len()).collect();
        let mut current = vec![0; b.len() + 1];

        for (i, a) in a.iter().enumerate() {
            current[0] = i + 1;

            for (j, b) in b.iter().enumerate() {
                current[j + 1] = (previous[j + 1] + 1)
                    .min(current[j] + 1)
                    .min(previous[j] + usize::from(a != b));
            }

            std::mem::swap(&mut previous, &mut current);
        }

        previous[b.len()]
    }

    fn format_suggestions(names: &[String]) -> String {
        match names {
            [] => String::new(),
            [name] => format!(" Did you mean {name}?"),
            names => format!(" Did you mean one of {}?", names.join(", ")),
        }
    }

    fn format_name_suggestion<'b>(
        name: &str,
        candidates: impl IntoIterator<Item = &'b str>,
    ) -> String {
        let lowercase = name.to_lowercase();
        let max_distance = name.chars().count().max(3) / 3;
        let mut matches: Vec<(usize, &str)> = candidates
            .into_iter()
            .filter_map(|candidate| {
                let candidate_lowercase = candidate.to_lowercase();
                let has_substring_match = candidate_lowercase.contains(&lowercase)
                    || lowercase.contains(&candidate_lowercase);
                let distance = Self::compute_edit_distance(&lowercase, &candidate_lowercase);

                (has_substring_match || distance <= max_distance).then_some((distance, candidate))
            })
            .collect();

        matches.sort_unstable();
        if let Some(&(distance, _)) = matches.first() {
            matches.retain(|(candidate, _)| *candidate == distance);
        }

        matches.dedup_by_key(|&mut (_, candidate)| candidate);
        matches.truncate(Self::SUGGESTION_LIMIT);

        let names = matches
            .into_iter()
            .map(|(_, candidate)| format!("`{candidate}`"))
            .collect::<Vec<_>>();

        Self::format_suggestions(&names)
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ApiSearchRequest {
    /// Case-insensitive part of a type or `type.member` name; library functions match as `scene.palette` or
    /// `greybel:scene.palette`.
    pub query: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ApiReferenceRequest {
    /// A type or member, such as `shell` or `shell.host_computer`, or a library module, function or type, such as
    /// `greybel:scene` or `scene.palette`.
    pub name: String,
}

struct NameRank {
    query: String,
}

impl NameRank {
    const EXACT: u8 = 0;
    const PART: u8 = 2;
    const WORD: u8 = 1;

    fn new(query: &str) -> Self {
        Self {
            query: query.to_lowercase(),
        }
    }

    fn rank(&self, name: &str) -> u8 {
        let name = name.to_lowercase();

        if name == self.query {
            Self::EXACT
        } else if name.split(['_', '.']).any(|word| word == self.query)
            || name.starts_with(&self.query)
        {
            Self::WORD
        } else {
            Self::PART
        }
    }
}

#[tool_router(router = api_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Finds types and members of the GreyScript API and of Greybel's library modules whose names contain the query, exact names first; read one with api_reference."
    )]
    async fn api_search(&self, Parameters(params): Parameters<ApiSearchRequest>) -> String {
        let result = ApiReference::instance().search(&Search {
            query: params.query.clone().into(),
            excluded_tags: Vec::new().into(),
        });
        let rank_order = NameRank::new(&params.query);
        let sections = ApiReference::instance().sections();
        let mut entries: Vec<(u8, String)> = result
            .types
            .iter()
            .map(|name| (rank_order.rank(name), format!("type {name}")))
            .chain(result.members.iter().map(|path| {
                let binding = sections
                    .iter()
                    .find(|section| section.name == path.owner)
                    .map(Section::member_owner)
                    .filter(|binding| *binding != path.owner);
                let name = format!("{}.{}", binding.unwrap_or(&path.owner), path.name);
                let rank = rank_order.rank(&path.name).min(rank_order.rank(&name));

                match binding {
                    Some(_) => (rank, format!("{name} ({})", path.owner)),
                    None => (rank, name),
                }
            }))
            .collect();

        if entries.is_empty() {
            return "No API types or members match.".to_owned();
        }

        entries.sort_by_key(|(rank, _)| *rank);

        let mut text = String::new();

        if entries[0].0 != NameRank::EXACT {
            let _ = writeln!(
                text,
                "No type or member is named `{}`; these names contain it:",
                params.query
            );
        }

        for (_, entry) in entries {
            let _ = writeln!(text, "{entry}");
        }

        text
    }

    #[tool(
        description = "Returns the Markdown reference of a GreyScript API type or member, or of a Greybel library module, function or type, with signatures, descriptions and examples."
    )]
    async fn api_reference(
        &self,
        Parameters(params): Parameters<ApiReferenceRequest>,
    ) -> Result<String, ApiError> {
        ApiNameIndex::new(ApiReference::instance().sections()).resolve(&params.name)
    }
}
