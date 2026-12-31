use greyhack_behaviour::{Word, hash_password};
use mono_random::Random;

use super::runtime_tags::format_npc_placeholder;
use super::state::BuildState;
use crate::model::PreGenNpc;
use crate::tags::{generate_first_name, generate_word};

/// `ProcMissionBuilder.EnsureNpcForBeat`.
pub(super) fn ensure_npc_for_beat(state: &mut BuildState<'_>, beat: i32) -> i32 {
    if let Some(npc) = state.npc_by_beat.get(&beat) {
        return *npc;
    }

    let npc = create_npc(state);

    state.npc_by_beat.insert(beat, npc);

    npc
}

/// `ProcMissionBuilder.CreateProcNpc`.
pub(super) fn create_npc(state: &mut BuildState<'_>) -> i32 {
    let name = generate_first_name(state.random);
    let surname = generate_unique_surname(&state.mission.pre_gen_npcs, state.random);

    state.mission.pre_gen_npcs.push(PreGenNpc {
        name,
        surname,
        ..PreGenNpc::default()
    });

    i32::try_from(state.mission.pre_gen_npcs.len()).expect("value fits the target integer type") - 1
}

/// `ProcMissionBuilder.GetUniqueSurname`.
pub(super) fn generate_unique_surname(npcs: &[PreGenNpc], random: &mut Random) -> String {
    let is_surname_taken = |surname: &str| npcs.iter().any(|npc| npc.surname == surname);
    let mut surname = generate_word(Word::Surname, random);
    let mut attempts = 0;

    while is_surname_taken(&surname) && attempts < 8 {
        surname = generate_word(Word::Surname, random);
        attempts += 1;
    }

    if is_surname_taken(&surname) {
        surname = format!("{surname}_{}", npcs.len());
    }

    surname
}

/// `ProcMissionBuilder.EnsureNpcPassword`.
pub(super) fn ensure_npc_password(state: &mut BuildState<'_>, npc: i32) -> String {
    let npc_index = usize::try_from(npc).expect("the NPC index is nonnegative");

    state.mission.pre_gen_npcs[npc_index].is_forced_pass = true;

    if state.mission.pre_gen_npcs[npc_index]
        .forced_pass
        .as_deref()
        .is_none_or(str::is_empty)
    {
        let password = generate_word(Word::Password, state.random);

        state.mission.pre_gen_npcs[npc_index].forced_pass = Some(password);
    }

    state.mission.pre_gen_npcs[npc_index]
        .forced_pass
        .clone()
        .unwrap_or_default()
}

/// Grey Hack `ProcMissionBuilder.ResolveHistoricalPasswords`: the historical password must differ from the current one.
pub(super) fn resolve_historical_passwords(state: &mut BuildState<'_>) {
    for computer_index in 0..state.mission.computers.len() {
        for item_index in 0..state.mission.computers[computer_index].items.len() {
            let Some(value) = state.mission.computers[computer_index].items[item_index]
                .runtime_tags
                .get("$HISTORICAL_PASSWORD")
                .cloned()
            else {
                continue;
            };

            if state.mission.computers[computer_index].clone_npc_pc_idx < 0 {
                state.mission.computers[computer_index].clone_npc_pc_idx = create_npc(state);
            }

            let npc = state.mission.computers[computer_index].clone_npc_pc_idx;
            let current_password = ensure_npc_password(state, npc);
            let mut value = value;

            if value == current_password {
                let replacement_first_char = if value.starts_with('A') { "B" } else { "A" };

                value = format!("{replacement_first_char}{}", &value[1..]);
            }

            let tags = &mut state.mission.computers[computer_index].items[item_index].runtime_tags;

            tags.insert(
                "$HISTORICAL_PASSWORD_HASH".to_owned(),
                hash_password(&value),
            );
            tags.insert("$HISTORICAL_PASSWORD".to_owned(), value);
            tags.insert("$HISTORICAL_USER".to_owned(), format_npc_placeholder(npc));
        }
    }
}
