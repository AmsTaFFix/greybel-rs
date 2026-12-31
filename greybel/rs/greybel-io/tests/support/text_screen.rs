use greybel_io::{PrintOptions, TextScreen};

pub fn print(screen: &mut TextScreen, text: &str, replace: bool) {
    screen.print(
        text,
        PrintOptions {
            new_line: true,
            replace,
        },
    );
}
