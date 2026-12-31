use std::cell::RefCell;

use fancy_regex::{Regex, RegexBuilder};
use rustc_hash::FxHashMap;

use super::ast::{Assertion, Condition, GroupKind, Matcher, Node, Set, SetKind};
use super::capture::CaptureSet;
use super::emit::emit;
use super::groups::GroupTable;
use super::{to_compile_error, to_failure, to_match_error};
use crate::RegexError;

#[derive(Debug)]
pub struct LookbehindRegex {
    /// Boxed so that every node retains its address, which keys `matchers`.
    node: Box<Node>,
    backtrack_limit: usize,
    /// Compiled once per node and stored between calls, as compiling a class such as `\w` costs
    /// more than matching a line.
    matchers: RefCell<FxHashMap<usize, Regex>>,
}

impl LookbehindRegex {
    pub fn new(node: Node, backtrack_limit: usize) -> Self {
        Self {
            node: Box::new(node),
            backtrack_limit,
            matchers: RefCell::default(),
        }
    }

    /// Look-behinds that capture or back-reference depend on the right-to-left order .NET
    /// matches them in, which fancy-regex doesn't follow.
    pub fn requires(node: &Node) -> bool {
        match node {
            Node::Group {
                kind: GroupKind::Lookbehind | GroupKind::NegativeLookbehind,
                body,
            } => !body.captures().is_empty() || Self::has_reference(body),
            Node::Group { body, .. } | Node::Repeat { node: body, .. } => Self::requires(body),
            Node::Conditional {
                condition,
                true_branch,
                false_branch,
            } => {
                matches!(condition, Condition::Expression(condition) if Self::requires(condition))
                    || Self::requires(true_branch)
                    || false_branch.as_deref().is_some_and(Self::requires)
            }
            Node::Concat(nodes) | Node::Alternation(nodes) => nodes.iter().any(Self::requires),
            Node::Match { .. } | Node::Assertion(_) => false,
        }
    }

    pub fn collect_captures(
        &self,
        input: &str,
        groups: &GroupTable,
    ) -> Result<Vec<CaptureSet>, RegexError> {
        let mut matchers = self.matchers.borrow_mut();
        let mut session = self.create_session(input, groups, &mut matchers);
        let mut captures = Vec::new();
        let mut position = 0;

        while let Some(result) = self.find(&mut session, position)? {
            let (start, end) = result.span(0).expect("group 0 is the match");

            position = if start == end {
                let Some(character) = input[end..].chars().next() else {
                    captures.push(result);
                    break;
                };

                end + character.len_utf8()
            } else {
                end
            };
            captures.push(result);
        }

        Ok(captures)
    }

    pub fn is_match(&self, input: &str, groups: &GroupTable) -> Result<bool, RegexError> {
        let mut matchers = self.matchers.borrow_mut();
        let mut session = self.create_session(input, groups, &mut matchers);

        self.find(&mut session, 0).map(|result| result.is_some())
    }

