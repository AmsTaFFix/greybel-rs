use greybel_terminal_extension::{
    DockSide, InputSection, Response, SnapshotRecorder, SnapshotSection, SnapshotSectionSet,
    StatsSection, TerminalKey, TerminalSection, TerminalSize, TerminalState, TransactionResult,
    TransactionStatus,
};
use serde_json::{Value, json};

/// `tests/fixtures/snapshots.json` is shared with the message hook tests.
pub struct SnapshotFixture {
    pub name: String,
    steps: Vec<Value>,
}

impl SnapshotFixture {
    pub fn read_all() -> Vec<Self> {
        let cases: Vec<Value> = serde_json::from_str(include_str!("../fixtures/snapshots.json"))
            .expect("valid fixtures");

        cases
            .into_iter()
            .map(|case| Self {
                name: case["name"].as_str().expect("a name").to_owned(),
                steps: case["steps"].as_array().expect("steps").clone(),
            })
            .collect()
    }

    pub fn reference_results(&self) -> Vec<Value> {
        self.steps
            .iter()
            .map(|step| step.get("result").cloned().unwrap_or(Value::Null))
            .collect()
    }

    pub fn run(&self) -> Vec<Value> {
        let mut recorder = SnapshotRecorder::default();
        let mut state = TerminalState {
            size: TerminalSize::new(640, 360),
            text_size: TerminalSize::new(640, 360),
            dock: DockSide::Top,
            memory: 0,
        };

        self.steps
            .iter()
            .map(|step| {
                let time = Self::read_field(step, "time");
                let count = step
                    .get("count")
                    .map_or(1, |_| Self::read_field(step, "count"));

                match step["action"].as_str().expect("an action") {
                    "press" => recorder.record_press(Self::read_key(step), time),
                    "release" => recorder.record_release(Self::read_key(step)),
                    "release_all" => recorder.clear_active_keys(),
                    "repeat_keys" => {
                        recorder.set_repeat_keys(step["keys"].as_array().map(|keys| {
                            keys.iter()
                                .map(|key| {
                                    TerminalKey::parse(key.as_str().expect("a key text"))
                                        .expect("a key")
                                        .0
                                })
                                .collect()
                        }))
                    }
                    "failure" => {
                        for _ in 0..count {
                            recorder.record_failure(Self::read_field(step, "kind"), time);
                        }
                    }
                    "transaction" => recorder.record_transaction(
                        TransactionResult {
                            transaction: Self::read_field(step, "transaction"),
                            status: TransactionStatus::Success,
                            arrival_count: 0,
                            failures: Vec::new(),
                        },
                        time,
                    ),
                    "truncation" => recorder.record_truncation(),
                    "missing_lines" => recorder.record_missing_lines(count),
                    "sections" => recorder.set_sections(Self::read_sections(step)),
                    "prompt" => recorder.show_prompt(),
                    "response" => recorder.finish_prompt(),
                    "state" => {
                        let size = TerminalSize::new(
                            Self::read_field(step, "width"),
                            Self::read_field(step, "height"),
                        );

                        state = TerminalState {
                            size,
                            text_size: size,
                            dock: DockSide::Top,
                            memory: Self::read_field(step, "memory"),
                        };
                    }
                    "push" => {
                        return recorder
                            .take_push(state, time)
                            .map_or(Value::Null, |snapshot| Self::describe(&snapshot));
                    }
                    action => panic!("unknown action {action}"),
                }

                Value::Null
            })
            .collect()
    }

    fn describe(snapshot: &Response) -> Value {
        let Response::Snapshot {
            time,
            terminal,
            input,
            stats,
            ..
        } = snapshot
        else {
            panic!("a snapshot");
        };

        json!({
            "time": time,
            "terminal": terminal.as_ref().map(Self::describe_terminal),
            "input": input.as_ref().map(Self::describe_input),
            "stats": stats.as_ref().map(Self::describe_stats),
        })
    }

    fn describe_terminal(terminal: &TerminalSection) -> Value {
        json!({ "width": terminal.width, "height": terminal.height })
    }

    fn describe_input(input: &InputSection) -> Value {
        let mut description = json!({
            "active_keys": input
                .active_keys
                .iter()
                .map(|key| Self::describe_key(*key))
                .collect::<Vec<_>>(),
            "presses": input
                .key_history
                .presses
                .iter()
                .map(|press| json!([press.id, Self::describe_key(press.key), press.time]))
                .collect::<Vec<_>>(),
            "is_press_history_truncated": input.key_history.is_truncated,
        });

        if let Some(repeat_keys) = &input.repeat_keys {
            description["repeat_keys"] = repeat_keys
                .iter()
                .map(|key| Self::describe_key(*key))
                .collect::<Vec<_>>()
                .into();
        }

        description
    }

    fn describe_stats(stats: &StatsSection) -> Value {
        json!({
            "memory": stats.memory,
            "failures": stats
                .failures
                .failures
                .iter()
                .map(|failure| json!([failure.id, failure.kind]))
                .collect::<Vec<_>>(),
            "is_failure_history_truncated": stats.failures.is_truncated,
            "transactions": stats
                .transactions
                .results
                .iter()
                .map(|result| result.transaction)
                .collect::<Vec<_>>(),
            "truncation_count": stats.truncation_count,
            "missing_line_count": stats.missing_line_count,
        })
    }

    fn read_sections(step: &Value) -> SnapshotSectionSet {
        let sections: Vec<SnapshotSection> = step["sections"]
            .as_array()
            .expect("sections")
            .iter()
            .map(|name| match name.as_str().expect("a section name") {
                "Terminal" => SnapshotSection::Terminal,
                "Input" => SnapshotSection::Input,
                "Stats" => SnapshotSection::Stats,
                name => panic!("unknown section {name}"),
            })
            .collect();

        SnapshotSectionSet::new(&sections)
    }

    fn describe_key(key: u16) -> String {
        TerminalKey(key).to_text().expect("a key")
    }

    fn read_key(step: &Value) -> u16 {
        TerminalKey::parse(step["key"].as_str().expect("a key"))
            .expect("a key")
            .0
    }

    fn read_field(step: &Value, name: &str) -> u32 {
        step.get(name)
            .and_then(Value::as_u64)
            .map_or(0, |number| u32::try_from(number).expect("a small number"))
    }
}
