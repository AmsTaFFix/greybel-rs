use greybel_core::{Dialect, Lexer, TokenStream, Version};

use crate::support::lexer_stream::{RESTORE_SOURCE, create_mid_stream_snapshot, read_values};

#[test]
fn should_read_the_first_tokens_from_a_new_stream() {
    let lexer = Lexer::new("a = b + c", Dialect::MiniScript, Version::Latest);
    let mut first_stream = TokenStream::new();

    let token_values = read_values(&lexer, &mut first_stream, 3);

    assert_eq!(token_values, ["a", "=", "b"]);
}

#[test]
fn should_start_a_second_stream_at_the_beginning() {
    let lexer = Lexer::new("a = b + c", Dialect::MiniScript, Version::Latest);
    let mut first_stream = TokenStream::new();
    let mut second_stream = TokenStream::new();

    read_values(&lexer, &mut first_stream, 3);

    let token_values = read_values(&lexer, &mut second_stream, 1);

    assert_eq!(token_values, ["a"]);
}

#[test]
fn should_continue_the_first_stream_where_it_stopped() {
    let lexer = Lexer::new("a = b + c", Dialect::MiniScript, Version::Latest);
    let mut first_stream = TokenStream::new();
    let mut second_stream = TokenStream::new();

    read_values(&lexer, &mut first_stream, 3);
    read_values(&lexer, &mut second_stream, 1);

    let token_values = read_values(&lexer, &mut first_stream, 2);

    assert_eq!(token_values, ["+", "c"]);
}

#[test]
fn should_continue_the_second_stream_where_it_stopped() {
    let lexer = Lexer::new("a = b + c", Dialect::MiniScript, Version::Latest);
    let mut first_stream = TokenStream::new();
    let mut second_stream = TokenStream::new();

    read_values(&lexer, &mut first_stream, 3);
    read_values(&lexer, &mut second_stream, 1);
    read_values(&lexer, &mut first_stream, 2);

    let token_values = read_values(&lexer, &mut second_stream, 2);

    assert_eq!(token_values, ["=", "b"]);
}

#[test]
fn should_collect_lexer_errors_past_the_snapshot() {
    let lexer = Lexer::new(RESTORE_SOURCE, Dialect::MiniScript, Version::Latest);
    let mut stream = TokenStream::new_unsafe();

    read_values(&lexer, &mut stream, 2);

    let error_count = stream.errors().len();

    read_values(&lexer, &mut stream, 4);

    assert!(stream.errors().len() > error_count);
}

#[test]
fn should_restore_the_token_and_errors_of_the_snapshot() {
    let lexer = Lexer::new(RESTORE_SOURCE, Dialect::MiniScript, Version::Latest);
    let (mut stream, snapshot, error_count, _) = create_mid_stream_snapshot(&lexer);

    stream.restore(snapshot);

    assert_eq!(stream.current().value(lexer.source()), "=");
    assert_eq!(stream.errors().len(), error_count);
}

#[test]
fn should_resume_from_a_restored_snapshot() {
    let lexer = Lexer::new(RESTORE_SOURCE, Dialect::MiniScript, Version::Latest);
    let (mut stream, snapshot, _, upcoming_values) = create_mid_stream_snapshot(&lexer);

    stream.restore(snapshot);

    let token_values = read_values(&lexer, &mut stream, 4);

    assert_eq!(token_values, upcoming_values);
}
