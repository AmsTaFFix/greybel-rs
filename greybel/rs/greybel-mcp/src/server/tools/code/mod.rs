mod edit;
mod fix_list;
mod index;
mod project;
mod target;
mod text;

use std::fmt::Write as _;

use edit::EditWriter;
use fix_list::FixList;
use greybel_library::Library;
use greybel_type_analyzer::{Location, WorkspaceEdit};
use index::{SymbolIndex, SymbolScope};
pub(in crate::server) use project::CodeProject;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use target::SymbolTarget;
use text::SymbolText;

use crate::server::Server;
use crate::server::request::{OptionalText, RequestError, into_tool_contents};

#[derive(Debug, thiserror::Error)]
pub enum CodeError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("Provide either symbol, or path with line and column.")]
    Target,
    #[error("There is no symbol named \"{0}\".")]
    UnknownSymbol(String),
    #[error("\"{name}\" matches several symbols; use the full name or a position:\n{candidates}")]
    AmbiguousSymbol { name: String, candidates: String },
    #[error("{0} is not a GreyScript file of the project.")]
    UnknownFile(String),
    #[error("{0} is internal to Greybel's library modules; the public ones are {1}.")]
    InternalModule(String, String),
    #[error("\"{0}\" is not a valid name.")]
    InvalidName(String),
    #[error("There is no fix {0}; quick_fixes lists them.")]
    UnknownFix(u32),
    #[error("Nothing at that position can be renamed.")]
    NoRenameTarget,
    #[error(
        "Can't rename: code outside the project also uses it, and rename can't edit those files:\n{0}"
    )]
    UseOutsideProject(String),
    #[error("Can't rename: {0}")]
    BuiltinUse(String),
    #[error("{0}")]
    NameConflict(String),
    #[error("\"{0}\" is not a place; give it as path:line:column.")]
    InvalidPlace(String),
    #[error("{0} is not a possible use of the symbol; rename lists them.")]
    NotPossibleUse(String),
    #[error("{0} is outside the project and can't be edited.")]
    NotEditable(String),
    #[error("The edits of {0} overlap or don't fit its text.")]
    InvalidEdit(String),
    #[error("{path} can't be written: {error}. No file was changed.")]
    Write { path: String, error: std::io::Error },
    #[error(
        "{path} can't be written: {error}. These files were changed and couldn't be restored: {files}"
    )]
    Restore {
        path: String,
        error: std::io::Error,
        files: String,
    },
}

