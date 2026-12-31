use serde::Deserialize;

/// A case of `tests/fixtures/censor.json`, which `tests/fixtures/censor.cs` (the game's `CensorAddress` and
/// `IP.IsLanIp` with the streaming modes as arguments, as a .NET console program) printed.
#[derive(Deserialize)]
pub struct CensorCase {
    pub text: String,
    pub modes: Vec<String>,
    #[serde(rename = "censored")]
    pub output: String,
}
