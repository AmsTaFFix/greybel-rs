mod analysis;
mod analyzer;
mod annotation;
mod api;
mod database;
mod diagnostic;
mod ide;
mod index;
mod infer;
mod input_hash;
mod layer;
mod lookup;
mod member_access;
mod model;
mod program;
mod shared_program;
mod sidx;
mod types;

pub use analysis::{Analysis, Query, ReferenceTable};
pub use analyzer::{Analyzer, DiagnosticCache};
pub use annotation::{
    DocComment, FunctionDoc, FunctionTypeParameter, InvalidTag, ParamDoc, PropertyDoc, TemplateDoc,
    TextPosition, TypeDoc, TypeExpr, TypeLiteral,
};
pub use api::Api;
pub use database::{AnalysisSource, Database, Db};
pub use diagnostic::{Diagnostic, DiagnosticKind, DiagnosticOptions, Severity};
pub use greybel_core::Dialect;
pub use greybel_documents::{Uri, Workspace};
pub use ide::{
    BuiltinUse, CallHierarchyCall, CallHierarchyItem, CodeAction, ColorInformation, CompletionItem,
    CompletionItemKind, DocumentSymbol, FileRenames, Fold, FoldKind, GroupMember, Hover, HoverKind,
    InlayHint, InlayHintKind, InlayHintOptions, Location, MemberLink, MoveRefusal, NameConflict,
    ParameterInformation, SignatureHelp, SymbolKind, TextEdit, TypeHierarchyItem, WorkspaceEdit,
    WorkspaceSymbol,
};
pub use lookup::Member;
pub use model::{
    CustomType, DeclaredFunction, DeclaredId, DeclaredParameter, DocumentIndex, Documentation,
    FunctionData, FunctionId, GenericInstance, GenericInstanceId, Key, MapData, MapId, MapOrigin,
    NameId, Parameter, ParameterText, ScopeId, SemanticModel, Site, SlotId, TypeDefinition,
    TypeDefinitionBody,
};
pub use program::RootKind;
pub use shared_program::SharedModules;
pub use sidx::{FileIndex, UnresolvedFileIndex, WorkspaceIndex};
pub use types::{ApiFunction, FunctionRef, Type, TypeDisplay, TypeId, TypeTable};
