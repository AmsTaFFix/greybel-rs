use greyhack_behaviour::{DEFAULT_REPOSITORY, FIRST_VERSION, LibraryKind, Rng};
use greyhack_world_core::Result;
use greyhack_world_libraries::{Library, LibraryFileService, LibraryGeneration as _};
use greyhack_world_services::{Package, Repository};

pub struct RepositoryDraft {
    address: String,
    packages: Vec<PackageDraft>,
}

struct PackageDraft {
    name: String,
    version: String,
    description: String,
    library: Option<Box<Library>>,
}

impl RepositoryDraft {
    #[must_use]
    pub fn generate_default(rng: &mut Rng) -> Self {
        let create_package = |rng: &mut Rng, kind: LibraryKind, description: &str| PackageDraft {
            name: kind.file_name(),
            version: FIRST_VERSION.to_owned(),
            description: description.to_owned(),
            library: Some(Box::new(Library::generate(rng, kind, FIRST_VERSION))),
        };

        Self {
            address: DEFAULT_REPOSITORY.to_owned(),
            packages: vec![
                create_package(
                    rng,
                    LibraryKind::Metaxploit,
                    "The essential tool for every security researcher.",
                ),
                create_package(
                    rng,
                    LibraryKind::Crypto,
                    "Password and encryption utilities.",
                ),
                create_package(rng, LibraryKind::Blockchain, "Work with coins and wallets."),
                PackageDraft {
                    name: "nmap".to_owned(),
                    version: FIRST_VERSION.to_owned(),
                    description: "Scan a computer's open ports.".to_owned(),
                    library: None,
                },
            ],
        }
    }

    pub async fn store(self, generator: &LibraryFileService) -> Result<Repository> {
        let mut packages = Vec::new();

        for package in self.packages {
            let library = match package.library {
                Some(library) => Some(generator.find_or_create_library_id(&library).await?),
                None => None,
            };

            packages.push(Package {
                name: package.name,
                version: package.version,
                description: package.description,
                library,
            });
        }

        Ok(Repository {
            address: self.address,
            packages,
        })
    }
}