    fn create_session<'r>(
        &self,
        input: &'r str,
        groups: &'r GroupTable,
        matchers: &'r mut FxHashMap<usize, Regex>,
    ) -> Session<'r> {
        Session {
            input,
            groups,
            search_position: 0,
            backtrack_limit: self.backtrack_limit,
            steps: 0,
            matchers,
        }
    }

    fn find(
        &self,
        session: &mut Session<'_>,
        position: usize,
    ) -> Result<Option<CaptureSet>, RegexError> {
        let input = session.input;
        let first = Self::find_first_matcher(&self.node);
        let mut captures = CaptureSet::new(session.groups.indices().count() + 1);
        let mut start = position;

        session.search_position = position;
        session.steps = 0;

        loop {
            if let Some(first) = first {
                let Some(candidate) = session.find_candidate(first, start)? else {
                    return Ok(None);
                };

                start = candidate;
            }

            let mut end = None;

            captures.clear();
            if session.eval(
                &self.node,
                start,
                &mut captures,
                Direction::Forward,
                &mut |_, position, _| {
                    end = Some(position);

                    Ok(true)
                },
            )? {
                captures.set(0, start, end.expect("a match has an end"));

                return Ok(Some(captures));
            }

            let Some(character) = input[start..].chars().next() else {
                return Ok(None);
            };

            start += character.len_utf8();
        }
    }

    /// The matcher that the first character of every match must satisfy, so that start
    /// positions where it fails are skipped without evaluating the pattern.
    fn find_first_matcher(node: &Node) -> Option<&Node> {
        match node {
            Node::Match { matcher, .. } if !matches!(matcher, Matcher::Backreference(_)) => {
                Some(node)
            }
            Node::Group {
                kind: GroupKind::Capture(_) | GroupKind::NonCapture | GroupKind::Atomic,
                body,
            } => Self::find_first_matcher(body),
            Node::Repeat { node, min, .. } if *min > 0 => Self::find_first_matcher(node),
            Node::Concat(nodes) => nodes
                .iter()
                .find(|node| !Self::is_zero_width(node))
                .and_then(Self::find_first_matcher),
            _ => None,
        }
    }

    fn is_zero_width(node: &Node) -> bool {
        matches!(
            node,
            Node::Assertion(_)
                | Node::Group {
                    kind: GroupKind::Lookahead
                        | GroupKind::NegativeLookahead
                        | GroupKind::Lookbehind
                        | GroupKind::NegativeLookbehind,
                    ..
                }
        )
    }

    fn has_reference(node: &Node) -> bool {
        match node {
            Node::Match { matcher, .. } => matches!(matcher, Matcher::Backreference(_)),
            Node::Group { body, .. } | Node::Repeat { node: body, .. } => Self::has_reference(body),
            Node::Conditional {
                condition,
                true_branch,
                false_branch,
            } => {
                matches!(condition, Condition::Expression(condition) if Self::has_reference(condition))
                    || Self::has_reference(true_branch)
                    || false_branch.as_deref().is_some_and(Self::has_reference)
            }
            Node::Concat(nodes) | Node::Alternation(nodes) => nodes.iter().any(Self::has_reference),
            Node::Assertion(_) => false,
        }
    }
}

/// .NET matches look-behind bodies right to left, so captures and back-references inside them
/// resolve in reverse order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    Forward,
    Backward,
}

struct Repeat<'n> {
    node: &'n Node,
    min: usize,
    max: usize,
    is_lazy: bool,
}

/// Receives the position and captures after a node matched and matches the remainder of the pattern;
/// `true` ends the search with that match, `false` makes the node try its next alternative.
type Continuation<'n, 'r> =
    dyn FnMut(&mut Session<'r>, usize, &mut CaptureSet) -> Result<bool, RegexError> + 'n;

struct Session<'r> {
    input: &'r str,
    groups: &'r GroupTable,
    search_position: usize,
    backtrack_limit: usize,
    steps: usize,
    matchers: &'r mut FxHashMap<usize, Regex>,
}

