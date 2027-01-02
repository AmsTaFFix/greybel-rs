use greybel_core::{NodeKind, Position};
use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{Analyzer, DiagnosticKind, Dialect};

use super::call_hierarchy::list_callers_in;
use super::workspace::{find_position, load, reference_places};
use super::{PATH, main_global, uri, with_document};

pub const TYPES: &str = "// @type Price
// @property {number} amount
// @property {string} currency

// @type Basket
// @property {Price} total
// @property {list<string>} names
";

pub const DECLARED_PRICE: &str = "// @param {string} item
// @param {number} count
// @returns {Price}";

/// `Shop.price` under `comment`, and the function `fake`, which takes its place.
pub fn shop_source(comment: &str, fake: &str) -> String {
    format!(
        "{TYPES}
Shop = {{}}
{comment}
Shop.price = function(item, count)
  return {{\"amount\": count, \"currency\": \"eur\"}}
end function
buy = function
  return Shop.price(\"tea\", 1)
end function
{fake}
bought = buy"
    )
}

pub const NULL_FAKE: &str = "Shop.price = function(item, count)
  globals.seen = item
  return null
end function";

pub fn shop_global(comment: &str, fake: &str, name: &str) -> String {
    main_global(
        &with_document(Dialect::GreyScript, &shop_source(comment, fake)),
        name,
    )
}

pub fn implicit_types(comment: &str, fake: &str) -> Vec<String> {
    let workspace = with_document(Dialect::GreyScript, &shop_source(comment, fake));

    Analyzer::new(&workspace)
        .all_diagnostics(&uri(PATH))
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::ImplicitAny)
        .map(|diagnostic| diagnostic.message)
        .collect()
}

/// The type that a property of the written type keeps after `value` is assigned to it.
pub fn property_after_assignment(written_type: &str, value: &str) -> String {
    let source = format!(
        "{TYPES}
// @type Context
// @property {{{written_type}}} held

Shop = {{}}
// @param {{Context}} context
Shop.fill = function(context)
  context.held = {value}
end function
// @param {{Context}} context
Shop.read = function(context)
  held = context.held
  globals.read = @held
end function
Shop.fill({{}})
Shop.read({{}})"
    );

    main_global(&with_document(Dialect::GreyScript, &source), "read")
}

pub fn reference_lines(source: &str, needle: &str, nth: usize) -> Vec<u32> {
    let workspace = with_document(Dialect::GreyScript, source);

    reference_places(&workspace, PATH, find_position(source, needle, nth))
        .into_iter()
        .map(|(_, position)| position.line)
        .collect()
}

pub fn possible_lines(source: &str, needle: &str, nth: usize) -> Vec<u32> {
    let workspace = with_document(Dialect::GreyScript, source);

    Analyzer::new(&workspace)
        .possible_references(&uri(PATH), find_position(source, needle, nth))
        .into_iter()
        .map(|location| location.range.start.line)
        .collect()
}

pub fn rejected_arguments(source: &str) -> Vec<String> {
    let workspace = with_document(Dialect::GreyScript, source);

    Analyzer::new(&workspace)
        .all_diagnostics(&uri(PATH))
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::CallSignatureMismatch)
        .map(|diagnostic| diagnostic.message)
        .collect()
}

pub fn line_of(source: &str, needle: &str, nth: usize) -> u32 {
    find_position(source, needle, nth).line
}

pub fn caller_names(source: &str, position: Position) -> Vec<String> {
    list_callers_in(source, position)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

/// The type at the first identifier `name` of `path`, in a program of a module and a test that fakes its function.
pub fn type_in_module(module: &str, test: &str, name: &str) -> String {
    let provider = MemoryProvider::from_iter([("/shop.src", module), (PATH, test)]);
    let workspace = load(Dialect::GreyScript, &provider, &[PATH]);
    let analyzer = Analyzer::new(&workspace);
    let analysis = analyzer.analysis(&uri(PATH)).expect("analyzed");
    let file = workspace.file(&uri("/shop.src")).expect("a file");
    let document = analysis.document(file).expect("a part of the program");
    let ast = file.parse(workspace.db()).ast().expect("a syntax tree");
    let (node, _) = ast
        .nodes()
        .iter()
        .find(|&(node, data)| {
            matches!(data.kind, NodeKind::Identifier(_)) && ast.name(node) == Some(name)
        })
        .expect("an identifier");

    analysis
        .display(analysis.node_type(document, node).expect("a type"))
        .to_string()
}
