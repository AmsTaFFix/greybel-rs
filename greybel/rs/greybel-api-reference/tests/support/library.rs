use super::reader::{Link, Section, Span};
use super::reference::{collect_spans, find_member};

pub fn find_link<'a>(spans: &[&'a Span], text: &str) -> Option<&'a Link> {
    spans
        .iter()
        .find(|span| span.text == text)
        .unwrap_or_else(|| panic!("no span {text}: {spans:?}"))
        .link
        .as_ref()
}

pub fn collect_member_spans<'a>(section: &'a Section, name: &str) -> Vec<&'a Span> {
    collect_spans(&find_member(section, name).description)
}
