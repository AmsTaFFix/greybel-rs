#[derive(Debug)]
pub(super) struct Contraction {
    pub(super) index: usize,
    pub(super) source: Vec<u16>,
    pub(super) replacement: Option<Vec<u16>>,
    pub(super) sort_key: Option<[u8; 4]>,
}

pub(super) fn parse_contractions(tailoring: &[u16], length: usize) -> Vec<Contraction> {
    let read_text = |start: usize| -> (Vec<u16>, usize) {
        let end = start
            + tailoring[start..]
                .iter()
                .position(|&unit| unit == 0)
                .expect("NUL");

        (tailoring[start..end].to_vec(), end)
    };
    let mut contractions = Vec::new();
    let mut index = 0;

    while index < length {
        match tailoring[index] {
            1 => {
                let (source, end) = read_text(index + 1);
                let mut sort_key = [0; 4];

                for (slot, &unit) in sort_key.iter_mut().zip(&tailoring[end + 1..end + 5]) {
                    *slot = unit as u8;
                }

                contractions.push(Contraction {
                    index: contractions.len(),
                    source,
                    replacement: None,
                    sort_key: Some(sort_key),
                });
                index = end + 6;
            }
            2 => index += 3,
            3 => {
                let (source, end) = read_text(index + 1);
                let (replacement, end) = read_text(end + 1);

                contractions.push(Contraction {
                    index: contractions.len(),
                    source,
                    replacement: Some(replacement),
                    sort_key: None,
                });
                index = end + 1;
            }
            other => panic!("collation tailoring table is broken: entry {other} index {index}"),
        }
    }

    contractions.sort_by(|a, b| a.source.cmp(&b.source).then(a.index.cmp(&b.index)));

    contractions
}