/// Backtracks depth first like .NET, changing one capture set in place and restoring each capture
/// when the remainder of the pattern fails after it.
impl<'r> Session<'r> {
    fn eval(
        &mut self,
        node: &Node,
        position: usize,
        captures: &mut CaptureSet,
        direction: Direction,
        next: &mut Continuation<'_, 'r>,
    ) -> Result<bool, RegexError> {
        self.count_steps(1)?;

        match node {
            Node::Match {
                matcher: Matcher::Backreference(number),
                ignores_case,
            } => {
                match self.step_reference(*number, *ignores_case, position, captures, direction)? {
                    Some(position) => next(self, position, captures),
                    None => Ok(false),
                }
            }
            Node::Match {
                matcher,
                ignores_case,
            } => match self.step_character(node, matcher, *ignores_case, position, direction)? {
                Some(position) => next(self, position, captures),
                None => Ok(false),
            },
            Node::Assertion(assertion) => {
                if self.matches_assertion(*assertion, position) {
                    next(self, position, captures)
                } else {
                    Ok(false)
                }
            }
            Node::Group { kind, body } => {
                self.eval_group(*kind, body, position, captures, direction, next)
            }
            Node::Conditional {
                condition,
                true_branch,
                false_branch,
            } => self.eval_conditional(
                condition,
                (true_branch, false_branch.as_deref()),
                position,
                captures,
                direction,
                next,
            ),
            Node::Repeat {
                node,
                min,
                max,
                is_lazy,
            } => {
                let repeat = Repeat {
                    node,
                    min: *min as usize,
                    max: max.map_or(usize::MAX, |max| max as usize),
                    is_lazy: *is_lazy,
                };

                self.eval_repeat(&repeat, position, captures, direction, next)
            }
            Node::Concat(nodes) => self.eval_sequence(nodes, position, captures, direction, next),
            Node::Alternation(branches) => {
                for branch in branches {
                    if self.eval(branch, position, captures, direction, next)? {
                        return Ok(true);
                    }
                }

                Ok(false)
            }
        }
    }

    fn count_steps(&mut self, count: usize) -> Result<(), RegexError> {
        self.steps = self.steps.saturating_add(count);
        if self.steps > self.backtrack_limit {
            return Err(RegexError::Timeout);
        }

        Ok(())
    }

    fn eval_sequence(
        &mut self,
        nodes: &[Node],
        position: usize,
        captures: &mut CaptureSet,
        direction: Direction,
        next: &mut Continuation<'_, 'r>,
    ) -> Result<bool, RegexError> {
        let split = match direction {
            Direction::Forward => nodes.split_first(),
            Direction::Backward => nodes.split_last(),
        };
        let Some((node, remainder)) = split else {
            return next(self, position, captures);
        };

        if remainder.is_empty() {
            return self.eval(node, position, captures, direction, next);
        }

        self.eval(
            node,
            position,
            captures,
            direction,
            &mut |session, position, captures| {
                session.eval_sequence(remainder, position, captures, direction, next)
            },
        )
    }

    fn step_reference(
        &self,
        number: u32,
        ignores_case: bool,
        position: usize,
        captures: &CaptureSet,
        direction: Direction,
    ) -> Result<Option<usize>, RegexError> {
        let Some((start, end)) = self
            .groups
            .find_index(number)
            .and_then(|index| captures.span(index))
        else {
            return Ok(None);
        };
        let value = &self.input[start..end];

        if ignores_case {
            return self.match_literal(value, position, direction);
        }

        Ok(match direction {
            Direction::Forward => self.input[position..]
                .starts_with(value)
                .then(|| position + value.len()),
            Direction::Backward => self.input[..position]
                .ends_with(value)
                .then(|| position - value.len()),
        })
    }

    fn step_character(
        &mut self,
        node: &Node,
        matcher: &Matcher,
        ignores_case: bool,
        position: usize,
        direction: Direction,
    ) -> Result<Option<usize>, RegexError> {
        let character = match direction {
            Direction::Forward => self.input[position..].chars().next(),
            Direction::Backward => self.input[..position].chars().next_back(),
        };
        let Some(character) = character else {
            return Ok(None);
        };

        if !self.matches_character(node, matcher, ignores_case, character)? {
            return Ok(None);
        }

        Ok(Some(match direction {
            Direction::Forward => position + character.len_utf8(),
            Direction::Backward => position - character.len_utf8(),
        }))
    }

    fn undo_character(&self, position: usize, direction: Direction) -> usize {
        match direction {
            Direction::Forward => {
                let character = self.input[..position]
                    .chars()
                    .next_back()
                    .expect("a step_end character precedes the position");

                position - character.len_utf8()
            }
            Direction::Backward => {
                let character = self.input[position..]
                    .chars()
                    .next()
                    .expect("a step_end character follows the position");

                position + character.len_utf8()
            }
        }
    }

