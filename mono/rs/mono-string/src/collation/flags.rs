fn locate_flag(unit: i32) -> Option<(usize, u8)> {
    let unit = usize::try_from(unit).ok().filter(|&unit| unit < 128)?;

    Some((unit / 8, 1 << (unit % 8)))
}

pub(super) fn has_flag(flags: Option<&[u8; 16]>, unit: i32) -> bool {
    flags.is_some_and(|flags| {
        locate_flag(unit).is_some_and(|(byte_index, bit)| flags[byte_index] & bit != 0)
    })
}

pub(super) fn set_flag(flags: Option<&mut [u8; 16]>, unit: i32) {
    if let (Some(flags), Some((byte_index, bit))) = (flags, locate_flag(unit)) {
        flags[byte_index] |= bit;
    }
}

pub(super) fn compare_flag_pair(first: bool, second: bool) -> i32 {
    match (first, second) {
        (true, false) => 1,
        (false, true) => -1,
        _ => 0,
    }
}
