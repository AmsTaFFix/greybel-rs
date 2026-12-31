use std::fmt::Display;

pub fn to_display_text<T: Display>(ty: Option<&T>) -> Option<String> {
    ty.as_ref().map(ToString::to_string)
}
