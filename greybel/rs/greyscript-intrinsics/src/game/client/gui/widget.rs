use greybel_interpreter::Value;
use greybel_io::GuiWidget;
use mono_number::NumberStyles;

pub(crate) trait WidgetBehaviour: Copy {
    fn has_text(self) -> bool;
    fn has_value(self) -> bool;
    fn has_items(self) -> bool;
    fn is_container(self) -> bool;
    /// Whether events include the widget's value.
    fn reports_value(self) -> bool;
    fn is_text_value(self) -> bool;
    fn is_single_line(self) -> bool;
    /// The capacity reserved against the window's input text.
    fn text_capacity(self) -> i64;
    fn has_rows(self) -> bool;
    fn has_color(self) -> bool;
    fn is_interactive(self) -> bool;
    /// `GuiState.RawValue`: a script value as the stored string, or `None` for the wrong type.
    fn read_raw_value(self, value: &Value) -> Option<String>;
    /// `GuiState.IsValidValue`.
    fn is_valid_value(self, item_count: usize, value: &str) -> bool;
}

impl WidgetBehaviour for GuiWidget {
    fn has_text(self) -> bool {
        matches!(self, Self::Label | Self::Button | Self::Checkbox)
    }

    fn has_value(self) -> bool {
        self.reports_value() || self == Self::Progress
    }

    fn has_items(self) -> bool {
        matches!(self, Self::Dropdown | Self::List)
    }

    fn is_container(self) -> bool {
        matches!(self, Self::Row | Self::Column)
    }

    fn reports_value(self) -> bool {
        self.is_text_value() || self == Self::Checkbox || self.has_items()
    }

    fn is_text_value(self) -> bool {
        self.is_single_line() || self == Self::TextArea
    }

    fn is_single_line(self) -> bool {
        matches!(self, Self::Input | Self::Password)
    }

    fn text_capacity(self) -> i64 {
        match self {
            Self::TextArea => ValueLimit::TEXT_AREA,
            _ if self.is_single_line() => ValueLimit::SINGLE_LINE,
            _ => 0,
        }
    }

    fn has_rows(self) -> bool {
        matches!(self, Self::List | Self::TextArea)
    }

    fn has_color(self) -> bool {
        matches!(self, Self::Button | Self::Progress) || self.is_container()
    }

    fn is_interactive(self) -> bool {
        self == Self::Button || self.reports_value()
    }

    fn read_raw_value(self, value: &Value) -> Option<String> {
        if self.is_text_value() {
            return value.as_str().map(str::to_owned);
        }

        let number = value.as_number()?;

        if self == Self::Checkbox {
            return Some(if number == 0.0 { "0" } else { "1" }.to_owned());
        }

        mono_number::format_f64(number, "R").ok()
    }

    fn is_valid_value(self, item_count: usize, value: &str) -> bool {
        let item_count = i64::try_from(item_count).unwrap_or(i64::MAX);

        match self {
            Self::Input | Self::Password => {
                ValueLimit::count_units(value) <= ValueLimit::SINGLE_LINE
                    && !value.contains(['\n', '\r'])
            }
            Self::TextArea => ValueLimit::count_units(value) <= ValueLimit::TEXT_AREA,
            Self::Checkbox => value == "0" || value == "1",
            Self::Dropdown => mono_number::parse_i32(value, NumberStyles::empty())
                .is_some_and(|index| i64::from(index) < item_count.max(1)),
            Self::List => mono_number::parse_i32(value, NumberStyles::ALLOW_LEADING_SIGN)
                .is_some_and(|index| index >= -1 && i64::from(index) < item_count),
            Self::Progress => mono_number::parse_f64(value, NumberStyles::FLOAT)
                .is_some_and(|progress| (0.0..=1.0).contains(&progress)),
            _ => false,
        }
    }
}

/// Value limits of `GuiState`, and .NET string lengths.
pub(crate) struct ValueLimit;

impl ValueLimit {
    pub(crate) const SINGLE_LINE: i64 = 256;
    pub(crate) const TEXT_AREA: i64 = 2000;

    /// `string.Length`: UTF-16 units.
    pub(crate) fn count_units(text: &str) -> i64 {
        i64::try_from(text.encode_utf16().count()).unwrap_or(i64::MAX)
    }

    /// `ValNumber.IntValue`, `(int)value`: truncates; NaN and values outside `int` give `int.MinValue`, as Mono's
    /// x86-64 conversion does.
    pub(crate) fn to_int(value: f64) -> i32 {
        let integer_part = value.trunc();

        if integer_part.is_nan()
            || integer_part < f64::from(i32::MIN)
            || integer_part > f64::from(i32::MAX)
        {
            i32::MIN
        } else {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "integer_part is integral and within the i32 range"
            )]
            let value = integer_part as i32;

            value
        }
    }
}
