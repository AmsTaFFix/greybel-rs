use crate::manifest::{Manifest, Profile};

#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    #[error("the project has no profile \"{name}\"")]
    Unknown { name: String },
    #[error("the profiles extend each other in a cycle: {}", names.join(" -> "))]
    Cycle { names: Vec<String> },
}

impl Manifest {
    pub fn with_profile(&self, name: &str) -> Result<Self, ProfileError> {
        let mut manifest = self.clone();

        for profile in self.profile_chain(name)? {
            if let Some(build) = &profile.build {
                manifest.build = build.apply(&manifest.build);
            }

            if let Some(run) = &profile.run {
                manifest.run = run.apply(&manifest.run);
            }
        }

        manifest.normalize();

        Ok(manifest)
    }

    pub(crate) fn validate_profiles(&self) -> Result<(), ProfileError> {
        self.profiles
            .keys()
            .try_for_each(|name| self.profile_chain(name).map(drop))
    }

    fn profile_chain(&self, name: &str) -> Result<Vec<&Profile>, ProfileError> {
        let mut names = Vec::new();
        let mut next = Some(name);

        while let Some(current) = next {
            if names.contains(&current) {
                names.push(current);

                return Err(ProfileError::Cycle {
                    names: names.into_iter().map(str::to_owned).collect(),
                });
            }

            let profile = self
                .profiles
                .get(current)
                .ok_or_else(|| ProfileError::Unknown {
                    name: current.to_owned(),
                })?;

            names.push(current);
            next = profile.extends.as_deref();
        }

        Ok(names
            .iter()
            .rev()
            .map(|name| &self.profiles[*name])
            .collect())
    }
}
