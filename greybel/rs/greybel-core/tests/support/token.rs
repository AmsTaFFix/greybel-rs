use greybel_core::lexer::token::AnyToken;
use greybel_core::{Dialect, Keyword, Lexer, Punct, Token, TokenStream, Version};

pub fn lex_all(source: &str) -> Vec<AnyToken> {
    let lexer = Lexer::new(source, Dialect::MiniScript, Version::Latest);
    let mut stream = TokenStream::new_unsafe();
    let mut tokens = Vec::new();

    loop {
        lexer
            .advance(&mut stream)
            .expect("an unsafe lexer does not fail");

        let token = *stream.current();
        let eof = token.is_eof();

        tokens.push(token);
        if eof {
            break;
        }
    }

    tokens
}

pub fn assert_agrees(token: &AnyToken, source: &str) {
    let dynamic_token: &dyn Token = token.as_token();

    assert_eq!(token.kind(), dynamic_token.kind(), "{token:?}");
    assert_eq!(token.span(), dynamic_token.span(), "{token:?}");
    assert_eq!(token.keyword(), dynamic_token.keyword(), "{token:?}");
    assert_eq!(token.punct(), dynamic_token.punct(), "{token:?}");
    assert_eq!(token.is_eof(), dynamic_token.is_eof(), "{token:?}");
    assert_eq!(token.is_eol(), dynamic_token.is_eol(), "{token:?}");
    assert_eq!(token.is_comment(), dynamic_token.is_comment(), "{token:?}");
    assert_eq!(
        token.is_identifier(),
        dynamic_token.is_identifier(),
        "{token:?}"
    );
    assert_eq!(
        token.as_identifier().map(|t| t.name(source)),
        dynamic_token.as_identifier().map(|t| t.name(source)),
        "{token:?}"
    );
    for keyword in [Keyword::If, Keyword::EndIf, Keyword::Not] {
        assert_eq!(token.is_keyword(keyword), dynamic_token.is_keyword(keyword));
    }

    for punct in [Punct::LParen, Punct::Equal, Punct::Dot] {
        assert_eq!(token.is_punct(punct), dynamic_token.is_punct(punct));
    }
}
