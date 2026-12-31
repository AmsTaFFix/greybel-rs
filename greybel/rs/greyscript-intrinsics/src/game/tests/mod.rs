use std::collections::{HashMap, HashSet};
use std::ptr;

#[path = "support/mod.rs"]
mod support;

use greybel_interpreter::{Native, ValueType};
use support::{GREYBEL_TAG, container, find_differences, is_greybel_only, to_value_type_name};

use super::client::object::Kind;
use super::{CLASSES, PLAYER_GLOBALS, resolve_global_name};

#[test]
fn should_map_each_global_name_to_one_native() {
    let (classes, player_globals) = (CLASSES, PLAYER_GLOBALS);
    let globals: Vec<(&str, *const Native)> = classes
        .iter()
        .flat_map(|(table, overrides)| {
            table
                .iter()
                .map(move |&(key, native)| (resolve_global_name(key, overrides), native))
        })
        .chain(player_globals.iter().map(|&(name, native)| (name, native)))
        .map(|(name, native)| (name, std::ptr::from_ref::<Native>(native)))
        .collect();
    let mut native_by_name: HashMap<&str, *const Native> = HashMap::new();

    for (name, native) in globals {
        if let Some(&existing_native) = native_by_name.get(name) {
            assert!(
                ptr::eq(existing_native, native),
                "global `{name}` maps to two different natives",
            );
        }

        native_by_name.insert(name, native);
    }
}

#[test]
fn should_give_every_game_class_method_as_the_same_global() {
    let globals: HashMap<*const Native, Vec<&str>> = CLASSES
        .iter()
        .flat_map(|(table, overrides)| {
            table.iter().map(move |&(key, native)| {
                (
                    std::ptr::from_ref::<Native>(native),
                    resolve_global_name(key, overrides),
                )
            })
        })
        .fold(HashMap::new(), |mut globals, (native, name)| {
            globals.entry(native).or_default().push(name);

            globals
        });

    let missing_globals: Vec<String> = Kind::ALL
        .into_iter()
        .filter(|kind| !matches!(kind, Kind::Admin | Kind::AdminNetwork | Kind::AdminComputer))
        .flat_map(|kind| {
            kind.methods()
                .iter()
                .map(move |&(key, native)| (kind, key, native))
        })
        .filter(|&(_, key, native)| {
            let overrides = CLASSES
                .iter()
                .find(|(table, _)| table.iter().any(|&(_, other)| ptr::eq(other, native)))
                .map_or(&[][..], |(_, overrides)| overrides);

            !globals
                .get(&std::ptr::from_ref::<Native>(native))
                .is_some_and(|names| names.contains(&resolve_global_name(key, overrides)))
        })
        .map(|(kind, key, _)| format!("{}.{key}", kind.class_id()))
        .collect();

    assert_eq!(missing_globals, Vec::<String>::new());
}

#[test]
fn should_not_register_admin_class_methods_as_globals() {
    let game_natives: HashSet<*const Native> = CLASSES
        .iter()
        .flat_map(|(table, _)| table.iter().map(|&(_, native)| std::ptr::from_ref(native)))
        .collect();
    let admin_natives: HashMap<*const Native, &str> =
        [Kind::Admin, Kind::AdminNetwork, Kind::AdminComputer]
            .into_iter()
            .flat_map(|kind| {
                kind.methods()
                    .iter()
                    .map(move |&(name, native)| (std::ptr::from_ref(native), name))
            })
            .collect();
    let globals = CLASSES
        .iter()
        .flat_map(|(table, _)| table.iter().map(|&(_, native)| native))
        .chain(crate::API.globals().iter().map(|&(_, native)| native))
        .chain(PLAYER_GLOBALS.iter().map(|&(_, native)| native));

    for native in globals {
        let pointer = std::ptr::from_ref(native);

        if let Some(name) = admin_natives.get(&pointer) {
            assert!(
                game_natives.contains(&pointer),
                "admin method {name} is registered as a global"
            );
        }
    }
}

#[test]
fn should_describe_every_class_method_in_the_api_reference() {
    let mut problems = Vec::new();

    for kind in Kind::ALL {
        let Some(signature) = container().signature_by_class_id(kind.class_id()) else {
            problems.push(format!(
                "{}: no signature with this classID",
                kind.class_id()
            ));
            continue;
        };
        let owner = signature.type_name();
        let definitions = signature.definitions();

        for &(name, native) in kind.methods() {
            problems.extend(find_differences(
                owner,
                name,
                native,
                definitions.get(name),
                false,
            ));
        }

        for (name, definition) in definitions {
            let is_registered = kind.methods().iter().any(|&(key, _)| key == name);

            if definition.is_function() && !is_registered {
                problems.push(format!("{owner}.{name}: not registered"));
            }

            if definition.has_tag(GREYBEL_TAG) != is_greybel_only(kind) {
                problems.push(format!("{owner}.{name}: `{GREYBEL_TAG}` tag is wrong"));
            }
        }
    }

    assert_eq!(problems, Vec::<String>::new());
}

#[test]
fn should_give_every_api_class_id_to_a_game_class() {
    let class_ids: Vec<&str> = Kind::ALL.into_iter().map(Kind::class_id).collect();
    let unknown: Vec<&str> = container()
        .signatures()
        .filter_map(|signature| signature.class_id())
        .filter(|class_id| !class_ids.contains(class_id))
        .collect();

    assert_eq!(unknown, Vec::<&str>::new());
}

#[test]
fn should_describe_every_global_in_the_api_reference() {
    let general = container()
        .signature("general")
        .expect("the general signature")
        .definitions();
    let mut problems = Vec::new();

    for (table, overrides) in CLASSES {
        for &(key, native) in *table {
            let name = resolve_global_name(key, overrides);

            problems.extend(find_differences(
                "general",
                name,
                native,
                general.get(name),
                true,
            ));
        }
    }

    for &(name, native) in crate::API.globals().iter().chain(PLAYER_GLOBALS) {
        problems.extend(find_differences(
            "general",
            name,
            native,
            general.get(name),
            true,
        ));
    }

    assert_eq!(problems, Vec::<String>::new());
}

#[test]
fn should_describe_every_value_intrinsic_in_the_api_reference() {
    let mut problems = Vec::new();

    for kind in ValueType::ALL {
        let owner = to_value_type_name(kind);
        let Some(signature) = container().signature(owner) else {
            if !crate::API.intrinsics(kind).is_empty() {
                problems.push(format!("{owner}: no signature"));
            }

            continue;
        };

        for &(name, native) in crate::API.intrinsics(kind) {
            problems.extend(find_differences(
                owner,
                name,
                native,
                signature.definitions().get(name),
                false,
            ));
        }
    }

    assert_eq!(problems, Vec::<String>::new());
}
