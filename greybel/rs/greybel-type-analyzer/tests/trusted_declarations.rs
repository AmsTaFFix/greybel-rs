use crate::support::greyscript_globals;
use crate::support::trusted_declarations::{
    DECLARED_PRICE, NULL_FAKE, TYPES, caller_names, implicit_types, line_of, possible_lines,
    property_after_assignment, reference_lines, rejected_arguments, shop_global, shop_source,
    type_in_module,
};
use crate::support::workspace::find_position;

#[test]
fn should_give_a_call_the_declared_result_when_another_function_takes_the_place() {
    assert_eq!(shop_global(DECLARED_PRICE, NULL_FAKE, "bought"), "Price");
}

#[test]
fn should_give_a_call_in_a_module_the_declared_result_when_a_test_replaces_the_function() {
    let module = format!(
        "{TYPES}
Shop = {{}}
{DECLARED_PRICE}
Shop.price = function(item, count)
  return {{\"amount\": count, \"currency\": \"eur\"}}
end function
Shop.buy = function
  paid = Shop.price(\"tea\", 1)
  return paid
end function"
    );
    let test = "import_code(\"/shop.src\")
Shop.price = function(item, count)
  return null
end function
Shop.buy";

    assert_eq!(type_in_module(&module, test, "paid"), "Price");
}

#[test]
fn should_give_the_parameters_of_a_function_literal_the_declared_types() {
    assert_eq!(shop_global(DECLARED_PRICE, NULL_FAKE, "seen"), "string");
}

#[test]
fn should_add_the_declared_type_to_that_of_a_default_value() {
    let fake = "Shop.price = function(item = null, count = 1)
  globals.seen = item
  return null
end function";

    assert_eq!(shop_global(DECLARED_PRICE, fake, "seen"), "null or string");
}

#[test]
fn should_give_the_parameters_of_a_named_function_the_declared_types() {
    let fake = "fakePrice = function(item, count)
  return null
end function
Shop.price = @fakePrice";

    assert_eq!(
        shop_global(DECLARED_PRICE, fake, "fakePrice"),
        "function(item: string, count: number): null"
    );
}

#[test]
fn should_take_no_contract_from_a_list_of_replaced_functions() {
    let fake = "Clock = {}
// @param {number} seconds
// @returns {number}
Clock.wait = function(seconds)
  return seconds
end function
Clock.skip = function(seconds)
  globals.skipped = seconds
  return null
end function
saved = [@Shop.price, @Clock.wait, @Clock.skip]
Shop.price = @saved[0]
Clock.wait = @saved[1]
Clock.skip = @saved[2]";

    assert_eq!(shop_global(DECLARED_PRICE, fake, "skipped"), "any");
}

#[test]
fn should_report_no_implicit_any_for_a_parameter_with_the_declared_type() {
    assert_eq!(
        implicit_types(DECLARED_PRICE, NULL_FAKE),
        Vec::<String>::new()
    );
    assert_eq!(
        implicit_types("// @returns {Price}", NULL_FAKE),
        [
            "The type of \"item\" is implicitly any.",
            "The type of \"count\" is implicitly any.",
            "The type of \"item\" is implicitly any.",
            "The type of \"count\" is implicitly any."
        ]
    );
}

#[test]
fn should_give_self_of_a_named_function_the_type_of_the_member_owner() {
    let fake = "Shop.sign = \"Tea shop\"
fakePrice = function(item, count)
  globals.sign = self.sign
  return null
end function
Shop.price = @fakePrice";

    assert_eq!(shop_global(DECLARED_PRICE, fake, "sign"), "string");
}

#[test]
fn should_keep_a_member_that_the_declared_type_lacks() {
    let source = shop_source(
        DECLARED_PRICE,
        "Shop.price = function(item, count)
  return {\"amount\": 2, \"currency\": \"usd\", \"rebate\": 1}
end function
print buy.rebate",
    );

    assert_eq!(
        reference_lines(&source, "rebate", 1),
        [line_of(&source, "rebate", 0), line_of(&source, "rebate", 1)]
    );
}

#[test]
fn should_give_any_for_a_member_that_the_declared_type_of_a_parameter_lacks() {
    let source = "// @vtype Order
// @extends map
// @property {number} count

Shop = {}
// @param {Order} order
// @returns {number}
Shop.send = function(order)
  return order.count
end function
Shop.send = function(order)
  globals.items = order.items
  return 1
end function";

    assert_eq!(greyscript_globals(source, &["items"]), ["any"]);
}

#[test]
fn should_keep_the_object_that_holds_a_function() {
    let source = "// @type Label
// @property {function(number): string} text

Shop = {}
// @returns {Label}
Shop.label = function
  return {\"text\": null}
end function
show = function
  globals.label = Shop.label
  return globals.label.text(1)
end function
Shop.label = function
  text = function(size)
    return \"x\"
  end function
  return {\"text\": @text}
end function
print show";

    assert_eq!(greyscript_globals(source, &["label"]), ["Label or map"]);
}

#[test]
fn should_keep_the_own_types_of_a_replacement() {
    let fake = "// @param {list<number>} item
Shop.price = function(item, count)
  globals.seen = item
  globals.counted = count
  return null
end function";

    assert_eq!(shop_global(DECLARED_PRICE, fake, "seen"), "list<number>");
    assert_eq!(shop_global(DECLARED_PRICE, fake, "counted"), "number");
}

#[test]
fn should_give_both_results_when_the_replacement_declares_its_own() {
    let fake = "// @param {string} item
// @param {number} count
// @returns {string}
Shop.price = function(item, count)
  return \"free\"
end function";

    assert_eq!(
        shop_global(DECLARED_PRICE, fake, "bought"),
        "Price or string"
    );
}

#[test]
fn should_trust_a_function_without_a_result_and_without_a_returns_tag() {
    let source = "// @param {number} seconds
wait = function(seconds)
  print seconds
end function
Clock = {\"wait\": @wait}
run = function
  return Clock.wait(1)
end function
Clock.wait = function(seconds)
  return \"skipped\"
end function
waited = run";

    assert_eq!(greyscript_globals(source, &["waited"]), ["null"]);
}

#[test]
fn should_not_trust_a_function_with_a_weak_or_missing_type() {
    for comment in [
        "",
        "// @param {string} item\n// @returns {Price}",
        "// @param {string} item\n// @param count\n// @returns {Price}",
        "// @param {string} item\n// @param {any} count\n// @returns {Price}",
        "// @param {string} item\n// @param {unknown} count\n// @returns {Price}",
        "// @param {string} item\n// @param {list} count\n// @returns {Price}",
        "// @param {string} item\n// @param {map} count\n// @returns {Price}",
        "// @param {string} item\n// @param {map<string, any>} count\n// @returns {Price}",
        "// @param {string} item\n// @param {list<list<any>>} count\n// @returns {Price}",
        "// @param {string} item\n// @param {number|any} count\n// @returns {Price}",
        "// @param {string} item\n// @param {function} count\n// @returns {Price}",
        "// @param {string} item\n// @param {function(any): number} count\n// @returns {Price}",
        "// @param {string} item\n// @param {function(number)} count\n// @returns {Price}",
        "// @param {string} item\n// @param {Missing} count\n// @returns {Price}",
        "// @template T\n// @param {string} item\n// @param {T} count\n// @returns {Price}",
        "// @param {string} item\n// @param {number} count\n// @returns {Price|any}",
        "// @param {string} item\n// @param {number} count\n// @returns {list}",
        "// @param {string} item\n// @param {number} count",
    ] {
        let bought = shop_global(comment, NULL_FAKE, "bought");

        assert!(
            bought.contains("null") || bought == "any",
            "`{bought}` for\n{comment}"
        );
        assert_eq!(
            shop_global(comment, NULL_FAKE, "seen"),
            "any",
            "for\n{comment}"
        );
    }
}

#[test]
fn should_find_the_members_of_a_result_through_its_declared_type() {
    let source = shop_source(
        DECLARED_PRICE,
        "Shop.price = function(item, count)
  return {\"amount\": 2, \"currency\": \"usd\"}
end function
print buy.amount",
    );

    assert_eq!(
        reference_lines(&source, "amount", 0),
        [
            line_of(&source, "amount", 0),
            line_of(&source, "amount", 1),
            line_of(&source, "amount", 2),
            line_of(&source, "amount", 3)
        ]
    );
}

#[test]
fn should_find_the_members_of_an_object_that_a_replacement_returns_for_its_arguments() {
    let source = shop_source(
        DECLARED_PRICE,
        "Shop.price = function(item, count, rebate)
  return {\"amount\": 2, \"currency\": \"usd\"} + rebate
end function
print buy.amount",
    );

    assert_eq!(
        reference_lines(&source, "amount", 3),
        [
            line_of(&source, "amount", 0),
            line_of(&source, "amount", 1),
            line_of(&source, "amount", 2),
            line_of(&source, "amount", 3)
        ]
    );
}

#[test]
fn should_keep_the_object_that_a_replacement_returns_for_an_api_type() {
    let source = "Shop = {}
// @returns {computer}
Shop.machine = function
  return get_shell.host_computer
end function
find = function
  return Shop.machine.local_ip
end function
Shop.machine = function
  return {\"local_ip\": \"1.1.1.1\"}
end function
print find";

    assert_eq!(
        reference_lines(source, "local_ip", 1),
        [
            line_of(source, "local_ip", 0),
            line_of(source, "local_ip", 1)
        ]
    );
}

#[test]
fn should_keep_an_object_for_an_api_type_inside_a_declared_type() {
    let source = "// @type Login
// @property {computer} machine

Shop = {}
// @returns {Login}
Shop.login = function
  return {\"machine\": get_shell.host_computer}
end function
find = function
  return Shop.login.machine.local_ip
end function
Shop.login = function
  return {\"machine\": {\"local_ip\": \"1.1.1.1\"}}
end function
print find";

    assert_eq!(
        reference_lines(source, "local_ip", 1),
        [
            line_of(source, "local_ip", 0),
            line_of(source, "local_ip", 1)
        ]
    );
}

#[test]
fn should_find_the_members_of_an_object_passed_for_an_api_type() {
    let source = "Shop = {}
// @param {computer} machine
// @returns {string}
Shop.find = function(machine)
  return machine.local_ip
end function
Shop.find = function(machine)
  return machine.local_ip + \"!\"
end function
print Shop.find({\"local_ip\": \"1.1.1.1\"})";

    assert!(
        reference_lines(source, "local_ip", 2).contains(&line_of(source, "local_ip", 1)),
        "the read in the replacement"
    );
}

#[test]
fn should_find_the_members_of_an_argument_whose_neighbor_gets_items() {
    let source = format!(
        "{TYPES}
Shop = {{}}
// @param {{list<string>}} names
// @param {{Price}} price
// @returns {{number}}
Shop.add = function(names, price)
  names.push(\"tea\")
  return price.amount
end function
names = []
print Shop.add(names, {{\"amount\": 3, \"currency\": \"eur\"}})"
    );

    assert_eq!(
        reference_lines(&source, "amount", 2),
        [
            line_of(&source, "amount", 0),
            line_of(&source, "amount", 1),
            line_of(&source, "amount", 2)
        ]
    );
    assert_eq!(greyscript_globals(&source, &["names"]), ["list<string>"]);
}

#[test]
fn should_list_the_callers_of_a_replacement() {
    let source = shop_source(DECLARED_PRICE, NULL_FAKE);

    assert_eq!(
        caller_names(&source, find_position(&source, "price", 2)),
        ["buy"]
    );
}

#[test]
fn should_keep_the_type_of_a_declared_property() {
    assert_eq!(property_after_assignment("Price", "null"), "Price");
    assert_eq!(
        property_after_assignment("Price", "{\"amount\": 1, \"currency\": \"eur\"}"),
        "Price"
    );
    assert_eq!(
        property_after_assignment("Price|null", "{\"amount\": 1}"),
        "Price or null"
    );
}

#[test]
fn should_widen_a_declared_property_that_does_not_cover_the_value() {
    assert_eq!(
        property_after_assignment("Price", "\"free\""),
        "Price or string"
    );
    assert_eq!(
        property_after_assignment("computer", "{\"local_ip\": \"1.1.1.1\"}"),
        "computer or map"
    );
}

#[test]
fn should_widen_a_declared_property_of_a_weak_type() {
    assert_eq!(
        property_after_assignment("list", "null"),
        "list<any> or null"
    );
    assert_eq!(
        property_after_assignment("map<string, any>", "null"),
        "map<string,any> or null"
    );
}

#[test]
fn should_keep_the_function_that_a_declared_property_holds() {
    let source = "// @type Shelf
// @property {function(string): string} label

// @param {Shelf} shelf
fill = function(shelf)
  shelf.label = function(name)
    return name
  end function
end function
// @param {Shelf} shelf
show = function(shelf)
  return shelf.label(\"tea\")
end function
fill({})
show({})";

    assert_eq!(
        caller_names(source, find_position(source, "function(name)", 0)),
        ["show"]
    );
}

#[test]
fn should_check_arguments_by_the_declared_types_that_a_call_and_a_property_keep() {
    let source = shop_source(
        DECLARED_PRICE,
        &format!(
            "{NULL_FAKE}
// @param {{Basket}} basket
pay = function(basket)
  return 1
end function
// @param {{Basket}} basket
fill = function(basket)
  basket.total = {{\"amount\": 1, \"currency\": \"eur\"}}
end function
// @param {{Basket}} basket
read = function(basket)
  pay(basket.total)
end function
pay(buy)"
        ),
    );
    let message = "Argument 1 expects Basket but got Price.";

    assert_eq!(rejected_arguments(&source), [message, message]);
}

#[test]
fn should_offer_a_use_on_a_null_default_unless_a_declaration_types_the_parameter() {
    for (item, is_possible, is_reference) in [("item", true, false), ("{Price} item", false, true)]
    {
        let source = format!(
            "{TYPES}
Shop = {{}}
// @param {item}
// @returns {{number}}
Shop.price = function(item)
  return 1
end function
Shop.price = function(item = null)
  return item.amount
end function"
        );
        let use_line = line_of(&source, "item.amount", 0);

        assert_eq!(
            possible_lines(&source, "amount", 0).contains(&use_line),
            is_possible,
            "{item}"
        );
        assert_eq!(
            reference_lines(&source, "amount", 0).contains(&use_line),
            is_reference,
            "{item}"
        );
    }
}
