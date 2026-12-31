use duplex_channel::ValueResponse;
use greyhack_world_programs::protocol::ScriptFailure;

pub type OperationResponse<R> = ValueResponse<R, ScriptFailure>;
