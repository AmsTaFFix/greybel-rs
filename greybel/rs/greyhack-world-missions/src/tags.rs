//! Grey Hack `ProcMissionBuilder.Add*TagMap`/`Generate*TagMap` and the random values they use.

use greyhack_behaviour::{
    ALPHANUMERIC, Gender, LOCAL_RANGES, SECONDS_PER_DAY, START_DATE, Word, format_file_date,
    is_group_reserved_ip, parse_date,
};
use mono_random::Random;

use super::model::TagMap;

/// `System.Random.Next(min, max)`.
pub fn generate_in_range(random: &mut Random, min: i32, max: i32) -> i32 {
    if max <= min {
        min
    } else {
        min + i32::try_from(
            random.next_below(usize::try_from(max - min).expect("the tag range is positive")),
        )
        .expect("value fits the target integer type")
    }
}

/// `WordGenerator.GetNextWord`.
pub fn generate_word(word: Word, random: &mut Random) -> String {
    let text = word.generate_with_index(|length| random.next_below(length));

    if word == Word::Password && random.next_below(2) == 1 {
        text.to_lowercase()
    } else {
        text
    }
}

/// Grey Hack `WordGenerator.GetNombre`.
pub fn generate_first_name(random: &mut Random) -> String {
    let gender = if random.next_double() > 0.5 {
        Gender::Female
    } else {
        Gender::Male
    };

    gender.select_first_name(|length| random.next_below(length))
}

/// `IP.GetRandomPublicIP`.
pub fn generate_public_ip(random: &mut Random) -> String {
    loop {
        let first = generate_in_range(random, 1, 256);
        let second = generate_in_range(random, 0, 256);
        let third = generate_in_range(random, 0, 256);
        let fourth = generate_in_range(random, 1, 255);
        let address = format!("{first}.{second}.{third}.{fourth}");

        if !is_group_reserved_ip(&address) {
            return address;
        }
    }
}

/// `IP.GetRandomLocalIP`.
pub fn generate_local_ip(random: &mut Random) -> String {
    let range = LOCAL_RANGES[random.next_below(LOCAL_RANGES.len())];
    let third = generate_in_range(random, 0, 26);
    let fourth = generate_in_range(random, 2, 21);

    format!("{range}.{third}.{fourth}")
}

/// `ProcMissionBuilder.GenerateRandomAlphaNumeric`.
pub fn generate_alphanumeric(random: &mut Random, length: usize) -> String {
    (0..length)
        .map(|_| char::from(ALPHANUMERIC[random.next_below(ALPHANUMERIC.len())]))
        .collect()
}

fn insert_tag(tags: &mut TagMap, key: &str, value: &impl ToString) {
    tags.insert(key.to_owned(), value.to_string());
}

/// `ProcMissionBuilder.AddTransferBalanceTags`.
pub fn add_transfer_balance_tags(tags: &mut TagMap, random: &mut Random) {
    for letter in ['A', 'B', 'C'] {
        let start = generate_in_range(random, 10, 31);
        let inflow = generate_in_range(random, 10, 31);
        let end = generate_in_range(random, 1, 11);
        let extra_outflow = if letter == 'B' {
            generate_in_range(random, 1, 10)
        } else {
            0
        };

        insert_tag(tags, &format!("$TRANSFER_OPENING_{letter}"), &start);
        insert_tag(tags, &format!("$TRANSFER_INCOMING_{letter}"), &inflow);
        insert_tag(
            tags,
            &format!("$TRANSFER_RECORDED_{letter}"),
            &(start + inflow - end - extra_outflow),
        );
        insert_tag(tags, &format!("$TRANSFER_CLOSING_{letter}"), &end);
    }
}

/// `ProcMissionBuilder.AddSplitPaymentTags`.
pub fn add_split_payment_tags(tags: &mut TagMap, random: &mut Random) {
    let total = generate_in_range(random, 40, 151) * 10;
    let fee = generate_in_range(random, 1, 7) * 5;

    insert_tag(tags, "$SPLIT_PAYMENT_TOTAL", &total);
    insert_tag(tags, "$SPLIT_PAYMENT_FEE", &fee);

    for (index, amount) in [total, total - 2 * fee, total - fee]
        .into_iter()
        .enumerate()
    {
        let first = generate_in_range(random, 1, amount);
        let letter =
            char::from(b'A' + u8::try_from(index).expect("value fits the target integer type"));

        insert_tag(tags, &format!("$SPLIT_PAYMENT_FIRST_{letter}"), &first);
        insert_tag(
            tags,
            &format!("$SPLIT_PAYMENT_SECOND_{letter}"),
            &(amount - first),
        );
    }
}

