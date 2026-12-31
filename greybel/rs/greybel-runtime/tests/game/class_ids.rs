use std::time::Duration;

use crate::support::editor::Exit;
use crate::support::game::run_game_test;
use crate::support::{Harness, MAIN};

const MODULE: &str = "file:///project/pets.src";
const FILES: [(&str, &str); 2] = [
    (
        MAIN,
        "#import {Dog, Box} from \"pets.src\"
class Animal
    constructor(name)
        self.name = name
    end function
end class
class Puppy extends Dog
end class
Stray = class extends Dog
end class
class Mutt extends Stray
end class
lib = {}
lib.Item = class
    count = 0
end class
a = Animal.create(\"a\")
print([a, str(a), typeof(a), a.name])
print([Dog.create(\"d\").classID, Puppy.create(\"p\").classID, Mutt.create(\"m\").classID])
print([Stray.create(\"s\").hasIndex(\"classID\"), lib.Item.create.hasIndex(\"classID\"), Box.create.hasIndex(\"classID\"), (new Dog).hasIndex(\"classID\")])
print([Dog.__classID, Stray.__classID, typeof(Dog)])",
    ),
    (
        MODULE,
        "class Animal
    constructor(name)
        self.name = name
    end function
end class
export class Dog extends Animal
    constructor(name)
        super.constructor(name)
    end function
end class
export Box = class
end class",
    ),
];

#[test]
fn should_set_the_class_id_of_instances_in_the_game() {
    let mut simulator = Harness::new(&FILES);
    let launch = simulator.launch(false, false);
    let simulator_exit = simulator.wait_with_advance(launch, Duration::from_millis(50));
    let simulator_output = (
        simulator_exit.ok(),
        simulator.terminal.print_log.borrow().join("\n"),
    );
    let mut game_output = None;
    let game_output_ref = &mut game_output;

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&FILES);
        let launch = harness.launch_in_game(port, false);
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        *game_output_ref = Some((exit.ok(), harness.terminal.print_log.borrow().join("\n")));
    });

    let expectation = (
        Some(Exit::Completion),
        [
            "[Animal, \"Animal\", \"Animal\", \"a\"]",
            "[\"Dog\", \"Puppy\", \"Mutt\"]",
            "[0, 0, 0, 0]",
            "[\"Dog\", null, \"map\"]",
        ]
        .join("\n"),
    );

    assert_eq!(
        [Some(simulator_output), game_output],
        [Some(expectation.clone()), Some(expectation)],
        "simulator, game"
    );
}

const FIELD_ORDER: [(&str, &str); 1] = [(
    MAIN,
    "class Base
    kind = \"base\"
    constructor(x)
        self.x = x
    end function
end class
class Child extends Base
    kind = \"child\"
    constructor(x)
        super.constructor(x)
    end function
end class
child = Child.create(1)
print(\"kind: \" + child.kind)
class Leaf extends Child
    kind = \"leaf\"
    constructor(x)
        super.constructor(x)
        self.seen = self.kind
    end function
end class
leaf = Leaf.create(2)
print([leaf.kind, leaf.seen, leaf.x, typeof(child), typeof(leaf)])",
)];

#[test]
fn should_assign_the_fields_of_a_subclass_after_the_base_constructor_in_the_game() {
    let mut simulator = Harness::new(&FIELD_ORDER);
    let launch = simulator.launch(false, false);
    let simulator_exit = simulator.wait_with_advance(launch, Duration::from_millis(50));
    let simulator_output = (
        simulator_exit.ok(),
        simulator.terminal.print_log.borrow().join("\n"),
    );
    let mut game_output = None;
    let game_output_ref = &mut game_output;

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&FIELD_ORDER);
        let launch = harness.launch_in_game(port, false);
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        *game_output_ref = Some((exit.ok(), harness.terminal.print_log.borrow().join("\n")));
    });

    let expectation = (
        Some(Exit::Completion),
        [
            "kind: child",
            "[\"leaf\", \"leaf\", 2, \"Child\", \"Leaf\"]",
        ]
        .join("\n"),
    );

    assert_eq!(
        [Some(simulator_output), game_output],
        [Some(expectation.clone()), Some(expectation)],
        "simulator, game"
    );
}
