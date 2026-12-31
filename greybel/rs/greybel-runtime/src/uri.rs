use greybel_documents::Uri;

pub(crate) trait EditorUri {
    fn to_canonical(&self) -> String;
}

impl EditorUri for str {
    fn to_canonical(&self) -> String {
        Uri::parse(self).map_or_else(|_| self.to_owned(), |uri| uri.to_string())
    }
}