/// `ProcMissionBuilder.AddBlockCoverageTags`.
pub fn add_block_coverage_tags(tags: &mut TagMap, random: &mut Random) {
    let first = generate_in_range(random, 3, 9);
    let second = generate_in_range(random, 3, 9);
    let third = generate_in_range(random, 3, 9);
    let total = first + second + third;
    let overlap_first = generate_in_range(random, 1, first.min(second));
    let overlap_second = generate_in_range(random, 1, second.min(third));
    let format_range = |start: i32, count: i32| format!("{start}-{}", start + count - 1);
    let first_range = format_range(0, first);
    let second_range = format_range(first, second);
    let third_range = format_range(first + second, third);

    insert_tag(tags, "$BLOCK_COVERAGE_TOTAL", &total);
    insert_tag(tags, "$BLOCK_COVERAGE_LAST", &(total - 1));
    insert_tag(
        tags,
        "$BLOCK_COVERAGE_RANGES_A",
        &[
            first_range.clone(),
            format_range(first - overlap_first, second),
            third_range.clone(),
        ]
        .join(", "),
    );
    insert_tag(
        tags,
        "$BLOCK_COVERAGE_RANGES_B",
        &[
            third_range.clone(),
            first_range.clone(),
            second_range.clone(),
        ]
        .join(", "),
    );
    insert_tag(
        tags,
        "$BLOCK_COVERAGE_RANGES_C",
        &[
            first_range,
            second_range,
            format_range(first + second - overlap_second, third),
        ]
        .join(", "),
    );
}

/// `ProcMissionBuilder.AddDigitChecksumTags`.
pub fn add_digit_checksum_tags(tags: &mut TagMap, random: &mut Random) {
    let mut digits: Vec<u8> = format!("{:05}", generate_in_range(random, 0, 100_000)).into_bytes();
    let sum: u32 = digits.iter().map(|digit| u32::from(digit - b'0')).sum();

    insert_tag(tags, "$DIGIT_CODE", &String::from_utf8_lossy(&digits));
    insert_tag(tags, "$DIGIT_CHECKSUM", &(sum % 10));

    let position = random.next_below(digits.len());
    let digit = u32::from(digits[position] - b'0');

    digits[position] = b'?';
    insert_tag(tags, "$DIGIT_PARTIAL", &String::from_utf8_lossy(&digits));

    let first =
        u32::try_from(generate_in_range(random, 1, 10)).expect("the positive tag value fits");
    let mut second =
        u32::try_from(generate_in_range(random, 1, 9)).expect("the positive tag value fits");

    if second >= first {
        second += 1;
    }

    digits[position] = b'0' + ((digit + first) % 10) as u8;
    insert_tag(tags, "$DIGIT_DECOY1", &String::from_utf8_lossy(&digits));
    digits[position] = b'0' + ((digit + second) % 10) as u8;
    insert_tag(tags, "$DIGIT_DECOY2", &String::from_utf8_lossy(&digits));
}

/// Grey Hack `ProcMissionBuilder.AddFileTimelineTags` (`Clock.GetInitialDateTime`).
pub fn add_file_timeline_tags(tags: &mut TagMap, random: &mut Random) {
    let midnight = parse_date(&format!(
        "{} - 00:00",
        START_DATE
            .split_once(" - ")
            .map_or(START_DATE, |(date, _)| date)
    ));
    let first = midnight
        - u64::try_from(generate_in_range(random, 1, 31)).expect("the positive tag value fits")
            * SECONDS_PER_DAY
        + u64::try_from(generate_in_range(random, 360, 960)).expect("the positive tag value fits")
            * 60;
    let second = first
        + u64::try_from(generate_in_range(random, 20, 61)).expect("the positive tag value fits")
            * 60;
    let third = second
        + u64::try_from(generate_in_range(random, 5, 26)).expect("the positive tag value fits")
            * 60;
    let fourth = third
        + u64::try_from(generate_in_range(random, 5, 31)).expect("the positive tag value fits")
            * 60;
    let fifth = fourth
        + u64::try_from(generate_in_range(random, 10, 61)).expect("the positive tag value fits")
            * 60;

    insert_tag(tags, "$FILE_TIMELINE_START_A", &format_file_date(first));
    insert_tag(tags, "$FILE_TIMELINE_START_B", &format_file_date(second));
    insert_tag(tags, "$FILE_TIMELINE_TIMESTAMP", &format_file_date(third));
    insert_tag(
        tags,
        "$FILE_TIMELINE_PASSWORD",
        &format_numeric_date(third, true),
    );
    insert_tag(
        tags,
        "$FILE_TIMELINE_COVER_DATE",
        &format_numeric_date(third - SECONDS_PER_DAY, false),
    );
    insert_tag(tags, "$FILE_TIMELINE_START_C", &format_file_date(fourth));
    insert_tag(tags, "$FILE_TIMELINE_COPY", &format_file_date(fifth));
}