    /// A matcher other than a back-reference consumes one character, so it's tested against that
    /// character alone rather than searched for in the input.
    fn matches_character(
        &mut self,
        node: &Node,
        matcher: &Matcher,
        ignores_case: bool,
        character: char,
    ) -> Result<bool, RegexError> {
        match matcher {
            Matcher::Char(literal) if !ignores_case => return Ok(character == *literal),
            Matcher::Any { matches_newline } => {
                return Ok(*matches_newline || character != '\n');
            }
            Matcher::Set(Set {
                kind: SetKind::Word,
                negated,
            }) if character.is_ascii() => {
                return Ok((character.is_ascii_alphanumeric() || character == '_') != *negated);
            }
            _ => {}
        }

        let key = std::ptr::from_ref(node) as usize;

        if !self.matchers.contains_key(&key) {
            let source = emit(node, self.groups, false).map_err(|error| to_failure(&error))?;

            self.matchers.insert(key, self.compile_matcher(&source)?);
        }

        self.matchers[&key]
            .is_match(character.encode_utf8(&mut [0; 4]))
            .map_err(|error| to_match_error(&error))
    }

    fn find_candidate(&mut self, first: &Node, start: usize) -> Result<Option<usize>, RegexError> {
        let Node::Match {
            matcher,
            ignores_case,
        } = first
        else {
            return Ok(Some(start));
        };

        if let Matcher::Char(literal) = matcher
            && !*ignores_case
        {
            return Ok(self.input[start..]
                .find(*literal)
                .map(|offset| start + offset));
        }

        for (offset, character) in self.input[start..].char_indices() {
            if self.matches_character(first, matcher, *ignores_case, character)? {
                return Ok(Some(start + offset));
            }
        }

        Ok(None)
    }

    fn step_span(
        &self,
        position: usize,
        count: usize,
        direction: Direction,
    ) -> Option<(usize, usize)> {
        match direction {
            Direction::Forward => self.input[position..]
                .char_indices()
                .map(|(index, _)| position + index)
                .chain(std::iter::once(self.input.len()))
                .nth(count)
                .map(|end| (position, end)),
            Direction::Backward if count == 0 => Some((position, position)),
            Direction::Backward => self.input[..position]
                .char_indices()
                .rev()
                .nth(count - 1)
                .map(|(index, _)| (index, position)),
        }
    }

    /// Matches only an entire haystack, which callers cut to the characters a step consumes.
    fn compile_matcher(&self, source: &str) -> Result<Regex, RegexError> {
        RegexBuilder::new(&format!(r"\A(?:{source})\z"))
            .backtrack_limit(self.backtrack_limit)
            .build()
            .map_err(|error| to_compile_error(&error))
    }

    fn match_literal(
        &self,
        value: &str,
        position: usize,
        direction: Direction,
    ) -> Result<Option<usize>, RegexError> {
        let Some((start, end)) = self.step_span(position, value.chars().count(), direction) else {
            return Ok(None);
        };
        let nodes = value
            .chars()
            .map(|character| Node::Match {
                matcher: Matcher::Char(character),
                ignores_case: true,
            })
            .collect();
        let source =
            emit(&Node::concat(nodes), self.groups, false).map_err(|error| to_failure(&error))?;
        let is_match = self
            .compile_matcher(&source)?
            .is_match(&self.input[start..end])
            .map_err(|error| to_match_error(&error))?;

        Ok(is_match.then_some(match direction {
            Direction::Forward => end,
            Direction::Backward => start,
        }))
    }

