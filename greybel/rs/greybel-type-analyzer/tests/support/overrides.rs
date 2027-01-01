use greybel_core::{Position, Range};
use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{Analyzer, CallHierarchyItem, Dialect, MemberLink, TypeHierarchyItem};

use super::call_hierarchy::summary;
use super::import_references::{ImportProject, apply, places};
use super::type_scope::load_files;
use super::uri;
use super::workspace::load;

pub const ANIMALS: &str = "class Animal
\tconstructor(name)
\t\tself.name = name
\tend function

\t|sound()
\t\treturn \"...\"
\tend function

\tannounce()
\t\treturn self.name + \" says \" + self.so|und
\tend function
end class

class Dog extends Animal
\t|sound()
\t\treturn \"woof\"
\tend function
end class

print Dog.create(\"Rex\").announce
print Animal.create(\"Thing\").announce";

pub const MAP_ANIMALS: &str = "Animal = {}
Animal.|sound = function
  return \"...\"
end function
Animal.announce = function
  return self.sound
end function
Dog = new Animal
Dog.|sound = function
  return \"woof\"
end function
print Dog.announce";

pub const SUPER_CALL: &str = "class Animal
  |sound()
    return \"...\"
  end function
end class
class Dog extends Animal
  |sound()
    return super.sound + \" woof\"
  end function
end class
print Dog.create.sound";

pub const CHAIN: &str = "class Base
  label()
    return \"base\"
  end function
  show()
    return self.label
  end function
end class
class Middle extends Base
  |label()
    return \"middle\"
  end function
end class
class Leaf extends Middle
  label()
    return \"leaf\"
  end function
end class
class Gap extends Base
end class
class Deep extends Gap
  |label()
    return \"deep\"
  end function
end class
print Leaf.create.show
print Deep.create.show";

pub const SIBLINGS: &str = "class Animal
  sound()
    return \"...\"
  end function
  announce()
    return self.so|und
  end function
end class
class Dog extends Animal
  |sound()
    return \"woof\"
  end function
end class
class Cat extends Animal
  sound()
    return \"meow\"
  end function
end class
print Dog.create.announce
print Dog.create.so|und";

pub const SEPARATE_CLASSES: &str = "class Animal
  name = \"\"
end class
class Dog extends Animal
  |sound()
    return \"woof\"
  end function
end class
class Cat extends Animal
  sound()
    return \"meow\"
  end function
end class
class Bell
  sound()
    return \"ding\"
  end function
end class
print Dog.create.sound
print Cat.create.sound
print Bell.create.sound";

/// Three files, two of them never opened directly: `/lib/animal.src` (0: the class, 1: its method),
/// `/lib/dog.src` (2: the class, 3: its use of `Animal`, 4: the override), `/main.src` (5: the class,
/// 6: a call through it, at the inherited method, with no further override).
pub const CLASS_CHAIN_FILES: [(&str, &str); 3] = [
    (
        "/lib/animal.src",
        "export class |Animal\n  constructor(name)\n    self.name = name\n  end function\n\n  |sound()\n    return \"...\"\n  end function\nend class",
    ),
    (
        "/lib/dog.src",
        "#import {Animal} from \"animal.src\"\nexport class |Dog extends |Animal\n  |sound()\n    return \"woof\"\n  end function\nend class",
    ),
    (
        "/main.src",
        "#import {Animal} from \"lib/animal.src\"\n#import {Dog} from \"lib/dog.src\"\nclass |Puppy extends Dog\nend class\nprint Puppy.create.so|und",
    ),
];

/// Two files, the first never opened directly: `/lib/shape.src` (0: the declared type), `/main.src`
/// (1: the declared type that `@extends` it, 2: that use of `Shape`).
pub const TYPE_CHAIN_FILES: [(&str, &str); 2] = [
    (
        "/lib/shape.src",
        "// @vtype |Shape\n// @property {number} sides",
    ),
    (
        "/main.src",
        "#include \"lib/shape.src\"\n// @vtype |Square\n// @extends |Shape\n// @property {number} side\n\n// @define {Square}\nbox = {}\nprint box.side",
    ),
];

/// Two files, the first never opened directly: `/lib/shape.src` (0: the declared member `area`, on `Shape`,
/// never implemented there). `/main.src`: `Square` (1: its own `area`, a direct implementor) and `BigSquare`
/// (2: its own `area`, which extends `Square` rather than `Shape` directly, so an indirect descendant of
/// `Shape`); `Circle` (3: `@extends Shape`, implementing nothing); a function taking a `{Shape}` parameter
/// (4: a use of `area` through it).
/// `@type`, not `@vtype`: only a non-virtual declared type has its same-named `{}` literal reuse the
/// declaration's own map (`custom_type_at`'s `!virtual_type` check), the way `shiv`'s `Fs` does.
pub const DECLARED_MEMBER_CHAIN_FILES: [(&str, &str); 2] = [
    (
        "/lib/shape.src",
        "// @type Shape\n// @function |area\n//   @returns {number}\nShape = {}",
    ),
    (
        "/main.src",
        "#include \"lib/shape.src\"\n\
         // @type Square\n\
         // @extends Shape\n\
         Square = {}\n\
         Square.|area = function\n\
         \treturn 1\n\
         end function\n\
         \n\
         // @type BigSquare\n\
         // @extends Square\n\
         BigSquare = {}\n\
         BigSquare.|area = function\n\
         \treturn 4\n\
         end function\n\
         \n\
         // @type Circle\n\
         // @extends Shape\n\
         Circle = {}\n\
         \n\
         // @param {Shape} item\n\
         useShape = function(item)\n\
         \treturn item.|area\n\
         end function",
    ),
];

/// The class extends form of a direct subtype, a common parent name imported under that same name, a transitive
/// chain (`DeepCtx` is an indirect descendant of `Ctx` through `CommandCtx`), and a file that only reads `Ctx` as
/// an ordinary value — the narrowing for `subtypes` must not mistake that for an extends position.
/// `/lib/ctx.src` (0: `Ctx`), `/lib/command_ctx.src` (1: `CommandCtx`), `/lib/deep_ctx.src` (2: `DeepCtx`).
pub const EXTENDS_COMMON_NAME_FILES: [(&str, &str); 5] = [
    ("/lib/ctx.src", "export class |Ctx\nend class"),
    (
        "/lib/noise_ctx.src",
        "#import {Ctx} from \"ctx.src\"\nprint Ctx",
    ),
    (
        "/lib/command_ctx.src",
        "#import {Ctx} from \"ctx.src\"\nexport class |CommandCtx extends Ctx\nend class",
    ),
    (
        "/lib/deep_ctx.src",
        "#import {CommandCtx} from \"command_ctx.src\"\nclass |DeepCtx extends CommandCtx\nend class",
    ),
    (
        "/main.src",
        "#import {Ctx} from \"lib/ctx.src\"\n#import {CommandCtx} from \"lib/command_ctx.src\"\n#import {DeepCtx} from \"lib/deep_ctx.src\"\nprint Ctx\nprint CommandCtx\nprint DeepCtx",
    ),
];

/// The `type ... extends` statement form of a direct subtype, on a declared type (`@vtype`) base reached only
/// through `#include`, with a transitive chain (`BigSquare` extends `Square` extends `Shape`).
/// `/lib/shape.src` (0: `Shape`), `/main.src` (1: `Square`, 2: `BigSquare`).
pub const EXTENDS_TYPE_STATEMENT_FILES: [(&str, &str); 2] = [
    (
        "/lib/shape.src",
        "// @vtype |Shape\n// @property {number} sides",
    ),
    (
        "/main.src",
        "#include \"lib/shape.src\"\ntype |Square extends Shape\n  side: number\nend type\ntype |BigSquare extends Square\n  area: number\nend type",
    ),
];

/// A `new Base` instance with no `@extends`, `extends` statement or class extends anywhere: whether the current
/// code counts a bare `new` as a subtype on its own. `/lib/base.src` (0: `Base`), `/main.src` (1: the instance).
pub const EXTENDS_NEW_ONLY_FILES: [(&str, &str); 2] = [
    ("/lib/base.src", "// @vtype |Base\n// @property {number} id"),
    ("/main.src", "#include \"lib/base.src\"\n|x = new Base"),
];

pub type CallSummary = Vec<(String, Vec<(u32, u32)>)>;

pub type LinkSummary = Vec<(String, (u32, u32), Option<(String, (u32, u32))>)>;

pub type TypeHierarchySummary = Vec<(String, (u32, u32))>;

pub struct OverrideProject(ImportProject);

impl OverrideProject {
    pub fn load(source: &str) -> Self {
        let (workspace, positions) = load_files(&[("/main.src", source)]);

        Self(ImportProject {
            workspace,
            positions,
        })
    }

    /// Only `/main.src` among `files` is opened; the rest load only through imports or includes.
    pub fn load_files(files: &[(&str, &str)]) -> Self {
        let (workspace, positions) = load_files(files);

        Self(ImportProject {
            workspace,
            positions,
        })
    }

    pub fn load_at(source: &str, positions: &[(u32, u32)]) -> Self {
        let provider: MemoryProvider = [("/main.src", source)].into_iter().collect();
        let workspace = load(Dialect::Greybel, &provider, &["/main.src"]);

        Self(ImportProject {
            workspace,
            positions: positions
                .iter()
                .map(|&(line, character)| ("/main.src".to_owned(), Position::new(line, character)))
                .collect(),
        })
    }

    pub fn possible_references(&self, index: usize) -> Vec<(u32, u32)> {
        let (path, position) = self.0.at(index);

        Self::extract_positions(places(
            self.analyzer().possible_references(&uri(path), position),
        ))
    }

    pub fn references(&self, index: usize) -> Vec<(u32, u32)> {
        Self::extract_positions(self.0.references(index))
    }

    pub fn rename(&self, index: usize, name: &str) -> Vec<(u32, u32)> {
        self.0
            .rename(index, name)
            .into_iter()
            .map(|(_, line, character, text)| {
                assert_eq!(text, name);

                (line, character)
            })
            .collect()
    }

    pub fn prepare_rename(&self, index: usize) -> Option<Range> {
        let (path, position) = self.0.at(index);

        self.analyzer().prepare_rename(&uri(path), position)
    }

    pub fn rename_source(&self, index: usize, source: &str, name: &str) -> String {
        let (path, position) = self.0.at(index);
        let edit = self
            .analyzer()
            .rename(&uri(path), position, name)
            .expect("renameable");
        let mut files = apply(&[(path.to_owned(), source.to_owned())], &edit);

        files.remove(0).1
    }

    pub fn definition(&self, index: usize) -> Vec<(u32, u32)> {
        let (path, position) = self.0.at(index);

        Self::extract_positions(places(
            Analyzer::new(&self.0.workspace).definition(&uri(path), position),
        ))
    }

    pub fn group_members(&self, index: usize) -> LinkSummary {
        let (path, position) = self.0.at(index);

        Analyzer::new(&self.0.workspace)
            .group_members(&uri(path), position)
            .into_iter()
            .map(|definition| {
                let start = definition.location.range.start;
                let link = match definition.link {
                    MemberLink::Override => None,
                    MemberLink::TypeDeclaration { name } => {
                        Some((name, (start.line, start.character)))
                    }
                    MemberLink::Use { text, location } => Some((
                        text,
                        (location.range.start.line, location.range.start.character),
                    )),
                };

                (definition.name, (start.line, start.character), link)
            })
            .collect()
    }

    pub fn builtin_uses(&self, index: usize) -> Vec<(String, (u32, u32), Vec<String>)> {
        let (path, position) = self.0.at(index);

        self.analyzer()
            .builtin_uses(&uri(path), position)
            .into_iter()
            .map(|builtin| {
                let start = builtin.location.range.start;

                (
                    builtin.text,
                    (start.line, start.character),
                    builtin.type_names,
                )
            })
            .collect()
    }

    pub fn prepare_call_hierarchy(&self, index: usize) -> Vec<CallHierarchyItem> {
        let (path, position) = self.0.at(index);

        Analyzer::new(&self.0.workspace).prepare_call_hierarchy(&uri(path), position)
    }

    pub fn incoming_calls(&self, item: &CallHierarchyItem) -> CallSummary {
        summary(self.analyzer().incoming_calls(&item.uri, Self::start(item)))
    }

    pub fn outgoing_calls(&self, position: Position) -> CallSummary {
        summary(self.analyzer().outgoing_calls(&uri("/main.src"), position))
    }

    pub fn implementations(&self, index: usize) -> Vec<(u32, u32)> {
        let (path, position) = self.0.at(index);

        Self::extract_positions(places(
            self.analyzer().implementations(&uri(path), position),
        ))
    }

    pub fn prepare_type_hierarchy(&self, index: usize) -> Vec<TypeHierarchyItem> {
        let (path, position) = self.0.at(index);

        self.analyzer().prepare_type_hierarchy(&uri(path), position)
    }

    pub fn supertypes(&self, item: &TypeHierarchyItem) -> TypeHierarchySummary {
        Self::hierarchy_summary(
            self.analyzer()
                .supertypes(&item.uri, Self::type_start(item)),
        )
    }

    pub fn subtypes(&self, item: &TypeHierarchyItem) -> TypeHierarchySummary {
        Self::hierarchy_summary(self.analyzer().subtypes(&item.uri, Self::type_start(item)))
    }

    fn hierarchy_summary(items: Vec<TypeHierarchyItem>) -> TypeHierarchySummary {
        let mut items: TypeHierarchySummary = items
            .into_iter()
            .map(|item| {
                let start = item.selection_range.start;

                (item.name, (start.line, start.character))
            })
            .collect();

        items.sort();

        items
    }

    fn type_start(item: &TypeHierarchyItem) -> Position {
        item.selection_range.start
    }

    fn analyzer(&self) -> Analyzer<'_> {
        Analyzer::new(&self.0.workspace)
    }

    fn start(item: &CallHierarchyItem) -> Position {
        item.selection_range.start
    }

    fn extract_positions(places: Vec<(String, u32, u32)>) -> Vec<(u32, u32)> {
        places
            .into_iter()
            .map(|(_, line, character)| (line, character))
            .collect()
    }
}
