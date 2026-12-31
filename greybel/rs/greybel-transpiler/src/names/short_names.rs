#[derive(Debug, Clone)]
pub struct ShortNameIter {
    characters: Vec<char>,
    digits: Vec<usize>,
}

impl ShortNameIter {
    #[must_use]
    pub fn new(characters: Vec<char>) -> Self {
        assert!(!characters.is_empty(), "short name charset is empty");

        Self {
            characters,
            digits: vec![0],
        }
    }

    pub fn write_next(&mut self, name: &mut String) {
        name.clear();

        let mut index = 0;

        while index < self.digits.len() {
            name.push(self.characters[self.digits[index]]);
            if index == self.digits.len() - 1 {
                self.increment();
            }

            index += 1;
        }
    }

    fn increment(&mut self) {
        for digit in self.digits.iter_mut().rev() {
            *digit += 1;
            if *digit < self.characters.len() {
                return;
            }

            *digit = 0;
        }

        self.digits.push(0);
    }
}

impl Iterator for ShortNameIter {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        let mut name = String::new();

        self.write_next(&mut name);

        Some(name)
    }
}