    fn eval_group(
        &mut self,
        kind: GroupKind,
        body: &Node,
        position: usize,
        captures: &mut CaptureSet,
        direction: Direction,
        next: &mut Continuation<'_, 'r>,
    ) -> Result<bool, RegexError> {
        match kind {
            GroupKind::Capture(number) => {
                let index = self
                    .groups
                    .find_index(number)
                    .expect("the parser defines capture indices");

                self.eval(
                    body,
                    position,
                    captures,
                    direction,
                    &mut |session, end, captures| {
                        let previous = captures.span(index);

                        captures.set(index, position.min(end), position.max(end));
                        if next(session, end, captures)? {
                            return Ok(true);
                        }

                        captures.restore(index, previous);

                        Ok(false)
                    },
                )
            }
            GroupKind::NonCapture => self.eval(body, position, captures, direction, next),
            GroupKind::Lookahead => {
                self.eval_lookaround(body, Direction::Forward, false, position, captures, next)
            }
            GroupKind::NegativeLookahead => {
                self.eval_lookaround(body, Direction::Forward, true, position, captures, next)
            }
            GroupKind::Lookbehind => {
                self.eval_lookaround(body, Direction::Backward, false, position, captures, next)
            }
            GroupKind::NegativeLookbehind => {
                self.eval_lookaround(body, Direction::Backward, true, position, captures, next)
            }
            GroupKind::Atomic => {
                let snapshot = captures.clone();
                let mut end = None;

                if !self.eval(
                    body,
                    position,
                    captures,
                    direction,
                    &mut |_, position, _| {
                        end = Some(position);

                        Ok(true)
                    },
                )? {
                    return Ok(false);
                }

                if next(self, end.expect("a match has an end"), captures)? {
                    return Ok(true);
                }

                *captures = snapshot;

                Ok(false)
            }
        }
    }

    /// Retains the captures of the body's first match, as .NET doesn't backtrack into a
    /// look-around.
    fn eval_lookaround(
        &mut self,
        body: &Node,
        body_direction: Direction,
        is_negative: bool,
        position: usize,
        captures: &mut CaptureSet,
        next: &mut Continuation<'_, 'r>,
    ) -> Result<bool, RegexError> {
        let snapshot = captures.clone();
        let is_match = self.eval(body, position, captures, body_direction, &mut |_, _, _| {
            Ok(true)
        })?;

        if is_negative {
            if is_match {
                *captures = snapshot;

                return Ok(false);
            }

            return next(self, position, captures);
        }

        if !is_match {
            return Ok(false);
        }

        if next(self, position, captures)? {
            return Ok(true);
        }

        *captures = snapshot;

        Ok(false)
    }

    fn eval_conditional(
        &mut self,
        condition: &Condition,
        branches: (&Node, Option<&Node>),
        position: usize,
        captures: &mut CaptureSet,
        direction: Direction,
        next: &mut Continuation<'_, 'r>,
    ) -> Result<bool, RegexError> {
        match condition {
            Condition::Group(number) => {
                let is_active = self
                    .groups
                    .find_index(*number)
                    .and_then(|index| captures.span(index))
                    .is_some();

                self.eval_branch(is_active, branches, position, captures, direction, next)
            }
            Condition::Expression(condition) => {
                let snapshot = captures.clone();

                if !self.eval(condition, position, captures, direction, &mut |_, _, _| {
                    Ok(true)
                })? {
                    return self.eval_branch(false, branches, position, captures, direction, next);
                }

                if self.eval(branches.0, position, captures, direction, next)? {
                    return Ok(true);
                }

                *captures = snapshot;

                Ok(false)
            }
        }
    }

    fn eval_branch(
        &mut self,
        is_active: bool,
        (true_branch, false_branch): (&Node, Option<&Node>),
        position: usize,
        captures: &mut CaptureSet,
        direction: Direction,
        next: &mut Continuation<'_, 'r>,
    ) -> Result<bool, RegexError> {
        if is_active {
            self.eval(true_branch, position, captures, direction, next)
        } else if let Some(false_branch) = false_branch {
            self.eval(false_branch, position, captures, direction, next)
        } else {
            next(self, position, captures)
        }
    }

    fn eval_repeat(
        &mut self,
        repeat: &Repeat<'_>,
        position: usize,
        captures: &mut CaptureSet,
        direction: Direction,
        next: &mut Continuation<'_, 'r>,
    ) -> Result<bool, RegexError> {
        match repeat.node {
            Node::Match {
                matcher,
                ignores_case,
            } if !matches!(matcher, Matcher::Backreference(_)) => self.eval_character_repeat(
                repeat,
                (matcher, *ignores_case),
                position,
                captures,
                direction,
                next,
            ),
            _ => self.eval_level_repeat(repeat, position, captures, direction, next),
        }
    }

