use greybel_core::{Dialect, Keyword, Lexer, Version};

pub fn lex_keywords(source: &str) -> Result<Vec<Keyword>, String> {
    let lexer = Lexer::new(source, Dialect::MiniScript, Version::Latest);
    let mut found_keywords = Vec::new();

    for token in lexer.tokens() {
        let token = token.map_err(|error| error.message())?;

        found_keywords.extend(token.keyword());
    }

    Ok(found_keywords)
}
