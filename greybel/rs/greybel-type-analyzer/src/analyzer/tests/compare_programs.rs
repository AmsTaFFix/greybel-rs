mod canonical_names;

use std::fmt::Write;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use greybel_core::{NodeId, NodeKind};
use greybel_documents::ImportKind;
use greybel_documents_memory_provider::MemoryProvider;
use rustc_hash::{FxHashMap, FxHashSet};

use self::canonical_names::CanonicalNames;
use super::*;
use crate::database::UncachedAnalysisSource;
use crate::program::{Program, RootKind};

/// What an analysis says about one file, without the ids that differ between two analyses.
struct FileFacts {
    shown_types: Vec<Option<u64>>,
    /// A node and the name of a variable or member that it refers to.
    links: FxHashSet<(NodeId, u64)>,
    diagnostics: Vec<String>,
}

impl FileFacts {
    fn collect(analysis: &Analysis, db: &Database) -> Vec<Self> {
        let names = CanonicalNames::new(analysis, db);
        let mut displays = FxHashMap::default();
        let mut facts: Vec<Self> = (0..)
            .zip(analysis.documents())
            .map(|(document, file)| Self {
                shown_types: file
                    .parse(db)
                    .ast()
                    .expect("analyzed files have a syntax tree")
                    .nodes()
                    .iter()
                    .map(|(node, _)| {
                        let ty = analysis.node_type(document, node)?;

                        Some(*displays.entry(ty).or_insert_with(|| {
                            CanonicalNames::hash(analysis.display(ty).to_string())
                        }))
                    })
                    .collect(),
                links: FxHashSet::default(),
                diagnostics: analysis
                    .diagnostics(document)
                    .iter()
                    .map(|diagnostic| {
                        format!(
                            "{}:{} {:?} {}",
                            diagnostic.range.start.line + 1,
                            diagnostic.range.start.character + 1,
                            diagnostic.kind,
                            diagnostic.message
                        )
                    })
                    .collect(),
            })
            .collect();

        for (site, slots) in analysis.references().entries() {
            facts[site.document as usize]
                .links
                .extend(slots.iter().map(|&slot| (site.node, names.slot(slot))));
        }

        facts
    }
}

#[derive(Default)]
struct Comparison {
    nodes: usize,
    type_differences: usize,
    links: usize,
    missing_links: usize,
    extra_links: usize,
    diagnostics: usize,
    missing_diagnostics: usize,
    extra_diagnostics: usize,
    full_time: Duration,
    time: Duration,
    examples: Vec<String>,
}

impl Comparison {
    const MAX_EXAMPLES: usize = 400;

    fn add_example(&mut self, text: impl FnOnce() -> String) {
        if self.examples.len() < Self::MAX_EXAMPLES {
            self.examples.push(text());
        }
    }

    fn compare(&mut self, db: &Database, root: SourceFile, full: &Analysis, other: &Analysis) {
        let (full_facts, other_facts) =
            (FileFacts::collect(full, db), FileFacts::collect(other, db));
        let root = root.uri(db).path();

        for ((&file, full_facts), document) in full.documents().iter().zip(&full_facts).zip(0..) {
            let other_document = other.document(file).expect("the same files");
            let other_facts = &other_facts[other_document as usize];
            let path = file.uri(db).path();
            let ast = file
                .parse(db)
                .ast()
                .expect("analyzed files have a syntax tree");
            let place = |node: NodeId| {
                let span = ast.span(node);
                let text = ast.text(node).unwrap_or_default().lines().next();

                format!(
                    "{path}:{} `{:.60}` in {root}",
                    ast.lines().line(span.start) + 1,
                    text.unwrap_or_default()
                )
            };

            self.nodes += full_facts.shown_types.len();
            self.links += full_facts.links.len();
            self.diagnostics += full_facts.diagnostics.len();

            for ((node, _), (left, right)) in ast
                .nodes()
                .iter()
                .zip(full_facts.shown_types.iter().zip(&other_facts.shown_types))
            {
                if left == right {
                    continue;
                }

                self.type_differences += 1;

                let show = |analysis: &Analysis, document| {
                    analysis
                        .node_type(document, node)
                        .map_or_else(String::new, |ty| analysis.display(ty).to_string())
                };

                if matches!(ast.kind(node), NodeKind::Identifier(_)) {
                    self.add_example(|| {
                        format!(
                            "type {}: {:.150} => {:.150}",
                            place(node),
                            show(full, document),
                            show(other, other_document)
                        )
                    });
                }
            }

            for &(node, _) in full_facts.links.difference(&other_facts.links) {
                self.missing_links += 1;
                self.add_example(|| format!("missing link {}", place(node)));
            }

            self.extra_links += other_facts.links.difference(&full_facts.links).count();

            for diagnostic in &full_facts.diagnostics {
                if !other_facts.diagnostics.contains(diagnostic) {
                    self.missing_diagnostics += 1;
                    self.add_example(|| format!("missing {path}:{diagnostic} in {root}"));
                }
            }

            for diagnostic in &other_facts.diagnostics {
                if !full_facts.diagnostics.contains(diagnostic) {
                    self.extra_diagnostics += 1;
                    self.add_example(|| format!("extra {path}:{diagnostic} in {root}"));
                }
            }
        }
    }

