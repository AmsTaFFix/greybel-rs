use greybel_test_support::game::headless::RUN_TIME;
use greyhack_message_hook_client::protocol::greyhack::{
    ContextBreakpointRpc, ContextCompletionRpc, ContextDisposalRpc,
};
use greyhack_message_hook_client::{
    Breakpoint, Client, Context, ContextOptions, GreybelNotification, Payload, Subscription,
};

pub const PROJECT: &str = "/project";
pub const FILEPATH: &str = "/project/test.src";

pub fn create_script_options(source: &str) -> ContextOptions {
    let mut options = ContextOptions::new(source, FILEPATH, PROJECT);

    options.debug_mode = false;

    options
}

pub fn create_breakpoint_options(source: &str, line: i32) -> ContextOptions {
    let mut options = create_script_options(source);

    options.debug_mode = true;
    options.breakpoints = vec![Breakpoint {
        filepath: FILEPATH.to_owned(),
        line_num: line,
    }];

    options
}

pub async fn create_breakpoint_context(
    client: &Client,
    source: &str,
    line: i32,
) -> (Context, Subscription) {
    let context = client
        .create_context(create_breakpoint_options(source, line))
        .await
        .expect("the context is created");
    let events = context.events();

    (context, events)
}

pub async fn wait_for_breakpoint(events: &mut Subscription) -> ContextBreakpointRpc<'static> {
    loop {
        match events.receive().await.expect("the context runs") {
            GreybelNotification::ContextBreakpointRpc(breakpoint) => return breakpoint,
            GreybelNotification::ContextCompletionRpc(_) => {
                panic!("the context finished without stopping")
            }
            _ => {}
        }
    }
}

pub async fn wait_for_disposal(events: &mut Subscription) -> ContextDisposalRpc<'static> {
    let wait = async {
        loop {
            if let GreybelNotification::ContextDisposalRpc(disposal) =
                events.receive().await.expect("the context runs")
            {
                return disposal;
            }
        }
    };

    tokio::time::timeout(RUN_TIME, wait)
        .await
        .expect("the context is disposed in time")
}

pub struct Run {
    pub prints: Vec<String>,
    pub completion: ContextCompletionRpc<'static>,
}

impl Run {
    pub fn output(&self) -> String {
        self.prints.join("\n")
    }
}

pub async fn run_to_end(context: &Context) -> Run {
    collect_to_end(context.events()).await
}

async fn collect_to_end(mut events: Subscription) -> Run {
    let mut prints = Vec::new();
    let collect = async {
        while let Some(response) = events.receive().await {
            match response {
                GreybelNotification::PrintSentClientRpc(print) => {
                    prints.push(print.zip_output.decode_text())
                }
                GreybelNotification::ContextCompletionRpc(completion) => return completion,
                _ => {}
            }
        }

        panic!("the client closed before the context finished");
    };
    let completion = tokio::time::timeout(RUN_TIME, collect)
        .await
        .expect("the context finishes in time");

    Run { prints, completion }
}

pub async fn resume_to_end(context: &Context) -> Run {
    let events = context.events();

    context
        .set_debug_mode(false)
        .await
        .expect("the debug mode is turned off");

    collect_to_end(events).await
}
