use super::context::{Comparison, Context, Escape};
use super::contraction::Contraction;
use super::extender::{Extender, dash_type, extender_type};
use super::flags::{compare_flag_pair, has_flag, set_flag};
use super::kana::{has_special_weight, is_half_width_kana, is_hiragana, is_japanese_small_letter};
use super::table::CollationData;

impl CollationData {
    pub(super) fn resolve_level2(&self, code_point: i32, extender: Extender) -> u8 {
        match extender {
            Extender::Irregular => 5,
            Extender::Conditional => 0,
            _ => self.level2(code_point),
        }
    }

    pub(super) fn filter_extender(&self, code_point: i32, extender: Extender) -> i32 {
        if extender != Extender::Conditional || !has_special_weight(code_point) {
            return code_point;
        }

        let is_half_width = is_half_width_kana(code_point);
        let is_katakana = !is_hiragana(code_point);
        let pick = |hiragana: i32, katakana_full: i32, half_width: i32| {
            if is_half_width {
                half_width
            } else if is_katakana {
                katakana_full
            } else {
                hiragana
            }
        };

        match self.level1(code_point) & 7 {
            2 => pick(12354, 12450, 65393),
            3 => pick(12356, 12452, 65394),
            4 => pick(12358, 12454, 65395),
            5 => pick(12360, 12456, 65396),
            6 => pick(12362, 12458, 65397),
            _ => code_point,
        }
    }

    pub(super) fn find_contraction(
        &self,
        text: &[u16],
        start: isize,
        end: isize,
    ) -> Option<&Contraction> {
        let first_unit = read_unit(text, start);

        for contraction in &self.contractions {
            let difference = i32::from(contraction.source[0]) - first_unit;

            if difference > 0 {
                return None;
            }

            if difference < 0 || end - start < count_units(&contraction.source) {
                continue;
            }

            let start_offset = usize::try_from(start).expect("a position");

            if text[start_offset..start_offset + contraction.source.len()] == contraction.source[..]
            {
                return Some(contraction);
            }
        }

        None
    }

    pub(super) fn find_tail_contraction(
        &self,
        text: &[u16],
        start: isize,
        end: isize,
    ) -> Option<&Contraction> {
        debug_assert!(
            start != end && end >= -1 && start < count_units(text) && count_units(text) > end + 1
        );

        let last_unit = text[usize::try_from(start).expect("a position")];

        self.contractions.iter().find(|contraction| {
            let source = &contraction.source;

            if count_units(source) > start - end || source[source.len() - 1] != last_unit {
                return false;
            }

            let start_offset =
                usize::try_from(start - count_units(source) + 1).expect("a position");

            text[start_offset..start_offset + source.len()] == source[..]
        })
    }

