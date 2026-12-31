use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{Analyzer, Database, Diagnostic, DiagnosticKind, Severity, Workspace};

use super::{PATH, uri};

pub fn diagnostics(
    workspace: &Workspace<Database>,
    kinds: &[DiagnosticKind],
) -> Vec<(DiagnosticKind, u32, String)> {
    Analyzer::new(workspace)
        .diagnostics(&uri(PATH))
        .into_iter()
        .filter(|diagnostic| kinds.contains(&diagnostic.kind))
        .map(|diagnostic| {
            (
                diagnostic.kind,
                diagnostic.range.start.line,
                diagnostic.message,
            )
        })
        .collect()
}

pub fn messages_of_kind(
    workspace: &Workspace<Database>,
    kind: DiagnosticKind,
) -> Vec<(u32, String)> {
    diagnostics(workspace, &[kind])
        .into_iter()
        .map(|(_, line, message)| (line, message))
        .collect()
}

pub fn to_owned_messages(messages: &[(u32, &str)]) -> Vec<(u32, String)> {
    messages
        .iter()
        .map(|&(line, message)| (line, message.to_owned()))
        .collect()
}

pub fn severities(workspace: &Workspace<Database>) -> Vec<(DiagnosticKind, Severity)> {
    Analyzer::new(workspace)
        .diagnostics(&uri(PATH))
        .into_iter()
        .map(|diagnostic| (diagnostic.kind, diagnostic.severity))
        .collect()
}

pub fn with_missing_files() -> MemoryProvider {
    MemoryProvider::from_iter([(
        PATH,
        "#include \"lib.src\"\nimport_code(\"/other.src\")\nx = 1",
    )])
}

pub const MODULE_SCOPE_MAIN: &str = "#import lib from \"lib.src\"\nlabel = 1\nf = function\n  g = function\n    h = function\n      return label\n    end function\n    return h\n  end function\n  return g\nend function\nlib.create";

pub const MODULE_SCOPE_LIBRARY: &str = "#import shared from \"shared.src\"\n#include \"parts.src\"\nconst LIMIT = 3\nlabel = \"module\"\ncreate = function\n  progress = function(step)\n    print(label + shared + LIMIT + step)\n    render = function\n      print(label + shared)\n    end function\n    render\n  end function\n  progress(1)\n  print(label)\nend function\nmodule.exports = { \"create\": @create }";

pub const MODULE_SCOPE_PARTS: &str = "part_label = \"part\"\ndescribe = function\n  inner = function\n    return part_label\n  end function\n  return @inner\nend function";

pub const MODULE_SCOPE_DEPENDENCY: &str = "module.exports = \"shared\"";

pub const COUNTER: &str = "make_counter = function\n  count = 0\n  step = function\n    inner = function\n      return count\n    end function\n    return @inner\n  end function\n  return @step\nend function\nmake_counter";

pub fn module_reads(
    workspace: &Workspace<Database>,
    path: &str,
) -> Vec<(DiagnosticKind, Severity, u32, String)> {
    Analyzer::new(workspace)
        .diagnostics(&uri(path))
        .into_iter()
        .filter(|diagnostic| {
            matches!(
                diagnostic.kind,
                DiagnosticKind::ModuleTopLevelRead | DiagnosticKind::ModuleGlobalRead
            )
        })
        .map(|diagnostic| {
            (
                diagnostic.kind,
                diagnostic.severity,
                diagnostic.range.start.line,
                diagnostic.message,
            )
        })
        .collect()
}

pub fn with_module_scope() -> MemoryProvider {
    MemoryProvider::from_iter([
        ("/main.src", MODULE_SCOPE_MAIN),
        ("/lib.src", MODULE_SCOPE_LIBRARY),
        ("/shared.src", MODULE_SCOPE_DEPENDENCY),
        ("/parts.src", MODULE_SCOPE_PARTS),
        ("/counter.src", COUNTER),
    ])
}

pub const EXPORT_ENTRY: &str =
    "export result = function()\n\treturn 42\nend function\nprint(result)";

pub const EXPORT_MAIN: &str =
    "#import lib from \"lib.src\"\n#include \"part.src\"\nprint(lib.result)";

pub const EXPORT_LIBRARY: &str =
    "#include \"lib_part.src\"\nexport result = 42\nexport class Item\nend class";

pub const EXPORT_LIBRARY_PART: &str = "export size = 1";

pub const EXPORT_PART: &str = "x = 1\nexport class Part\nend class";

pub fn with_exports() -> MemoryProvider {
    MemoryProvider::from_iter([
        ("/entry.src", EXPORT_ENTRY),
        ("/main.src", EXPORT_MAIN),
        ("/lib.src", EXPORT_LIBRARY),
        ("/lib_part.src", EXPORT_LIBRARY_PART),
        ("/part.src", EXPORT_PART),
    ])
}

pub fn export_reports(diagnostics: Vec<Diagnostic>) -> Vec<(Severity, u32, u32, u32, String)> {
    diagnostics
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::ExportOutsideModule)
        .map(|diagnostic| {
            (
                diagnostic.severity,
                diagnostic.range.start.line,
                diagnostic.range.start.character,
                diagnostic.range.end.character,
                diagnostic.message,
            )
        })
        .collect()
}

pub const IDLE_NAMES: &str = "f = function(unused)\n  local = 1\nend function";

pub const TEMPLATE_BOUNDS: &str = r#"// @template T extends string
        // @param {T} value
        // @returns {T}
        echo = function(value)
          return value
        end function
        a = echo("x")
        b = echo(1)
        // @template T extends list
        // @param {T} items
        first = function(items)
          return items[0]
        end function
        c = first([1])
        d = first({})"#;
