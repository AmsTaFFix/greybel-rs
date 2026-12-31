use gen_lsp_types as lsp;
use serde_json::Value;

use crate::server::Server;
use crate::server::state::AwaitedResponse;
use crate::settings::LanguageServerSettings;

impl Server {
    pub(in crate::server) fn request_configuration(&mut self) {
        self.outbound.request::<lsp::ConfigurationRequest>(
            lsp::ConfigurationParams {
                items: vec![lsp::ConfigurationItem {
                    scope_uri: None,
                    section: Some(LanguageServerSettings::SECTION.to_owned()),
                }],
            },
            AwaitedResponse::Configuration,
        );
    }

    pub(in crate::server) fn apply_settings(&mut self, value: Option<&Value>) -> bool {
        let settings = match value.map(LanguageServerSettings::read) {
            None => LanguageServerSettings::default(),
            Some(Ok(settings)) => settings,
            Some(Err(error)) => {
                self.outbound
                    .notify::<lsp::ShowMessageNotification>(lsp::ShowMessageParams {
                        kind: lsp::MessageType::Warning,
                        message: format!(
                            "greybel-lsp ignores the `{}` settings: {error}",
                            LanguageServerSettings::SECTION
                        ),
                    });

                return false;
            }
        };
        let rescan = settings.source.extensions != self.settings.source.extensions
            || settings.source.exclude != self.settings.source.exclude;

        self.settings = settings;
        self.access
            .set_resolution(self.settings.create_resolution(&self.folders));
        self.refresh_project_documents();

        rescan
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "Notification handlers share the dispatch table's signature"
    )]
    pub(in crate::server) fn did_change_configuration(
        &mut self,
        params: lsp::DidChangeConfigurationParams,
    ) {
        let section = params.settings.get(LanguageServerSettings::SECTION);

        match section {
            Some(section) => {
                if self.apply_settings(Some(section)) {
                    self.find_files();
                }
            }
            None if self.client.configuration => self.request_configuration(),
            None => {}
        }
    }
}