    pub(super) fn compare(
        &self,
        text1: &[u16],
        index1: isize,
        length1: isize,
        text2: &[u16],
        index2: isize,
        length2: isize,
    ) -> i32 {
        let mut context = Context::new(false);

        self.compare_internal(
            text1,
            index1,
            length1,
            text2,
            index2,
            length2,
            true,
            false,
            &mut context,
        )
        .difference
        .signum()
    }

    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub(super) fn compare_internal<'s>(
        &'s self,
        mut text1: &'s [u16],
        mut index1: isize,
        length1: isize,
        mut text2: &'s [u16],
        mut index2: isize,
        length2: isize,
        skip_heading_extenders: bool,
        immediate_breakup: bool,
        context: &mut Context,
    ) -> Comparison {
        let mut start1 = index1;
        let mut start2 = index2;
        let mut end1 = index1 + length1;
        let mut end2 = index2 + length2;
        let mut previous_code = -1;
        let mut previous_sort_key = false;
        let mut difference = 0_i32;
        let mut level = 5;
        let mut special_position1: isize = -1;
        let mut special_position2: isize = -1;
        let mut special_weight1 = 0_i32;
        let mut special_weight2 = 0_i32;

        if skip_heading_extenders {
            while index1 < end1 && extender_type(read_unit(text1, index1)) != Extender::None {
                index1 += 1;
            }

            while index2 < end2 && extender_type(read_unit(text2, index2)) != Extender::None {
                index2 += 1;
            }
        }

        let mut extender1 = Extender::None;
        let mut extender2 = Extender::None;
        let mut checked_index1 = index1;
        let mut checked_index2 = index2;
        let mut escape1 = Escape::NONE;
        let mut escape2 = Escape::NONE;

        loop {
            if index1 < end1 && self.is_ignorable(read_unit(text1, index1)) {
                index1 += 1;
                continue;
            }

            while index2 < end2 && self.is_ignorable(read_unit(text2, index2)) {
                index2 += 1;
            }

            if index1 >= end1 {
                let Some(source) = escape1.source.take() else {
                    break;
                };

                text1 = source;
                start1 = escape1.start;
                index1 = escape1.index;
                end1 = escape1.end;
                checked_index1 = escape1.checked_index;
                continue;
            }

            if index2 >= end2 {
                let Some(source) = escape2.source.take() else {
                    break;
                };

                text2 = source;
                start2 = escape2.start;
                index2 = escape2.index;
                end2 = escape2.end;
                checked_index2 = escape2.checked_index;
                continue;
            }

            if checked_index1 < index1 && checked_index2 < index2 {
                while index1 < end1
                    && index2 < end2
                    && read_unit(text1, index1) == read_unit(text2, index2)
                {
                    index1 += 1;
                    index2 += 1;
                }

                if index1 == end1 || index2 == end2 {
                    continue;
                }

                let backtrack_limit1 = checked_index1;
                let backtrack_limit2 = checked_index2;

                checked_index1 = index1;
                checked_index2 = index2;
                index1 -= 1;
                index2 -= 1;
                while index1 > backtrack_limit1 && self.category(read_unit(text1, index1)) == 1 {
                    index1 -= 1;
                }

                while index2 > backtrack_limit2 && self.category(read_unit(text2, index2)) == 1 {
                    index2 -= 1;
                }

                while index1 > backtrack_limit1 && !self.is_safe(read_unit(text1, index1)) {
                    index1 -= 1;
                }

                while index2 > backtrack_limit2 && !self.is_safe(read_unit(text2, index2)) {
                    index2 -= 1;
                }
            }

            let position1 = index1;
            let position2 = index2;
            let mut has_sort_key1 = false;
            let mut has_sort_key2 = false;
            let mut code_point1 = read_unit(text1, index1);
            let mut code_point2 = read_unit(text2, index2);
            let mut special_kana1 = false;
            let mut special_kana2 = false;

            extender1 = extender_type(code_point1);
            if extender1 != Extender::None {
                if context.prev_code < 0 {
                    if !context.prev_sort_key {
                        index1 += 1;
                        continue;
                    }

                    has_sort_key1 = true;
                } else {
                    code_point1 = self.filter_extender(context.prev_code, extender1);
                }
            }

            extender2 = extender_type(code_point2);
            if extender2 != Extender::None {
                if previous_code < 0 {
                    if !previous_sort_key {
                        index2 += 1;
                        continue;
                    }

                    has_sort_key2 = true;
                } else {
                    code_point2 = self.filter_extender(previous_code, extender2);
                }
            }

            let category1 = self.category(code_point1);
            let category2 = self.category(code_point2);
            let special_weight = |code_point| {
                i32::from(self.level1(code_point))
                    .wrapping_shl(8 + u32::from(self.level3(code_point)))
            };

            if category1 == 6 {
                if level == 5 {
                    special_position1 = match escape1.source {
                        Some(_) => escape1.index - escape1.start,
                        None => position1 - start1,
                    };
                    special_weight1 = special_weight(code_point1);
                }

                context.prev_code = code_point1;
                index1 += 1;
            }

            if category2 == 6 {
                if level == 5 {
                    special_position2 = match escape2.source {
                        Some(_) => escape2.index - escape2.start,
                        None => position2 - start2,
                    };
                    special_weight2 = special_weight(code_point2);
                }

                previous_code = code_point2;
                index2 += 1;
            }

            if category1 == 6 || category2 == 6 {
                if level == 5 {
                    if special_weight1 == special_weight2 {
                        special_position1 = -1;
                        special_position2 = -1;
                        special_weight1 = 0;
                        special_weight2 = 0;
                    } else {
                        level = 4;
                    }
                }

                continue;
            }

            let contraction1 = if extender1 == Extender::None {
                self.find_contraction(text1, index1, end1)
            } else {
                None
            };
            let mut advance1 = 1;

            if has_sort_key1 {
            } else if let Some(contraction) = contraction1 {
                advance1 = count_units(&contraction.source);

                if let Some(sort_key) = contraction.sort_key {
                    context.buffer1 = sort_key;
                    context.prev_code = -1;
                    context.prev_sort_key = true;
                } else if escape1.source.is_none() {
                    escape1 = Escape {
                        source: Some(text1),
                        start: start1,
                        index: position1 + count_units(&contraction.source),
                        end: end1,
                        checked_index: checked_index1,
                    };
                    text1 = contraction.replacement.as_deref().expect("a replacement");
                    index1 = 0;
                    start1 = 0;
                    end1 = count_units(text1);
                    checked_index1 = 0;
                    continue;
                }
            } else {
                context.buffer1[0] = category1;
                context.buffer1[1] = self.level1(code_point1);
                if level > 1 {
                    context.buffer1[2] = self.resolve_level2(code_point1, extender1);
                }

                if level > 2 {
                    context.buffer1[3] = self.level3(code_point1);
                }

                if level > 3 {
                    special_kana1 = has_special_weight(code_point1);
                }

                if category1 > 1 {
                    context.prev_code = code_point1;
                }
            }

            let contraction2 = if extender2 == Extender::None {
                self.find_contraction(text2, index2, end2)
            } else {
                None
            };

            if has_sort_key2 {
                index2 += 1;
            } else if let Some(contraction) = contraction2 {
                index2 += count_units(&contraction.source);

                if let Some(sort_key) = contraction.sort_key {
                    context.buffer2 = sort_key;
                    previous_code = -1;
                    previous_sort_key = true;
                } else if escape2.source.is_none() {
                    escape2 = Escape {
                        source: Some(text2),
                        start: start2,
                        index: position2 + count_units(&contraction.source),
                        end: end2,
                        checked_index: checked_index2,
                    };
                    text2 = contraction.replacement.as_deref().expect("a replacement");
                    index2 = 0;
                    start2 = 0;
                    end2 = count_units(text2);
                    checked_index2 = 0;
                    continue;
                }
            } else {
                context.buffer2[0] = category2;
                context.buffer2[1] = self.level1(code_point2);
                if level > 1 {
                    context.buffer2[2] = self.resolve_level2(code_point2, extender2);
                }

                if level > 2 {
                    context.buffer2[3] = self.level3(code_point2);
                }

                if level > 3 {
                    special_kana2 = has_special_weight(code_point2);
                }

                if category2 > 1 {
                    previous_code = code_point2;
                }

                index2 += 1;
            }

            index1 += advance1;
            while index1 < end1 && self.category(read_unit(text1, index1)) == 1 {
                if context.buffer1[2] == 0 {
                    context.buffer1[2] = 2;
                }

                context.buffer1[2] = context.buffer1[2]
                    .wrapping_add(self.resolve_level2(read_unit(text1, index1), Extender::None));
                index1 += 1;
            }

            while index2 < end2 && self.category(read_unit(text2, index2)) == 1 {
                if context.buffer2[2] == 0 {
                    context.buffer2[2] = 2;
                }

                context.buffer2[2] = context.buffer2[2]
                    .wrapping_add(self.resolve_level2(read_unit(text2, index2), Extender::None));
                index2 += 1;
            }

            let (key1, key2) = (context.buffer1, context.buffer2);
            let mut level_difference = i32::from(key1[0]) - i32::from(key2[0]);

            if level_difference == 0 {
                level_difference = i32::from(key1[1]) - i32::from(key2[1]);
            }

            if level_difference != 0 {
                return Comparison::from_difference(level_difference);
            }

            if level == 1 {
                continue;
            }

            level_difference = i32::from(key1[2]) - i32::from(key2[2]);
            if level_difference != 0 {
                difference = level_difference;
                if immediate_breakup {
                    return Comparison::from_difference(-1);
                }

                level = if self.french_sort { 2 } else { 1 };
                continue;
            }

            if level == 2 {
                continue;
            }

            level_difference = i32::from(key1[3]) - i32::from(key2[3]);
            if level_difference != 0 {
                difference = level_difference;
                if immediate_breakup {
                    return Comparison::from_difference(-1);
                }

                level = 2;
                continue;
            }

            if level == 3 {
                continue;
            }

            if special_kana1 != special_kana2 {
                if immediate_breakup {
                    return Comparison::from_difference(-1);
                }

                difference = if special_kana1 { 1 } else { -1 };
                level = 3;
                continue;
            }

            if !special_kana1 {
                continue;
            }

            level_difference = compare_flag_pair(
                !is_japanese_small_letter(code_point1),
                !is_japanese_small_letter(code_point2),
            );
            if level_difference == 0 {
                level_difference = dash_type(extender1) - dash_type(extender2);
            }

            if level_difference == 0 {
                level_difference =
                    compare_flag_pair(is_hiragana(code_point1), is_hiragana(code_point2));
            }

            if level_difference == 0 {
                level_difference = compare_flag_pair(
                    !is_half_width_kana(code_point1),
                    !is_half_width_kana(code_point2),
                );
            }

            if level_difference != 0 {
                if immediate_breakup {
                    return Comparison::from_difference(-1);
                }

                difference = level_difference;
                level = 3;
            }
        }

        if difference != 0 && level > 2 {
            while index1 < end1
                && index2 < end2
                && self.is_ignorable_non_spacing(read_unit(text1, index1))
                && self.is_ignorable_non_spacing(read_unit(text2, index2))
            {
                difference = i32::from(self.resolve_level2(read_unit(text1, index1), extender1))
                    - i32::from(self.resolve_level2(read_unit(text2, index2), extender2));
                if difference != 0 {
                    break;
                }

                index1 += 1;
                index2 += 1;
                extender1 = Extender::None;
                extender2 = Extender::None;
            }
        }

        if level == 1 && difference != 0 {
            while index1 < end1 && self.is_ignorable_non_spacing(read_unit(text1, index1)) {
                index1 += 1;
            }

            while index2 < end2 && self.is_ignorable_non_spacing(read_unit(text2, index2)) {
                index2 += 1;
            }
        }

        if difference == 0 {
            difference = if special_position1 < 0 && special_position2 >= 0 {
                -1
            } else if special_position2 < 0 && special_position1 >= 0 {
                1
            } else {
                match i32::try_from(special_position1 - special_position2).expect("a text position")
                {
                    0 => special_weight1.wrapping_sub(special_weight2),
                    positions => positions,
                }
            };
        }

        let is_target_consumed = difference == 0 && index2 == end2;
        let difference = if index1 != end1 {
            1
        } else if index2 != end2 {
            -1
        } else {
            difference
        };

        Comparison {
            difference,
            is_target_consumed,
        }
    }

    pub(super) fn is_prefix(
        &self,
        text: &[u16],
        target: &[u16],
        start: isize,
        length: isize,
        skip_heading_extenders: bool,
        context: &mut Context,
    ) -> bool {
        self.compare_internal(
            text,
            start,
            length,
            target,
            0,
            count_units(target),
            skip_heading_extenders,
            true,
            context,
        )
        .is_target_consumed
    }

    pub(super) fn is_suffix(&self, text: &[u16], target: &[u16]) -> bool {
        let mut context = Context::new(true);
        let mut target_key = [0; 4];
        let index = self.last_index_of(
            text,
            target,
            count_units(text) - 1,
            count_units(text),
            &mut target_key,
            &mut context,
        );

        index >= 0
            && self.compare(
                text,
                index,
                count_units(text) - index,
                target,
                0,
                count_units(target),
            ) == 0
    }

    pub(super) fn last_index_of_ordinal(
        text: &[u16],
        target: &[u16],
        start: isize,
        length: isize,
    ) -> isize {
        if target.is_empty() {
            return start;
        }

        if count_units(text) < count_units(target) || count_units(target) > length {
            return -1;
        }

        let stop = start - length + count_units(target) - 1;
        let last_unit = read_unit(target, count_units(target) - 1);
        let mut index = start;

        while index > stop {
            if read_unit(text, index) != last_unit {
                index -= 1;
                continue;
            }

            let candidate_start = index - count_units(target) + 1;

            index -= 1;
            if (0..count_units(target) - 1).rev().all(|offset| {
                read_unit(text, candidate_start + offset) == read_unit(target, offset)
            }) {
                return candidate_start;
            }
        }

        -1
    }

    pub(super) fn last_index_of(
        &self,
        text: &[u16],
        target: &[u16],
        mut start: isize,
        mut length: isize,
        target_key: &mut [u8; 4],
        context: &mut Context,
    ) -> isize {
        let origin = start;
        let mut i = 0;

        while i < count_units(target) && self.is_ignorable(read_unit(target, i)) {
            i += 1;
        }

        if i == count_units(target) {
            if !target.contains(&0) {
                return start;
            }

            return Self::last_index_of_ordinal(text, target, start, length);
        }

        let contraction = self.find_contraction(target, i, count_units(target) - i);
        let replacement = contraction.and_then(|contraction| contraction.replacement.as_deref());
        let mut skip_level4 = true;
        let mut first_code_point = -1;

        if replacement.is_none() {
            if let Some(contraction) = contraction {
                *target_key = contraction.sort_key.expect("a sort key");
            } else {
                first_code_point = read_unit(target, i);
                target_key[0] = self.category(first_code_point);
                target_key[1] = self.level1(first_code_point);
                target_key[2] = self.resolve_level2(first_code_point, Extender::None);
                target_key[3] = self.level3(first_code_point);
                skip_level4 = !has_special_weight(first_code_point);
            }

            i += 1;
            while i < count_units(target) && self.category(read_unit(target, i)) == 1 {
                if target_key[2] == 0 {
                    target_key[2] = 2;
                }

                target_key[2] = target_key[2]
                    .wrapping_add(self.resolve_level2(read_unit(target, i), Extender::None));
                i += 1;
            }
        }

        loop {
            let index = match replacement {
                None => self.last_index_of_sort_key(
                    text,
                    start,
                    origin,
                    length,
                    *target_key,
                    first_code_point,
                    skip_level4,
                    context,
                ),
                Some(replacement) => {
                    self.last_index_of(text, replacement, start, length, target_key, context)
                }
            };

            if index < 0 {
                return -1;
            }

            length -= start - index;
            start = index;
            if self.is_prefix(text, target, index, origin - index + 1, false, context) {
                let mut match_index = index;

                while match_index < origin && self.is_ignorable(read_unit(text, match_index)) {
                    match_index += 1;
                }

                return match_index;
            }

            let step_length = self
                .find_contraction(text, index, origin - index + 1)
                .map_or(1, |contraction| count_units(&contraction.source));

            start -= step_length;
            length -= step_length;
            if length <= 0 {
                return -1;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn last_index_of_sort_key(
        &self,
        text: &[u16],
        start: isize,
        origin: isize,
        length: isize,
        sort_key: [u8; 4],
        target: i32,
        skip_level4: bool,
        context: &mut Context,
    ) -> isize {
        let end = start - length;
        let mut index = start;

        while index > end {
            let match_start = index;

            if self.matches_backward(
                text,
                &mut index,
                end,
                origin,
                target,
                sort_key,
                skip_level4,
                context,
            ) {
                return match_start;
            }
        }

        -1
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn matches_backward(
        &self,
        text: &[u16],
        index: &mut isize,
        end: isize,
        origin: isize,
        target: i32,
        sort_key: [u8; 4],
        skip_level4: bool,
        context: &mut Context,
    ) -> bool {
        let unit = read_unit(text, *index);

        if has_flag(context.always_match_flags.as_ref(), unit) {
            return true;
        }

        if has_flag(context.never_match_flags.as_ref(), unit) {
            *index -= 1;

            return false;
        }

        let extender = extender_type(unit);
        let mut contraction = None;
        let is_match = self.matches_backward_core(
            text,
            index,
            end,
            origin,
            target,
            sort_key,
            skip_level4,
            extender,
            &mut contraction,
            context,
        );

        if contraction.is_none() && extender == Extender::None {
            let flags = if is_match {
                context.always_match_flags.as_mut()
            } else {
                context.never_match_flags.as_mut()
            };

            set_flag(flags, unit);
        }

        is_match
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn matches_backward_core<'t>(
        &'t self,
        text: &[u16],
        index: &mut isize,
        end: isize,
        origin: isize,
        target: i32,
        sort_key: [u8; 4],
        skip_level4: bool,
        extender: Extender,
        contraction: &mut Option<&'t Contraction>,
        context: &mut Context,
    ) -> bool {
        let position = *index;
        let mut code_point = -1;

        if extender != Extender::None {
            let mut diacritic = 0;
            let mut scan_index = *index;
            let (base, category) = loop {
                if scan_index < 0 {
                    return false;
                }

                if !self.is_ignorable(read_unit(text, scan_index)) {
                    let base = read_unit(text, scan_index);
                    let category = self.category(base);

                    if category != 1 {
                        break (base, category);
                    }

                    diacritic = self.resolve_level2(base, Extender::None);
                }

                scan_index -= 1;
            };

            code_point = self.filter_extender(base, extender);
            context.buffer1[0] = category;
            context.buffer1[1] = self.level1(code_point);
            context.buffer1[2] = self.resolve_level2(code_point, extender);
            context.buffer1[3] = self.level3(code_point);
            if extender != Extender::Conditional && diacritic != 0 {
                context.buffer1[2] = if context.buffer1[2] == 0 {
                    diacritic.wrapping_add(2)
                } else {
                    diacritic
                };
            }

            *index -= 1;
        }

        if extender == Extender::None {
            *contraction = self.find_tail_contraction(text, *index, end);
        }

        if let Some(matched_contraction) = *contraction {
            *index -= count_units(&matched_contraction.source);
            if !skip_level4 {
                return false;
            }

            let Some(_) = matched_contraction.sort_key else {
                let replacement = matched_contraction
                    .replacement
                    .as_deref()
                    .expect("a replacement");
                let last_index = count_units(replacement) - 1;

                return self.last_index_of_sort_key(
                    replacement,
                    last_index,
                    last_index,
                    count_units(replacement),
                    sort_key,
                    target,
                    skip_level4,
                    context,
                ) >= 0;
            };

            context.buffer1 = sort_key;
            context.prev_code = -1;
            context.prev_sort_key = true;
        } else if extender == Extender::None {
            code_point = read_unit(text, *index);
            *index -= 1;
            context.buffer1[0] = self.category(code_point);

            let mut is_different = false;

            if context.buffer1[0] == sort_key[0] {
                context.buffer1[1] = self.level1(code_point);
            } else {
                is_different = true;
            }

            if context.buffer1[1] == sort_key[1] {
                context.buffer1[2] = self.resolve_level2(code_point, extender);
            } else {
                is_different = true;
            }

            if is_different {
                return false;
            }

            context.buffer1[3] = self.level3(code_point);
            if context.buffer1[0] != 1 {
                context.prev_code = code_point;
            }
        }

        if extender == Extender::None {
            let mut next_index = position + 1;

            while next_index < origin && self.category(read_unit(text, next_index)) == 1 {
                if context.buffer1[2] == 0 {
                    context.buffer1[2] = 2;
                }

                context.buffer1[2] = context.buffer1[2]
                    .wrapping_add(self.resolve_level2(read_unit(text, next_index), Extender::None));
                next_index += 1;
            }
        }

        Self::matches_primitive(
            context.buffer1,
            code_point,
            extender,
            sort_key,
            target,
            skip_level4,
        )
    }

    pub(super) fn matches_primitive(
        source: [u8; 4],
        code_point: i32,
        extender: Extender,
        target: [u8; 4],
        target_code_point: i32,
        skip_level4: bool,
    ) -> bool {
        if source != target {
            return false;
        }

        if skip_level4 && (code_point < 0 || !has_special_weight(code_point)) {
            return true;
        }

        if skip_level4 || extender == Extender::Conditional {
            return false;
        }

        is_japanese_small_letter(code_point) == is_japanese_small_letter(target_code_point)
            && dash_type(extender) == dash_type(Extender::None)
            && is_hiragana(code_point) == is_hiragana(target_code_point)
            && is_half_width_kana(code_point) == is_half_width_kana(target_code_point)
    }
}

pub(super) fn count_units(units: &[u16]) -> isize {
    isize::try_from(units.len()).expect("a .NET string length")
}

pub(super) fn read_unit(units: &[u16], index: isize) -> i32 {
    i32::from(units[usize::try_from(index).expect("a position in the text")])
}
