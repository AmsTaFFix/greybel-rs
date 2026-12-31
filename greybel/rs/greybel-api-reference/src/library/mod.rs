mod class;
mod function;
mod page;

use std::collections::HashSet;
use std::fmt::Write as _;

pub(crate) use class::{LibraryClass, LibraryField};
pub(crate) use function::LibraryFunction;
use greybel_documents::{SourceFile, Workspace};
use greybel_documents_memory_provider::MemoryProvider;
use greybel_library::Library;
use greybel_type_analyzer::{
    Analysis, Analyzer, Database, Dialect, DocumentIndex, Query, ScopeId, Site, Type,
    TypeDefinition, TypeDefinitionBody, TypeId,
};
pub(crate) use page::LibraryPage;

use crate::protocol::{TypePart, TypeText};

pub(crate) struct LibraryModule {
    pub(crate) name: String,
    /// The name the module's code gives its exported value, such as `scene`.
    pub(crate) binding: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) examples: Vec<String>,
    pub(crate) functions: Vec<LibraryFunction>,
    pub(crate) values: Vec<LibraryField>,
    pub(crate) classes: Vec<LibraryClass>,
    /// Type of a module without exported functions or values, such as `admin | null`.
    pub(crate) exports: Vec<TypeText>,
    pub(crate) types: Vec<TypeDefinition>,
    document: DocumentIndex,
}

impl LibraryModule {
    fn type_names(&self) -> HashSet<String> {
        let functions = self
            .functions
            .iter()
            .chain(self.classes.iter().flat_map(|class| class.methods.iter()));
        let fields = self
            .values
            .iter()
            .chain(self.classes.iter().flat_map(|class| class.fields.iter()));
        let texts = functions
            .flat_map(|function| {
                function
                    .arguments
                    .iter()
                    .flat_map(|argument| argument.types.iter())
                    .chain(&function.returns)
            })
            .chain(fields.flat_map(|field| field.types.iter()))
            .chain(&self.exports)
            .cloned()
            .chain(self.types.iter().flat_map(Self::describe_definition));
        let mut names: HashSet<String> = self
            .classes
            .iter()
            .filter_map(|class| class.extends.clone())
            .collect();

        for text in texts {
            names.extend(text.parts.into_iter().filter_map(|part| match part {
                TypePart::Name { name } => Some(name),
                TypePart::Text { .. } => None,
            }));
        }

        names
    }

    fn describe_definition(definition: &TypeDefinition) -> Vec<TypeText> {
        let doc = match &definition.body {
            TypeDefinitionBody::Alias(expr) => return vec![TypeText::from_type_expr(expr)],
            TypeDefinitionBody::Members(doc) => doc,
        };
        let functions = doc.functions.iter().flat_map(|function| {
            function
                .params
                .iter()
                .filter_map(|param| param.ty.as_ref())
                .chain(&function.returns)
        });

        doc.extends
            .iter()
            .chain(doc.properties.iter().map(|property| &property.ty))
            .chain(functions)
            .map(TypeText::from_type_expr)
            .collect()
    }
}

pub(crate) struct LibraryCatalog {
    modules: Vec<LibraryModule>,
}

impl LibraryCatalog {
    const ENTRY_PATH: &str = "library-reference.src";

    pub(crate) fn new() -> Self {
        let mut names: Vec<&str> = Library::public_names().collect();

        names.sort_unstable();

        let mut entry_source = String::new();

        for (index, name) in names.iter().enumerate() {
            let _ = writeln!(
                entry_source,
                "#import {} from \"{}:{name}\"",
                Self::format_import_name(index),
                Library::SCHEME
            );
        }

        let mut provider = MemoryProvider::new();

        provider.insert(Self::ENTRY_PATH, entry_source);

        let entry = MemoryProvider::create_uri(Self::ENTRY_PATH);
        let mut workspace = Workspace::with_database(
            Database::default(),
            Analyzer::document_options(Dialect::GreyScript),
        );

        workspace
            .load(&entry, &provider)
            .expect("Greybel's library modules are in memory");

        let analyzer = Analyzer::new(&workspace);
        let modules = analyzer.analysis(&entry).map_or_else(Vec::new, |analysis| {
            let mut modules: Vec<LibraryModule> = names
                .iter()
                .enumerate()
                .filter_map(|(index, name)| {
                    ModuleReader {
                        workspace: &workspace,
                        analyzer,
                        analysis,
                    }
                    .read(name, &Self::format_import_name(index))
                })
                .collect();

            Self::add_internal_types(&mut modules, analysis.model().type_definitions());

            modules
        });

        Self { modules }
    }

