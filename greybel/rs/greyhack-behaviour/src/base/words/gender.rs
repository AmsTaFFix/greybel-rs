use greyhack_world_assets::NameList;

use crate::Rng;

define_enum! {
    pub enum Gender {
        Female = 0,
        Male = 1,
    }
}

impl Gender {
    pub fn pick(rng: &mut Rng) -> Self {
        if rng.draw_in_range(0, 1) == 0 {
            Self::Female
        } else {
            Self::Male
        }
    }

    pub fn draw_first_name(self, rng: &mut Rng) -> String {
        self.select_first_name(|length| rng.draw_index(length))
    }

    pub fn select_first_name(self, index: impl FnOnce(usize) -> usize) -> String {
        let list = match self {
            Self::Female => NameList::FemaleNames,
            Self::Male => NameList::MaleNames,
        };
        let names = list.entries();
        let names = names.strip_suffix(&[""]).unwrap_or(names);
        let name = names[index(names.len())];
        let mut chars = name.chars();

        chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        })
    }
}
