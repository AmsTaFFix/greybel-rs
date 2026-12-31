use std::rc::Rc;
use std::time::Duration;

use greybel_daemon_client::TaskReporter;
use greybel_daemon_server::NativeDriver;
use tokio::sync::Notify;
use tokio::task::LocalSet;

struct IdleLifetime;

impl IdleLifetime {
    const STOP_TIME: Duration = Duration::from_secs(3);
    const TIMEOUT: Duration = Duration::from_secs(1);

    async fn wait(reporter: &TaskReporter<NativeDriver>) {
        let activity = Rc::new(Notify::new());

        reporter.subscribe_retention({
            let activity = Rc::clone(&activity);

            move || activity.notify_waiters()
        });

        loop {
            let retention = activity.notified();
            let mut retention = std::pin::pin!(retention);

            retention.as_mut().enable();
            if reporter.is_retained() {
                retention.await;
                continue;
            }

            tokio::select! {
                () = tokio::time::sleep(Self::TIMEOUT) => {
                    if reporter.stop_unless_active() {
                        return;
                    }
                }
                () = retention => {}
            }
        }
    }
}

fn main() {
    if std::env::args().any(|argument| argument == "quit") {
        eprintln!("the service can't start");

        std::process::exit(3);
    }

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio's runtime builds");

    let is_slow = std::env::args().any(|argument| argument == "slow");
    let is_idle = std::env::args().any(|argument| argument == "idle");

    LocalSet::new().block_on(&runtime, async {
        let reporter = TaskReporter::from_stdio().expect("the transport starts");

        if is_slow {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }

        reporter.report_ready(Some(&format!("127.0.0.1:{}", std::process::id())));

        if is_idle {
            tokio::select! {
                () = IdleLifetime::wait(&reporter) => tokio::time::sleep(IdleLifetime::STOP_TIME).await,
                () = reporter.await_stop_request() => {}
            }
        } else {
            reporter.await_stop_request().await;
        }
    });
}