    fn summary(&self) -> String {
        format!(
            "full {:.1?}, as served {:.1?}\nnodes {}, other types {}\nlinks {}, missing {}, extra {}\ndiagnostics {}, missing {}, extra {}",
            self.full_time,
            self.time,
            self.nodes,
            self.type_differences,
            self.links,
            self.missing_links,
            self.extra_links,
            self.diagnostics,
            self.missing_diagnostics,
            self.extra_diagnostics
        )
    }
}

fn add_files(provider: &mut MemoryProvider, root: &Path, folder: &Path, uris: &mut Vec<Uri>) {
    let mut paths: Vec<_> = std::fs::read_dir(folder)
        .expect("a readable folder")
        .map(|entry| entry.expect("a readable entry").path())
        .collect();

    paths.sort();

    for path in paths {
        if path.is_dir() {
            add_files(provider, root, &path, uris);
        } else if let Ok(text) = std::fs::read_to_string(&path) {
            let name = path
                .strip_prefix(root)
                .expect("below the root")
                .to_string_lossy()
                .replace('\\', "/");

            provider.insert(&name, text);

            if path.extension().is_some_and(|extension| extension == "src") {
                uris.push(MemoryProvider::create_uri(&name));
            }
        }
    }
}

/// Compares the analysis that requests read with a full one, for each program of a large tree.
///
/// `GREYBEL_COMPARE_TREE` is its folder; `GREYBEL_COMPARE_PART`, such as `2/5`, takes one part of the programs, and
/// `GREYBEL_COMPARE_REPORT` is a file for the differences.
#[test]
#[ignore = "takes minutes and needs a large tree"]
fn should_agree_with_full_analyses() {
    let folder = std::env::var("GREYBEL_COMPARE_TREE").expect("GREYBEL_COMPARE_TREE is set");
    let part = std::env::var("GREYBEL_COMPARE_PART").unwrap_or_else(|_| "1/1".to_owned());
    let (part, part_count) = part.split_once('/').expect("a part such as 2/5");
    let (part, part_count): (usize, usize) = (
        part.parse().expect("a number"),
        part_count.parse().expect("a number"),
    );
    let mut provider = MemoryProvider::new();
    let mut uris = Vec::new();

    add_files(
        &mut provider,
        Path::new(&folder),
        Path::new(&folder),
        &mut uris,
    );

    let mut workspace = Workspace::with_database(
        Database::default(),
        Analyzer::document_options(Dialect::GreyScript),
    );

    workspace.db_mut().keep_syntax();
    for uri in &uris {
        workspace.load(uri, &provider).expect("loaded");
    }

    let analyzer = Analyzer::new(&workspace);
    let importers = analyzer.importers(ImportKind::runs_code);
    let roots: Vec<SourceFile> = uris
        .iter()
        .filter(|uri| !importers.contains_key(uri))
        .filter_map(|uri| workspace.file(uri))
        .skip(part - 1)
        .step_by(part_count)
        .collect();
    let comparison = Mutex::new(Comparison::default());

    analyzer.run_parallel(
        &roots,
        6,
        || false,
        |db, &root| {
            let start = Instant::now();
            let full = Program::new(db, root).analyze(db, RootKind::Program, &|| false);
            let full_time = start.elapsed();
            let start = Instant::now();
            let other = root.uncached_analysis(db);
            let time = start.elapsed();
            let (Some(full), Some(other)) = (full, other) else {
                return;
            };
            let mut comparison = comparison.lock().expect("no thread panicked");

            comparison.full_time += full_time;
            comparison.time += time;
            comparison.compare(db, root, &full, &other);
        },
    );

    let comparison = comparison.into_inner().expect("no thread panicked");
    let mut report = format!("{} programs\n{}\n", roots.len(), comparison.summary());

    println!("{report}");
    for example in &comparison.examples {
        writeln!(report, "{example}").expect("written to a string");
    }

    if let Ok(path) = std::env::var("GREYBEL_COMPARE_REPORT") {
        std::fs::write(path, report).expect("written");
    }

    assert_eq!(
        (
            comparison.missing_links,
            comparison.missing_diagnostics,
            comparison.extra_diagnostics
        ),
        (0, 0, 0)
    );
}
