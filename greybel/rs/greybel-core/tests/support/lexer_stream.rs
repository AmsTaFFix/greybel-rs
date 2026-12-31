use greybel_core::lexer::TokenSnapshot;
use greybel_core::{Lexer, TokenStream};

pub const RESTORE_SOURCE: &str = "a = .5. b c d";

pub fn read_values(lexer: &Lexer<'_>, stream: &mut TokenStream, count: usize) -> Vec<String> {
    (0..count)
        .map(|_| {
            lexer.advance(stream).unwrap();

            stream.current().value(lexer.source()).into_owned()
        })
        .collect()
}

pub fn create_mid_stream_snapshot(
    lexer: &Lexer<'_>,
) -> (TokenStream, TokenSnapshot, usize, Vec<String>) {
    let mut stream = TokenStream::new_unsafe();

    read_values(lexer, &mut stream, 2);

    let snapshot = stream.snapshot();
    let error_count = stream.errors().len();
    let upcoming_values = read_values(lexer, &mut stream, 4);

    (stream, snapshot, error_count, upcoming_values)
}
