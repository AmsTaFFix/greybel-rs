use std::fmt::Write as _;

use greyhack_message_hook_client::HookConnection;
use greyhack_message_hook_client::protocol::greyhack::TerminalSizeReportRpc;

pub struct GameProbe {
    pub port: u16,
}

impl GameProbe {
    pub async fn is_reachable(&self) -> bool {
        let Ok(connection) = HookConnection::probe(self.port).await else {
            return false;
        };
        let status = connection.status();
        let is_reachable = status.has_player_client && status.is_single_player;

        connection.shutdown().await;

        is_reachable
    }

    pub async fn describe_terminal_area(&self) -> Option<String> {
        let connection = HookConnection::probe(self.port).await.ok()?;
        let report = connection.client().terminal_size().await;

        connection.shutdown().await;

        report
            .ok()
            .map(|report| Self::format_terminal_area(&report))
    }

    fn format_terminal_area(report: &TerminalSizeReportRpc) -> String {
        let mut text = format!(
            "Grey Hack's terminal text area in UI pixels, the unit of `window_width` and `window_height`: a new \
             window {} x {}",
            report.default_width, report.default_height
        );

        if report.maximum_width > 0 {
            let _ = write!(
                text,
                ", maximised on this screen {} x {}",
                report.maximum_width, report.maximum_height
            );
        }

        if report.open_width > 0 {
            let _ = write!(
                text,
                ", the largest open terminal {} x {}",
                report.open_width, report.open_height
            );
        }

        text.push('.');

        text
    }
}
