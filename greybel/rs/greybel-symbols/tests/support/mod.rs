pub fn parse_texts<S: Copy>(
    symbols: &[S],
    text: fn(S) -> &'static str,
    parse: fn(&str) -> Option<S>,
) -> Vec<Option<S>> {
    symbols.iter().map(|&symbol| parse(text(symbol))).collect()
}
