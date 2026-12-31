#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureSet {
    spans: Vec<Option<(usize, usize)>>,
}

impl CaptureSet {
    pub fn new(group_count: usize) -> Self {
        Self {
            spans: vec![None; group_count],
        }
    }

    pub fn set(&mut self, index: usize, start: usize, end: usize) {
        self.spans[index] = Some((start, end));
    }

    pub fn restore(&mut self, index: usize, span: Option<(usize, usize)>) {
        self.spans[index] = span;
    }

    pub fn clear(&mut self) {
        self.spans.fill(None);
    }

    pub fn span(&self, index: usize) -> Option<(usize, usize)> {
        self.spans.get(index).copied().flatten()
    }

    pub fn value<'t>(&self, input: &'t str, index: usize) -> Option<&'t str> {
        self.span(index).map(|(start, end)| &input[start..end])
    }

    pub fn expand(&self, template: &str, input: &str, output: &mut String) {
        let mut remainder = template;

        while let Some(dollar) = remainder.find('$') {
            output.push_str(&remainder[..dollar]);
            remainder = &remainder[dollar..];

            if let Some(tail) = remainder.strip_prefix("$$") {
                output.push('$');
                remainder = tail;
                continue;
            }

            let Some(brace_end) = remainder.find('}') else {
                output.push_str(remainder);

                return;
            };
            let index = remainder[2..brace_end]
                .parse()
                .expect("replacement templates contain group indices");

            if let Some(value) = self.value(input, index) {
                output.push_str(value);
            }

            remainder = &remainder[brace_end + 1..];
        }

        output.push_str(remainder);
    }
}
