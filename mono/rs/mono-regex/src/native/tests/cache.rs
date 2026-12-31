use std::rc::Rc;

use super::{CAPACITY, find_or_compile};
use crate::RegexOptions;

const LIMIT: usize = 1_000;

#[test]
fn should_reuse_a_compiled_pattern() {
    let pattern = r"(<#\w\w\w>)(?<=\1[█]+\1)";
    let first = find_or_compile(pattern, RegexOptions::empty(), LIMIT).expect("compiles");
    let second = find_or_compile(pattern, RegexOptions::empty(), LIMIT).expect("compiles");
    let other_options =
        find_or_compile(pattern, RegexOptions::IGNORE_CASE, LIMIT).expect("compiles");

    assert!(Rc::ptr_eq(&first, &second));
    assert!(!Rc::ptr_eq(&first, &other_options));
}

#[test]
fn should_compile_again_after_capacity_other_patterns() {
    let first = find_or_compile("a", RegexOptions::empty(), LIMIT).expect("compiles");

    for index in 0..CAPACITY {
        find_or_compile(&format!("b{index}"), RegexOptions::empty(), LIMIT).expect("compiles");
    }

    let again = find_or_compile("a", RegexOptions::empty(), LIMIT).expect("compiles");

    assert!(!Rc::ptr_eq(&first, &again));
}