/// `DateTime.ToString("yyyyMMddHHmm")`, or `"yyyyMMdd"` without the time.
fn format_numeric_date(seconds: u64, with_time: bool) -> String {
    let (year, month, day) = greyhack_behaviour::date_parts(seconds);
    let within_day = seconds % SECONDS_PER_DAY;

    if with_time {
        format!(
            "{year:04}{month:02}{day:02}{:02}{:02}",
            within_day / 3_600,
            (within_day % 3_600) / 60
        )
    } else {
        format!("{year:04}{month:02}{day:02}")
    }
}

/// `ProcMissionBuilder.AddRevisionBoundaryTags`.
pub fn add_revision_boundary_tags(tags: &mut TagMap, random: &mut Random) {
    let first = generate_in_range(random, 100, 969);
    let last = first + 31;
    let change = generate_in_range(random, first + 1, last);

    insert_tag(tags, "$REVISION_FIRST", &first);
    insert_tag(tags, "$REVISION_LAST", &last);
    insert_tag(tags, "$REVISION_CHANGE", &change);
}

/// `ProcMissionBuilder.GenerateClockOffsetTags`.
pub fn generate_clock_offset_tags(random: &mut Random) -> TagMap {
    let offset = generate_in_range(random, 3, 13);
    let reference = generate_in_range(random, 480, 840);
    let event = generate_in_range(random, reference + 60, 1380);
    let format_time = |minutes: i32| format!("{:02}:{:02}", minutes / 60, minutes % 60);
    let mut tags = TagMap::new();

    insert_tag(&mut tags, "$CLOCK_REFERENCE_LOCAL", &format_time(reference));
    insert_tag(
        &mut tags,
        "$CLOCK_REFERENCE_SERVER",
        &format_time(reference + offset),
    );
    insert_tag(&mut tags, "$CLOCK_EVENT_LOCAL", &format_time(event));
    insert_tag(
        &mut tags,
        "$CLOCK_EVENT_SERVER",
        &format_time(event + offset),
    );
    insert_tag(
        &mut tags,
        "$CLOCK_EVENT_MINUS_OFFSET",
        &format_time(event - offset),
    );
    insert_tag(
        &mut tags,
        "$CLOCK_EVENT_DOUBLE_OFFSET",
        &format_time(event + 2 * offset),
    );

    tags
}

/// `ProcMissionBuilder.GenerateOctetPermutationTags`.
pub fn generate_octet_permutation_tags(random: &mut Random) -> TagMap {
    let mut order = [0_usize, 1, 2, 3];

    loop {
        for position in (1..order.len()).rev() {
            let swap_index = random.next_below(position + 1);

            order.swap(position, swap_index);
        }

        if order != [0, 1, 2, 3] {
            break;
        }
    }

    let example = loop {
        let address = generate_local_ip(random);
        let octets: Vec<String> = address.split('.').map(str::to_owned).collect();
        let mut unique_octets = octets.clone();

        unique_octets.sort();
        unique_octets.dedup();

        if unique_octets.len() == 4 {
            break octets;
        }
    };
    let mut tags = TagMap::new();

    insert_tag(&mut tags, "$OCTET_EXAMPLE_IP", &example.join("."));

    for (index, octet) in order.iter().enumerate() {
        let letter =
            char::from(b'A' + u8::try_from(index).expect("value fits the target integer type"));

        insert_tag(&mut tags, &format!("$OCTET_INDEX_{letter}"), octet);
        insert_tag(
            &mut tags,
            &format!("$OCTET_EXAMPLE_{letter}"),
            &example[*octet],
        );
    }

    tags
}
