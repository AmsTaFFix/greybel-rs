use greyhack_behaviour::{FileKind, Gender, Word};
use greyhack_world_assets::{WorldItem, WorldItemTable};
use mono_random::Random;

use super::{ContentFile, ConversationMail};
use crate::generation::network::generate_web_domain;

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RandomContent {
    pub files: Vec<ContentFile>,
    pub mails: Vec<ConversationMail>,
}

impl RandomContent {
    /// File draws do not depend on `exists` or `has_persona`; only mail draws depend on `has_persona`.
    pub(crate) fn draw(
        random: &mut Random,
        users: &[String],
        neurobox: bool,
        exists: &dyn Fn(&str, &str) -> bool,
        has_persona: &dyn Fn(&str) -> bool,
    ) -> Self {
        let items = WorldItemTable::load();
        let mut content = Self::default();
        let mut image_chance = 2;
        let mail_chance = if neurobox { 7 } else { 5 };
        let user = if users.len() == 1 {
            &users[0]
        } else {
            &users[1 + random.next_below(users.len() - 1)]
        };

        if random.next_below(10) < mail_chance {
            image_chance += 2;

            for _ in 0..=random.next_below(2) {
                if let Some(file) = draw_file(random, user, neurobox, items)
                    && !exists(user, &file.name)
                    && !content
                        .files
                        .iter()
                        .any(|entry| entry.user == file.user && entry.name == file.name)
                {
                    content.files.push(file);
                }
            }
        }

        if neurobox {
            return content;
        }

        if random.next_below(10) < image_chance {
            for _ in 0..=random.next_below(2) {
                let image = draw_image(random, user, items);

                content
                    .files
                    .retain(|entry| entry.user != image.user || entry.name != image.name);
                content.files.push(image);
            }
        }

        if random.next_below(10) < mail_chance {
            for _ in 0..=random.next_below(2) {
                if let Some(mail) = draw_mail(random, user, items, has_persona) {
                    content.mails.push(mail);
                }
            }
        }

        content
    }
}

fn draw_image(random: &mut Random, user: &str, items: &WorldItemTable) -> ContentFile {
    let item = &items.images[random.next_below(items.images.len())];
    let name = if item.name.is_empty() {
        format!("Img_{}.jpg", random.next_below(5000))
    } else {
        item.name.clone()
    };

    ContentFile::new(user, name, FileKind::Image, String::new())
}

fn draw_file(
    random: &mut Random,
    user: &str,
    neurobox: bool,
    items: &WorldItemTable,
) -> Option<ContentFile> {
    let list = if neurobox {
        &items.neurobox_texts
    } else {
        &items.texts
    };
    let item: &WorldItem = &list[random.next_below(list.len())];

    if item.id.contains("CASUAL_M") {
        return None;
    }

    let (name, kind, content) = if item.id.contains("CONV") {
        let gender = if random.next_double() > 0.5 {
            Gender::Male
        } else {
            Gender::Female
        };
        let recipient = gender.select_first_name(|length| random.next_below(length));
        let name = format!("chat{}.log", random.next_below(1000));

        (
            name,
            FileKind::ChatLog,
            format!(
                r#"{{"chatID":{},"users":{{"SEND":{},"RECEIVE":{}}},"idxPublicIPs":{{}},"idxLocalIPs":{{}},"idxNpcs":{{}},"runtimeTags":{{}},"zeroDayNetworkIP":""}}"#,
                to_json(&item.id),
                to_json(user),
                to_json(&recipient)
            ),
        )
    } else if item.id.contains("FILE") {
        let content = format!(
            r#"{{"textID":{},"imgID":"","idxPublicIPs":{{}},"idxLocalIPs":{{}},"idxNpcs":{{}},"runtimeTags":{{}}}}"#,
            to_json(&item.id)
        );
        let name = if item.name.is_empty() {
            format!("file_{}.pdf", random.next_below(5000))
        } else {
            item.name.clone()
        };

        (name, FileKind::Pdf, content)
    } else {
        return None;
    };

    Some(ContentFile::new(user, name, kind, content))
}

fn draw_mail(
    random: &mut Random,
    user: &str,
    items: &WorldItemTable,
    has_persona: &dyn Fn(&str) -> bool,
) -> Option<ConversationMail> {
    let item = &items.texts[random.next_below(items.texts.len())];

    if !item.id.contains("CONV") || item.only_file || !has_persona(user) {
        return None;
    }

    let surname = Word::Surname.generate_with_index(|length| random.next_below(length));
    let company = Word::Corporation.generate_with_index(|length| random.next_below(length));
    let domain = generate_web_domain(&company, random);

    Some(ConversationMail {
        user: user.to_owned(),
        conversation: item.id.clone(),
        recipient: format!("{surname}@{domain}"),
    })
}

fn to_json(text: &str) -> String {
    serde_json::to_string(text).expect("a string is JSON")
}
