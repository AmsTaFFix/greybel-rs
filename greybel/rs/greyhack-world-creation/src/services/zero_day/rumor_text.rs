use greyhack_behaviour::Rng;
use greyhack_world_assets::GameTextTable;

pub(crate) fn game_text(key: &str) -> String {
    GameTextTable::english().get(key).unwrap_or(key).to_owned()
}

pub(crate) fn conversation_tags(conversation: &str, tag: &str) -> Vec<String> {
    #[derive(serde::Deserialize)]
    struct Line {
        text: String,
    }

    let mut keys = Vec::new();
    let Some(lines) = GameTextTable::english()
        .get(conversation)
        .and_then(|text| serde_json::from_str::<Vec<Line>>(text).ok())
    else {
        return keys;
    };

    for line in lines {
        let mut remainder = line.text.as_str();

        while let Some(index) = remainder.find(tag) {
            remainder = &remainder[index..];

            let end = tag.len() + 1;

            if remainder.len() >= end {
                let key = &remainder[..end];

                if !keys.iter().any(|entry| entry == key) {
                    keys.push(key.to_owned());
                }
            }

            remainder = &remainder[end.min(remainder.len())..];
        }
    }

    keys
}

pub(crate) fn hide_ip(address: &str, random: &mut Rng) -> String {
    let first_octet = random.draw_in_range(0, 3);
    let mut second_octet = random.draw_in_range(0, 2);

    if second_octet >= first_octet {
        second_octet += 1;
    }

    address
        .split('.')
        .enumerate()
        .map(|(index, octet)| {
            if u32::try_from(index).ok() == Some(first_octet)
                || u32::try_from(index).ok() == Some(second_octet)
            {
                "XXX"
            } else {
                octet
            }
        })
        .collect::<Vec<_>>()
        .join(".")
}
