pub(super) fn has_special_weight(code_point: i32) -> bool {
    let code_point = code_point as u16;

    if code_point < 0x3041 {
        return false;
    }

    if (0xFF66..0xFF9E).contains(&code_point) {
        return true;
    }

    if code_point >= 0x3300 {
        return false;
    }

    if code_point < 0x309D {
        return code_point < 0x3099;
    }

    if code_point < 0x3100 {
        return code_point != 0x30FB;
    }

    if code_point < 0x32D0 {
        return false;
    }

    code_point < 0x32FF
}

pub(super) fn is_half_width_kana(code_point: i32) -> bool {
    (0xFF66..=0xFF9D).contains(&(code_point as u16))
}

pub(super) fn is_hiragana(code_point: i32) -> bool {
    (0x3041..=0x3094).contains(&(code_point as u16))
}

pub(super) fn is_japanese_small_letter(code_point: i32) -> bool {
    let code_point = code_point as u16;

    if (0xFF67..=0xFF6F).contains(&code_point) {
        return true;
    }

    code_point > 0x3040
        && matches!(
            code_point,
            0x3041
                | 0x3043
                | 0x3045
                | 0x3047
                | 0x3049
                | 0x3063
                | 0x3083
                | 0x3085
                | 0x3087
                | 0x308E
                | 0x30A1
                | 0x30A3
                | 0x30A5
                | 0x30A7
                | 0x30A9
                | 0x30C3
                | 0x30E3
                | 0x30E5
                | 0x30E7
                | 0x30EE
                | 0x30F5
                | 0x30F6
        )
}