into_tool_contents!(CodeError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DocumentSymbolsRequest {
    /// GreyScript file, or a Greybel library module such as `greybel:scene`.
    pub path: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FindSymbolRequest {
    /// Part of a symbol's name, ignoring case: `form` finds `App.utils.format`. With a dot it matches the name path: `utils.form`.
    pub query: String,
    /// File and its imports, a library module such as `greybel:scene`, or a project folder to search; the current
    /// folder when absent.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub path: Option<String>,
    /// Include each symbol's source code.
    pub include_code: Option<bool>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum CallDirection {
    /// Functions that call the function.
    Callers,
    /// Functions the function calls.
    Callees,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CallHierarchyRequest {
    #[serde(flatten)]
    pub target: SymbolTarget,
    /// Which functions to list.
    pub direction: CallDirection,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RenameRequest {
    #[serde(flatten)]
    pub target: SymbolTarget,
    /// The new name.
    pub new_name: String,
    /// List the edits, or the refusal, without writing the files.
    pub dry_run: Option<bool>,
    /// Possible uses to rename too, each as the `path:line:column` that `rename` lists; check each one first.
    #[serde(default)]
    pub include_possible_uses: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct QuickFixListRequest {
    /// GreyScript file.
    pub path: String,
    /// One-based line; without it, the fixes of the entire file.
    pub line: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ApplyFixRequest {
    /// GreyScript file.
    pub path: String,
    /// The line given to quick_fixes, if any.
    pub line: Option<u32>,
    /// The fix's number in the quick_fixes list.
    pub fix: u32,
    /// List the edits without writing the files.
    pub dry_run: Option<bool>,
}

const SYMBOL_LIMIT: usize = 50;
const REFERENCE_LIMIT: usize = 200;

#[tool_router(router = code_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Lists the symbols of a GreyScript file or of a public Greybel library module, such as `greybel:scene`, as a tree with their kinds, types and lines."
    )]
    async fn document_symbols(
        &self,
        Parameters(params): Parameters<DocumentSymbolsRequest>,
    ) -> Result<String, CodeError> {
        let project_path =
            Library::resolve(&params.path).map_or(Some(params.path.as_str()), |_| None);
        let project = CodeProject::open(project_path)?;
        let uri = project.resolve_file(&params.path)?;
        let symbols = project.analyzer().document_symbols(&uri);

        if symbols.is_empty() {
            return Ok("The file defines no symbols.".to_owned());
        }

        let mut text = String::new();

        SymbolText::new(&project).write_tree(&uri, &symbols, 0, &mut text);

        Ok(text)
    }

    #[tool(
        description = "Finds GreyScript symbols of a project and of Greybel's public library modules by name, with their kind, full name, type, location and description, and their code with `include_code`."
    )]
    async fn find_symbol(
        &self,
        Parameters(params): Parameters<FindSymbolRequest>,
    ) -> Result<String, CodeError> {
        let library = params.path.as_deref().and_then(Library::resolve);
        let project = CodeProject::open(params.path.as_deref().filter(|_| library.is_none()))?;
        let scope = match params.path.as_deref() {
            Some(path) if library.is_some() || std::path::Path::new(path).is_file() => {
                let uri = project.resolve_file(path)?;

                SymbolScope::File(project.module_files(&uri))
            }
            Some(path) => SymbolScope::Folder(CodeProject::resolve_folder(path)),
            None => SymbolScope::Project,
        };
        let index = SymbolIndex::new(&project);
        let matches = index.search(&params.query, &scope);

        if matches.is_empty() {
            return Ok(format!("No symbol matches \"{}\".", params.query));
        }

        let symbols = SymbolText::new(&project);
        let mut text = String::new();

        for symbol in matches.iter().take(SYMBOL_LIMIT) {
            symbols.write_match(symbol, params.include_code.unwrap_or(false), &mut text);
        }

        if matches.len() > SYMBOL_LIMIT {
            let _ = writeln!(
                text,
                "... {} more; narrow the query or path.",
                matches.len() - SYMBOL_LIMIT
            );
        }

        Ok(text)
    }

    #[tool(
        description = "Lists up to 200 uses of a GreyScript symbol across the project with their lines, including possible uses on untyped receivers and linked method definitions; give the symbol by name, or by path, line and column."
    )]
    async fn find_references(
        &self,
        Parameters(target): Parameters<SymbolTarget>,
    ) -> Result<String, CodeError> {
        let project = target.open_project()?;
        let (uri, position) = target.locate(&project)?;
        let analyzer = project.analyzer();
        let (references, outside_references) =
            project.partition_locations(analyzer.references(&uri, position));
        let (possible, outside_possible) =
            project.partition_locations(analyzer.possible_references(&uri, position));
        let (passed_names, outside_passed_names) =
            project.partition_locations(analyzer.passed_names(&uri, position));
        let mut text = if references.is_empty() {
            "No references found in the project.\n".to_owned()
        } else {
            format!("{} references:\n", references.len())
        };

        project.write_places(&references, REFERENCE_LIMIT, &mut text);

        let members = analyzer.group_members(&uri, position);

        if !members.is_empty() {
            let _ = writeln!(
                text,
                "{} linked definitions, which rename renames with it:",
                members.len()
            );

            SymbolText::write_links(&members, &mut text);
        }

        let builtin_uses = analyzer.builtin_uses(&uri, position);

        if !builtin_uses.is_empty() {
            let _ = writeln!(
                text,
                "{} uses that also call a built-in method, so rename refuses:",
                builtin_uses.len()
            );

            for builtin in &builtin_uses {
                let _ = writeln!(text, "{}", SymbolText::format_builtin_use(builtin));
            }
        }

        for (locations, heading) in [
            (&outside_references, "references outside the project"),
            (&possible, "possible uses, whose receiver type is unknown"),
            (
                &outside_possible,
                "possible uses outside the project, whose receiver type is unknown",
            ),
            (
                &passed_names,
                "names passed with their map to a function that uses them as a key",
            ),
            (
                &outside_passed_names,
                "names outside the project, passed with their map to a function that uses them as a key",
            ),
        ] {
            if !locations.is_empty() {
                let _ = writeln!(text, "{} {heading}:", locations.len());

                project.write_places(locations, REFERENCE_LIMIT, &mut text);
            }
        }

        Ok(text.trim_end().to_owned())
    }

    #[tool(
        description = "Describes a GreyScript symbol as the editor's hover does: its type or signature, its documentation, and where it is defined. Give the symbol by name, or by path, line and column."
    )]
    async fn describe(
        &self,
        Parameters(target): Parameters<SymbolTarget>,
    ) -> Result<String, CodeError> {
        let project = target.open_project()?;
        let (uri, position) = target.locate(&project)?;
        let analyzer = project.analyzer();
        let Some(hover) = analyzer.hover(&uri, position) else {
            return Ok("No information is available for the symbol at this position.".to_owned());
        };
        let mut text = SymbolText::format_hover_text(&hover);
        let definitions = analyzer.definition(&uri, position);

        if !definitions.is_empty() {
            text.push_str("\n\nDefined at:");

            for location in definitions {
                let _ = write!(
                    text,
                    "\n{}",
                    CodeProject::format_place(&location.uri, location.range.start)
                );
            }
        }

        Ok(text)
    }

    #[tool(
        description = "Lists the functions that directly call a GreyScript function, or that it directly calls, with the call sites, covering every method a call can reach; give the function by name, or by path, line and column."
    )]
    async fn call_hierarchy(
        &self,
        Parameters(params): Parameters<CallHierarchyRequest>,
    ) -> Result<String, CodeError> {
        let project = params.target.open_project()?;
        let (uri, position) = params.target.locate(&project)?;
        let analyzer = project.analyzer();
        let items = analyzer.prepare_call_hierarchy(&uri, position);

        if items.is_empty() {
            return Ok("There is no function there.".to_owned());
        }

        let (calls, heading) = match params.direction {
            CallDirection::Callers => (analyzer.incoming_calls(&uri, position), "Called by"),
            CallDirection::Callees => (analyzer.outgoing_calls(&uri, position), "Calls"),
        };
        let functions: Vec<String> = items
            .iter()
            .map(|item| {
                format!(
                    "{} {} at {}",
                    SymbolText::to_kind_name(item.kind),
                    item.name,
                    CodeProject::format_place(&item.uri, item.selection_range.start)
                )
            })
            .collect();
        let mut text = format!("{}\n", functions.join(", "));

        if calls.is_empty() {
            let _ = write!(text, "{heading}: nothing found.");

            return Ok(text);
        }

        let _ = writeln!(text, "{heading}:");

        for call in &calls {
            SymbolText::write_call(&uri, call, params.direction, &mut text);
        }

        Ok(text)
    }

    #[tool(
        description = "Renames a GreyScript symbol and every use in the project's files, or lists the edits with `dry_run`; refuses a symbol code outside the project uses. See skill reference navigation.md before renaming methods."
    )]
    async fn rename(
        &self,
        Parameters(params): Parameters<RenameRequest>,
    ) -> Result<String, CodeError> {
        let project = params.target.open_project()?;
        let (uri, position) = params.target.locate(&project)?;
        let analyzer = project.analyzer();

        if analyzer.prepare_rename(&uri, position).is_none() {
            return Err(CodeError::NoRenameTarget);
        }

        let mut edit = analyzer
            .rename(&uri, position, &params.new_name)
            .ok_or_else(|| CodeError::InvalidName(params.new_name.clone()))?;
        let outside = edit.extract_files(|file| !project.is_project_file(file));

        if !outside.changes.is_empty() {
            let mut places = String::new();

            project.write_places(
                &CodeProject::list_edit_locations(&outside.changes),
                REFERENCE_LIMIT,
                &mut places,
            );

            return Err(CodeError::UseOutsideProject(places.trim_end().to_owned()));
        }

        if !edit.builtin_uses.is_empty() {
            let uses: Vec<String> = edit
                .builtin_uses
                .iter()
                .map(SymbolText::format_builtin_use)
                .collect();

            return Err(CodeError::BuiltinUse(uses.join("\n")));
        }

        if let Some(conflict) = &edit.name_conflict {
            return Err(CodeError::NameConflict(conflict.describe(&params.new_name)));
        }

        let selection = params
            .include_possible_uses
            .iter()
            .map(|place| CodeProject::parse_place(place).map(|target| (place, target)))
            .collect::<Result<Vec<_>, _>>()?;
        let list_possible = |edit: &WorkspaceEdit| {
            let mut locations = CodeProject::list_edit_locations(&edit.possible_changes);

            locations.extend(CodeProject::list_edit_locations(&edit.passed_name_changes));

            locations
        };
        let possible = list_possible(&edit);
        let outside_possible = list_possible(&outside);

        for (place, (file, start)) in &selection {
            let is_at =
                |location: &&Location| location.uri == *file && location.range.start == *start;

            if outside_possible.iter().any(|location| is_at(&location)) {
                return Err(CodeError::NotEditable((*place).clone()));
            }

            if !possible.iter().any(|location| is_at(&location)) {
                return Err(CodeError::NotPossibleUse((*place).clone()));
            }
        }

        edit.include_possible_changes(|file, change| {
            selection.iter().any(|(_, (selection_file, start))| {
                selection_file == file && *start == change.range.start
            })
        });

        let plan = EditWriter::new(&project).plan(&edit)?;
        let is_dry_run = params.dry_run.unwrap_or(false);
        let edit_locations = CodeProject::list_edit_locations(&edit.changes);
        let mut text = format!(
            "{} {} occurrences in {} files",
            if is_dry_run {
                "Would rename"
            } else {
                "Renamed"
            },
            edit_locations.len(),
            edit.changes.len()
        );

        let possible_remainder = CodeProject::list_edit_locations(&edit.possible_changes);
        let passed_name_remainder = CodeProject::list_edit_locations(&edit.passed_name_changes);
        let remainder_count = possible_remainder.len() + passed_name_remainder.len();

        if remainder_count < possible.len() {
            let _ = write!(
                text,
                ", including {} possible uses",
                possible.len() - remainder_count
            );
        }

        text.push_str(":\n");
        project.write_places(&edit_locations, REFERENCE_LIMIT, &mut text);

        if !edit.group.is_empty() {
            let _ = writeln!(
                text,
                "{} {} linked definitions:",
                if is_dry_run {
                    "Would also rename"
                } else {
                    "Also renamed"
                },
                edit.group.len()
            );

            SymbolText::write_links(&edit.group, &mut text);
        }

        for (remainder, heading) in [
            (
                &possible_remainder,
                "possible uses, whose receiver type is unknown",
            ),
            (
                &passed_name_remainder,
                "names passed with their map to a function that uses them as a key",
            ),
        ] {
            if remainder.is_empty() {
                continue;
            }

            let _ = writeln!(
                text,
                "Not renamed: {} {heading}. Check each; rename the ones that are uses by hand, or rename again with their places in include_possible_uses:",
                remainder.len()
            );

            project.write_places(remainder, REFERENCE_LIMIT, &mut text);
        }

        if !outside_possible.is_empty() {
            let _ = writeln!(
                text,
                "Not renamed: {} possible uses outside the project, which rename can't edit:",
                outside_possible.len()
            );

            project.write_places(&outside_possible, REFERENCE_LIMIT, &mut text);
        }

        if !is_dry_run {
            plan.write()?;
        }

        Ok(text.trim_end().to_owned())
    }

    #[tool(
        description = "Lists the quick fixes the analyzer has for a GreyScript file's problems, or one line's, as the editor does, such as adding `self.` or an `@ignore` comment; apply one with apply_fix."
    )]
    async fn quick_fixes(
        &self,
        Parameters(params): Parameters<QuickFixListRequest>,
    ) -> Result<String, CodeError> {
        let project = CodeProject::open(Some(&params.path))?;
        let uri = project.resolve_file(&params.path)?;
        let fixes = FixList::new(&project, &uri, params.line);

        if fixes.actions.is_empty() {
            return Ok("There are no quick fixes.".to_owned());
        }

        Ok(fixes.format_text(&uri))
    }

    #[tool(
        description = "Applies a quick fix by its number in the list `quick_fixes` returns for the same file and line, and returns the edits; it writes nothing when a file of the fix can't be written."
    )]
    async fn apply_fix(
        &self,
        Parameters(params): Parameters<ApplyFixRequest>,
    ) -> Result<String, CodeError> {
        let project = CodeProject::open(Some(&params.path))?;
        let uri = project.resolve_file(&params.path)?;
        let fixes = FixList::new(&project, &uri, params.line);
        let action = (params.fix as usize)
            .checked_sub(1)
            .and_then(|index| fixes.actions.get(index))
            .ok_or(CodeError::UnknownFix(params.fix))?;
        let is_dry_run = params.dry_run.unwrap_or(false);
        let mut text = format!(
            "{} \"{}\":\n",
            if is_dry_run { "Would apply" } else { "Applied" },
            action.title
        );

        for (file, edits) in &action.edit.changes {
            for change in edits {
                let _ = writeln!(
                    text,
                    "{}: {:?}",
                    CodeProject::format_place(file, change.range.start),
                    change.new_text
                );
            }
        }

        let plan = EditWriter::new(&project).plan(&action.edit)?;

        if !is_dry_run {
            plan.write()?;
        }

        Ok(text)
    }
}
