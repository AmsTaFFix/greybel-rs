use greybel_documents::ResourceProvider;
use greybel_documents_memory_provider::*;

pub fn resolve_relative_uri(provider: &MemoryProvider, source: &str, target: &str) -> String {
    ResourceProvider::resolve_relative(provider, &MemoryProvider::create_uri(source), target)
        .to_string()
}

pub fn create_lib_provider() -> MemoryProvider {
    [("lib/a.src", "a"), ("lib/b", "b")].into_iter().collect()
}

pub fn create_provider_with_replaced_file() -> MemoryProvider {
    let mut provider = MemoryProvider::new();

    provider.insert("/a.src", "1");
    provider.insert("a.src", "2");

    provider
}
