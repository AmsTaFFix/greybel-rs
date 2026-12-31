use vscode_uri::Uri;

pub struct Library;

struct Module {
    name: &'static str,
    binding: &'static str,
    source: &'static str,
    availability: Availability,
    is_internal: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Availability {
    Everywhere,
    /// Only Greybel's simulator provides what the module uses; builds and runs in Grey Hack refuse it.
    Simulator,
}

impl Library {
    const MODULES: &[Module] = &[
        Module {
            name: "termbase",
            binding: "termbase",
            source: include_str!("../modules/termbase.src"),
            availability: Availability::Everywhere,
            is_internal: true,
        },
        Module {
            name: "termbase/terminal-extension",
            binding: "codec",
            source: include_str!("../modules/termbase/terminal-extension.src"),
            availability: Availability::Everywhere,
            is_internal: true,
        },
        Module {
            name: "extension",
            binding: "extension",
            source: include_str!("../modules/extension.src"),
            availability: Availability::Everywhere,
            is_internal: true,
        },
        Module {
            name: "util",
            binding: "greybel",
            source: include_str!("../modules/util.src"),
            availability: Availability::Everywhere,
            is_internal: false,
        },
        Module {
            name: "scene",
            binding: "scene",
            source: include_str!("../modules/scene.src"),
            availability: Availability::Everywhere,
            is_internal: false,
        },
        Module {
            name: "terminal",
            binding: "term",
            source: include_str!("../modules/terminal.src"),
            availability: Availability::Everywhere,
            is_internal: false,
        },
        Module {
            name: "admin",
            binding: "admin",
            source: include_str!("../modules/admin.src"),
            availability: Availability::Simulator,
            is_internal: false,
        },
    ];
    pub const SCHEME: &str = "greybel";

    #[must_use]
    pub fn resolve(target: &str) -> Option<Uri> {
        let name = target.strip_prefix(Self::SCHEME)?.strip_prefix(':')?;

        Self::find(name).and_then(|_| Uri::parse(target).ok())
    }

    #[must_use]
    pub fn read(uri: &Uri) -> Option<&'static str> {
        (uri.scheme() == Self::SCHEME)
            .then(|| Self::find(uri.path()))
            .flatten()
    }

    #[must_use]
    pub fn is_module(uri: &Uri) -> bool {
        uri.scheme() == Self::SCHEME
    }

    #[must_use]
    pub fn is_simulator_only(uri: &Uri) -> bool {
        Self::is_module(uri)
            && Self::MODULES.iter().any(|module| {
                module.name == uri.path() && module.availability == Availability::Simulator
            })
    }

    #[must_use]
    pub fn is_public(uri: &Uri) -> bool {
        Self::is_module(uri)
            && Self::MODULES
                .iter()
                .any(|module| module.name == uri.path() && !module.is_internal)
    }

    #[must_use]
    pub fn binding(uri: &Uri) -> Option<&'static str> {
        Self::MODULES
            .iter()
            .find(|module| Self::is_module(uri) && module.name == uri.path())
            .map(|module| module.binding)
    }

    pub fn names() -> impl Iterator<Item = &'static str> {
        Self::MODULES.iter().map(|module| module.name)
    }

    pub fn public_names() -> impl Iterator<Item = &'static str> {
        Self::MODULES
            .iter()
            .filter(|module| !module.is_internal)
            .map(|module| module.name)
    }

    fn find(name: &str) -> Option<&'static str> {
        Self::MODULES
            .iter()
            .find(|module| module.name == name)
            .map(|module| module.source)
    }
}
