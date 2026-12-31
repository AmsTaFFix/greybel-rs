use std::cell::RefCell;
use std::rc::Rc;

use super::CompiledRegex;
use crate::{RegexError, RegexOptions};

/// The size of .NET's cache for its static `Regex` methods.
const CAPACITY: usize = 15;

struct Entry {
    pattern: String,
    options: RegexOptions,
    backtrack_limit: usize,
    regex: Rc<CompiledRegex>,
}

thread_local! {
    /// The most recently used pattern last.
    static ENTRIES: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
}

/// Compiling a pattern costs far more than matching it against a line, so string methods that run the
/// same pattern in a loop reuse its compiled form.
pub fn find_or_compile(
    pattern: &str,
    options: RegexOptions,
    backtrack_limit: usize,
) -> Result<Rc<CompiledRegex>, RegexError> {
    let hit = ENTRIES.with_borrow_mut(|entries| {
        let index = entries.iter().position(|entry| {
            entry.pattern == pattern
                && entry.options == options
                && entry.backtrack_limit == backtrack_limit
        })?;
        let entry = entries.remove(index);
        let regex = Rc::clone(&entry.regex);

        entries.push(entry);

        Some(regex)
    });

    if let Some(regex) = hit {
        return Ok(regex);
    }

    let regex = Rc::new(CompiledRegex::new(pattern, options, backtrack_limit)?);

    ENTRIES.with_borrow_mut(|entries| {
        if entries.len() == CAPACITY {
            entries.remove(0);
        }

        entries.push(Entry {
            pattern: pattern.to_owned(),
            options,
            backtrack_limit,
            regex: Rc::clone(&regex),
        });
    });

    Ok(regex)
}

#[cfg(test)]
#[path = "tests/cache.rs"]
mod tests;
