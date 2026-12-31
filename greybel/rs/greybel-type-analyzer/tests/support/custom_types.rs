use greybel_core::Position;
use greybel_type_analyzer::{Database, Dialect, Workspace};

use super::{parse_markers, with_document};

pub fn with_greeter() -> (Workspace<Database>, Vec<Position>) {
    let (source, positions) = parse_markers(
        r#"// @vtype Greeter
        // @function greet
        //   @param {string} name - who to greet
        //   @returns {string}
        //   @description Says hello.
        // @property {number} count

        // @define {Greeter}
        g = {}
        msg = g.greet("world")
        g.|greet(|"#,
    );

    (with_document(Dialect::MiniScript, &source), positions)
}

pub fn with_custom_type_instance() -> (Workspace<Database>, Vec<Position>) {
    let (source, at) = parse_markers(
        "// @type Bar
        // @property {string} virtualMoo
        Bar = {}
        Bar.moo = \"\"
        // @return {number}
        Bar.test = function(functionName)
          return 1
        end function
        // @type Foo
        Foo = new Bar
        // @return {Foo}
        Foo.New = function(message)
          result = new Foo
          return result
        end function
        test = Foo.New
        abc = test.test
        test.|",
    );

    (with_document(Dialect::Greybel, &source), at)
}
