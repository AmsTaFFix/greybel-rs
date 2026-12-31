use greybel_documents::Uri;
use vscode_uri::UriChange;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    pub directory: String,
    pub resources: String,
    pub temporary_folder_name: String,
}

impl Destination {
    const ALPHABET: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const NAME_LENGTH: usize = 5;

    #[must_use]
    pub fn new(directory: &str, rng: &mut fastrand::Rng, entries: &[Uri]) -> Self {
        let directory = directory.trim();
        let directory = directory.strip_suffix('/').unwrap_or(directory).to_owned();
        let resources = format!("{directory}/{}", Self::hash_project(&directory, entries));

        Self {
            directory,
            resources,
            temporary_folder_name: Self::generate_name(rng),
        }
    }

    /// Hashes all path spellings of a folder identically.
    #[must_use]
    pub fn hash_folder(folder: &Uri) -> String {
        let mut segments: Vec<&str> = Vec::new();

        for segment in folder.path().split('/') {
            match segment {
                "" | "." => {}
                ".." => {
                    segments.pop();
                }
                segment => segments.push(segment),
            }
        }

        let folder = folder
            .with(UriChange {
                path: Some(format!("/{}", segments.join("/"))),
                ..UriChange::default()
            })
            .unwrap_or_else(|_| folder.clone());

        Self::hash_texts(&[folder.to_string().trim_end_matches('/')])
    }

    fn hash_project(directory: &str, entries: &[Uri]) -> String {
        let mut entries: Vec<String> = entries.iter().map(Uri::to_string).collect();

        entries.sort();

        let texts: Vec<&str> = std::iter::once(directory)
            .chain(entries.iter().map(String::as_str))
            .collect();

        Self::hash_texts(&texts)
    }

    fn hash_texts(texts: &[&str]) -> String {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;

        for byte in texts.iter().flat_map(|text| text.bytes().chain([0])) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }

        let alphabet_size =
            u64::try_from(Self::ALPHABET.len()).expect("the alphabet size fits u64");

        (0..Self::NAME_LENGTH)
            .map(|_| {
                let index =
                    usize::try_from(hash % alphabet_size).expect("the alphabet index fits usize");

                hash /= alphabet_size;

                char::from(Self::ALPHABET[index])
            })
            .collect()
    }

    fn generate_name(rng: &mut fastrand::Rng) -> String {
        (0..Self::NAME_LENGTH)
            .map(|_| char::from(Self::ALPHABET[rng.usize(..Self::ALPHABET.len())]))
            .collect()
    }
}