    /// Avoids one nested call per character for single-character repeats.
    fn eval_character_repeat(
        &mut self,
        repeat: &Repeat<'_>,
        (matcher, ignores_case): (&Matcher, bool),
        position: usize,
        captures: &mut CaptureSet,
        direction: Direction,
        next: &mut Continuation<'_, 'r>,
    ) -> Result<bool, RegexError> {
        let mut count = 0;
        let mut end = position;

        if repeat.is_lazy {
            loop {
                if count >= repeat.min && next(self, end, captures)? {
                    return Ok(true);
                }

                if count == repeat.max {
                    return Ok(false);
                }

                let Some(step_end) =
                    self.step_character(repeat.node, matcher, ignores_case, end, direction)?
                else {
                    return Ok(false);
                };

                self.count_steps(1)?;
                end = step_end;
                count += 1;
            }
        }

        while count < repeat.max {
            let Some(step_end) =
                self.step_character(repeat.node, matcher, ignores_case, end, direction)?
            else {
                break;
            };

            self.count_steps(1)?;
            end = step_end;
            count += 1;
        }

        while count >= repeat.min {
            if next(self, end, captures)? {
                return Ok(true);
            }

            if count == repeat.min {
                break;
            }

            end = self.undo_character(end, direction);
            count -= 1;
        }

        Ok(false)
    }

    /// Avoids one nested call per repetition.
    fn eval_level_repeat(
        &mut self,
        repeat: &Repeat<'_>,
        position: usize,
        captures: &mut CaptureSet,
        direction: Direction,
        next: &mut Continuation<'_, 'r>,
    ) -> Result<bool, RegexError> {
        let mut levels = vec![vec![(position, captures.clone())]];

        for count in 0..repeat.max {
            let mut next_level = Vec::new();

            for (start, state) in &levels[count] {
                let (start, mut state) = (*start, state.clone());

                self.eval(
                    repeat.node,
                    start,
                    &mut state,
                    direction,
                    &mut |_, end, captures| {
                        if end != start || count == 0 || count < repeat.min {
                            next_level.push((end, captures.clone()));
                        }

                        Ok(false)
                    },
                )?;
            }

            self.count_steps(next_level.len())?;
            if next_level.is_empty() {
                break;
            }

            levels.push(next_level);
        }

        let snapshot = captures.clone();
        let eligible = levels.into_iter().skip(repeat.min);
        let states: Vec<_> = if repeat.is_lazy {
            eligible.flatten().collect()
        } else {
            eligible.rev().flatten().collect()
        };

        for (end, state) in states {
            *captures = state;
            if next(self, end, captures)? {
                return Ok(true);
            }
        }

        *captures = snapshot;

        Ok(false)
    }

    fn matches_assertion(&self, assertion: Assertion, position: usize) -> bool {
        let previous = self.input[..position].chars().next_back();
        let next = self.input[position..].chars().next();

        match assertion {
            Assertion::Start => position == 0,
            Assertion::LineStart => position == 0 || previous == Some('\n'),
            Assertion::End => position == self.input.len(),
            Assertion::EndOrFinalNewline => {
                position == self.input.len()
                    || (position + 1 == self.input.len() && next == Some('\n'))
            }
            Assertion::LineEnd => position == self.input.len() || next == Some('\n'),
            Assertion::Boundary => {
                previous.is_some_and(super::cursor::is_word_character)
                    != next.is_some_and(super::cursor::is_word_character)
            }
            Assertion::NonBoundary => {
                previous.is_some_and(super::cursor::is_word_character)
                    == next.is_some_and(super::cursor::is_word_character)
            }
            Assertion::Continue => position == self.search_position,
        }
    }
}