    /// Assigns each internal type to the first public module that references it, recursively.
    fn add_internal_types(modules: &mut [LibraryModule], definitions: &[TypeDefinition]) {
        let mut internal_types: Vec<&TypeDefinition> = definitions
            .iter()
            .filter(|definition| {
                !modules
                    .iter()
                    .any(|module| module.document == definition.document)
            })
            .collect();
        let mut has_change = true;

        while has_change {
            has_change = false;

            for module in modules.iter_mut() {
                let names = module.type_names();
                let (module_types, remainder): (Vec<_>, Vec<_>) = internal_types
                    .into_iter()
                    .partition(|definition| names.contains(&definition.name));

                internal_types = remainder;
                has_change |= !module_types.is_empty();
                module.types.extend(module_types.into_iter().cloned());
            }
        }
    }

    pub(crate) fn modules(&self) -> &[LibraryModule] {
        &self.modules
    }

    fn format_import_name(index: usize) -> String {
        format!("module_{index}")
    }
}

struct ModuleReader<'a> {
    workspace: &'a Workspace<Database>,
    analyzer: Analyzer<'a>,
    analysis: &'a Analysis,
}

impl ModuleReader<'_> {
    fn read(&self, name: &str, import_name: &str) -> Option<LibraryModule> {
        let target = format!("{}:{name}", Library::SCHEME);
        let uri = Library::resolve(&target)?;
        let file = self.workspace.file(&uri)?;
        let document = self.analysis.document(file)?;
        let exports = self.analysis.global_type(import_name)?;
        let mut query = Query::new(self.analysis);
        let db = self.workspace.db();
        let parse = file.parse(db);
        let mut functions = Vec::new();
        let mut values = Vec::new();
        let mut classes = Vec::new();

        for member in query.members(exports) {
            if member.from_api {
                continue;
            }

            if let Some(function) = LibraryFunction::read(&query, &member.name, member.ty) {
                functions.push(function);
            } else if let Some(class) = parse
                .ast()
                .and_then(|ast| LibraryClass::read(&mut query, ast, &member.name, member.ty))
            {
                values.push(LibraryField {
                    types: vec![TypeText::from_name(&class.name)],
                    name: member.name,
                    description: None,
                    is_static: false,
                });
                classes.push(class);
            } else {
                values.push(LibraryField {
                    types: LibraryFunction::describe(&query, member.ty),
                    name: member.name,
                    description: None,
                    is_static: false,
                });
            }
        }

        functions.sort_by(|a, b| a.name.cmp(&b.name));
        values.sort_by(|a, b| a.name.cmp(&b.name));
        classes.sort_by(|a, b| a.name.cmp(&b.name));

        let export_types = if functions.is_empty() && values.is_empty() {
            Self::describe_exports(&query, exports)
        } else {
            Vec::new()
        };

        let documentation = self.analyzer.file_documentation(&uri).unwrap_or_default();

        Some(LibraryModule {
            binding: Library::binding(&uri)
                .map(str::to_owned)
                .or_else(|| self.find_binding(file, exports)),
            description: documentation.description,
            examples: documentation.examples,
            exports: export_types,
            types: self
                .analysis
                .model()
                .type_definitions()
                .iter()
                .filter(|definition| definition.document == document)
                .cloned()
                .collect(),
            functions,
            values,
            classes,
            name: target,
            document,
        })
    }

    fn describe_exports(query: &Query<'_>, exports: TypeId) -> Vec<TypeText> {
        let types = query.types();

        if matches!(types.get(exports), Type::Any | Type::Unknown) {
            return Vec::new();
        }

        let mut variants: Vec<TypeId> = types.variants(exports).collect();

        variants.sort_by_key(|&variant| matches!(types.get(variant), Type::Null));

        variants
            .into_iter()
            .map(|variant| TypeText::from_display(&query.display(variant).to_string()))
            .collect()
    }

    fn find_binding(&self, file: SourceFile, exports: TypeId) -> Option<String> {
        let db = self.workspace.db();
        let parse = file.parse(db);
        let ast = parse.ast()?;
        let model = self.analysis.model();
        let function = model.function_at(Site {
            document: self.analysis.document(file)?,
            node: ast.root(),
        })?;

        model
            .variables(ScopeId::Function(function))
            .find(|&(_, variable)| model.slot_type(variable) == exports)
            .map(|(name, _)| name.to_owned())
    }
}
