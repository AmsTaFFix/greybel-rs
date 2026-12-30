use duplex_channel::{HandlerThread, NextMessage, Responder};
use duplex_transport::Driver;
use greyhack_setup::StatusReport;

use super::work::DoctorWork;
use crate::protocol::{ApplyFix, ChangeGame, Check, CheckerRouter, DescribeGame, DoctorFailure};
use crate::report::DoctorReport;

pub(super) struct CheckerHandler<D: Driver> {
    pub(super) thread: HandlerThread<DoctorWork<D>>,
}

impl<D: Driver> CheckerRouter for CheckerHandler<D> {
    fn handle_check(
        &self,
        message: Check,
        responder: Responder<DoctorReport, DoctorFailure>,
        _next: NextMessage<Check>,
    ) {
        self.thread
            .respond(responder, move |work| work.check(message.context));
    }

    fn handle_apply_fix(
        &self,
        message: ApplyFix,
        responder: Responder<DoctorReport, DoctorFailure>,
        _next: NextMessage<ApplyFix>,
    ) {
        self.thread.respond(responder, move |work| {
            work.apply_fix(&message.fix, message.context)
        });
    }

    fn handle_describe_game(
        &self,
        message: DescribeGame<'static>,
        responder: Responder<StatusReport, DoctorFailure>,
        _next: NextMessage<DescribeGame<'static>>,
    ) {
        let game = message.game.map(|game| game.into_owned());

        self.thread.respond(responder, move |_| {
            DoctorWork::<D>::describe_game(game.as_deref())
        });
    }

    fn handle_change_game(
        &self,
        message: ChangeGame<'static>,
        responder: Responder<StatusReport, DoctorFailure>,
        _next: NextMessage<ChangeGame<'static>>,
    ) {
        let game = message.game.map(|game| game.into_owned());

        self.thread.respond(responder, move |work| {
            work.change_game(game.as_deref(), &message.change)
        });
    }
}
