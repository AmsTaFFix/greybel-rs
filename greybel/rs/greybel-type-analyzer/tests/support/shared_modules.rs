use greybel_core::Position;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{
    AnalysisSource, Analyzer, Database, Dialect, SharedModules, Workspace,
};

use super::uri;
use super::workspace::load;

pub const STORE: &str = "/store.src";

const STORE_SOURCE: &str = "Store = {\"rows\": [], \"label\": null, \"read\": null}
Store.New = function(name)
  store = new Store
  store.name = name
  return store
end function
Store.add = function(row)
  self.rows.push(row)
  return self.rows[0]
end function
Store.load = function()
  reader = @self.read
  return reader(self)
end function
Store.title = function(store)
  if Store.label == null then return \"none\"
  return Store.label.missing
end function
Store.sum = function(values)
  total = 0
  for value in values
    total = total + value.size
  end for
  return total
end function
Store.show = function()
  print shown
end function
module.exports = Store
";

const TOOL: &str = "#import Store from \"./store.src\"
Tool = {}
Tool.open = function(name)
  Tool.last = Store.New(name)
  first = Tool.last.add({\"size\": 1})
  return Tool.last.load
end function
Tool.count = function()
  return Store.sum([{\"size\": 1}, {\"size\": 2}])
end function
module.exports = Tool
";

/// Each changes other things of the modules, and runs both: types can come from calls in any shared module.
pub const PROGRAMS: [(&str, &str); 6] = [
    (
        "/plain.src",
        "#import Tool from \"./tool.src\"\nopened = Tool.open(\"a\")\ncount = Tool.count\n",
    ),
    (
        "/fake.src",
        "#import Tool from \"./tool.src\"\n#import Store from \"./store.src\"\nStore.read = function(store)\n  store.fake = 1\n  return {\"ok\": store.name}\nend function\nopened = Tool.open(\"a\")\nprint opened.ok\n",
    ),
    (
        "/replace.src",
        "#import Tool from \"./tool.src\"\n#import Store from \"./store.src\"\nStore.New = function(name)\n  return {\"add\": null, \"load\": name.len}\nend function\nopened = Tool.open(\"a\")\n",
    ),
    (
        "/global.src",
        "#import Store from \"./store.src\"\n#import Tool from \"./tool.src\"\nshown = [1]\ntotal = \"text\"\nStore.label = {\"missing\": 2}\ntitle = Store.title(Store.New(\"b\"))\nStore.show\n",
    ),
    (
        "/calls.src",
        "#import Store from \"./store.src\"\n#import Tool from \"./tool.src\"\nsizes = Store.sum([{\"size\": \"a\"}])\nothers = Store.sum([{\"size\": 1, \"other\": 2}])\nrow = Store.New(1).add({\"key\": 1})\n",
    ),
    (
        "/class.src",
        "#import Store from \"./store.src\"\nclass Child extends Store\nend class\nchild = new Child\nadded = child.add(1)\n",
    ),
];

pub fn create_programs() -> Workspace<Database> {
    create_with(STORE_SOURCE, &PROGRAMS)
}

pub fn create_with(store: &str, programs: &[(&str, &str)]) -> Workspace<Database> {
    let mut provider = MemoryProvider::from_iter([(STORE, store), ("/tool.src", TOOL)]);

    for &(path, source) in programs {
        provider.insert(path, source);
    }

    let paths: Vec<&str> = programs.iter().map(|&(path, _)| path).collect();

    load(Dialect::Greybel, &provider, &paths)
}

pub fn share(workspace: &mut Workspace<Database>) {
    assert!(SharedModules::update(workspace, || false));
}

pub fn shared_paths(workspace: &Workspace<Database>) -> Vec<String> {
    let db = workspace.db();

    SharedModules::files(db)
        .iter()
        .map(|file| file.uri(db).path().to_owned())
        .collect()
}

/// Whether the analysis of the program continues from the one of the shared modules.
pub fn is_layered(workspace: &Workspace<Database>, path: &str) -> bool {
    let db = workspace.db();
    let file = workspace.file(&uri(path)).expect("loaded");
    let analysis = file.type_analysis(db).expect("analyzed");

    analysis.documents().first() != Some(&file)
}

/// The diagnostics of each file, and a hover at each of its characters, whatever the order of the members of maps.
pub fn describe(workspace: &Workspace<Database>) -> Vec<String> {
    let analyzer = Analyzer::new(workspace);
    let mut lines = Vec::new();

    for path in [STORE, "/tool.src"]
        .into_iter()
        .chain(PROGRAMS.iter().map(|&(path, _)| path))
    {
        let Some(file) = workspace.file(&uri(path)) else {
            continue;
        };

        for diagnostic in analyzer.all_diagnostics(&uri(path)) {
            lines.push(format!(
                "{path} {:?} {}",
                diagnostic.range, diagnostic.message
            ));
        }

        let text = file.text(workspace.db()).as_deref().expect("loaded");

        for (line, text) in (1..).zip(text.lines()) {
            for (column, _) in (1..).zip(text.chars()) {
                if let Some(hover) = analyzer.hover(&uri(path), Position::new(line, column)) {
                    let mut parts: Vec<&str> = hover
                        .text
                        .lines()
                        .map(|line| line.trim_end_matches(','))
                        .collect();

                    parts.sort_unstable();
                    lines.push(format!("{path} {line}:{column} {}", parts.join("\n")));
                }
            }
        }
    }

    lines
}
