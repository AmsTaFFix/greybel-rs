use std::collections::HashMap;

use mono_random::Random;

use super::beat::Beat;
use super::build::MAX_NETWORK_INDEX;
use super::build_error::BuildError;
use super::preset::Preset;
use crate::config::{
    ArchetypeConfig, ClosureEntry, EvidenceType, Modality, NextMode, PayloadType,
    ProcMissionsConfig, Source, TemplateOption,
};

pub(super) type Candidate<'c> = (Modality, &'c TemplateOption);

/// `ProcMissionBuilder.SelectArchetype`.
pub(super) fn select_archetype<'c>(
    config: &'c ProcMissionsConfig,
    random: &mut Random,
    source: Source,
) -> Result<&'c ArchetypeConfig, BuildError> {
    let candidates: Vec<&ArchetypeConfig> = config
        .archetypes
        .iter()
        .filter(|archetype| archetype.source == source && has_any_heart_option(archetype))
        .collect();

    if candidates.is_empty() {
        return Err(BuildError::NoTemplates);
    }

    Ok(candidates[random.next_below(candidates.len())])
}

pub(super) fn has_any_heart_option(archetype: &ArchetypeConfig) -> bool {
    archetype.heart.verbs.iter().any(|verb| {
        verb.modalities
            .iter()
            .any(|modality| !modality.options.is_empty())
    })
}

/// `ProcMissionBuilder.PickStarter`.
pub(super) fn pick_starter<'c>(
    archetype: &'c ArchetypeConfig,
    random: &mut Random,
) -> Result<&'c TemplateOption, BuildError> {
    if archetype.starters.is_empty() {
        return Err(BuildError::MissingTemplate);
    }

    Ok(&archetype.starters[random.next_below(archetype.starters.len())])
}

/// Grey Hack `ProcMissionBuilder.PickClosure`.
pub(super) fn pick_closure<'c>(
    archetype: &'c ArchetypeConfig,
    starter: &TemplateOption,
    random: &mut Random,
) -> Result<&'c ClosureEntry, BuildError> {
    let group = starter.group.trim();
    let entries: Vec<&ClosureEntry> = archetype
        .closure
        .entries
        .iter()
        .filter(|entry| entry.option.group.trim() == group)
        .collect();

    if entries.is_empty() {
        return Err(BuildError::MissingTemplate);
    }

    Ok(entries[random.next_below(entries.len())])
}

/// Grey Hack `ProcMissionBuilder.SelectHeartBeats`.
pub(super) fn select_heart_beats<'c>(
    archetype: &'c ArchetypeConfig,
    heart_count: i32,
    random: &mut Random,
) -> Vec<Beat<'c>> {
    let mut beats: Vec<Beat<'c>> = Vec::new();
    let mut previous_modality: Option<Modality> = None;
    let mut preset: Option<Preset<'c>> = None;
    let mut network = 0;

    for index in 0..heart_count {
        let beat = if let Some(preset) = preset.take() {
            Beat {
                index: i32::try_from(beats.len()).expect("value fits the target integer type"),
                network,
                local: 0,
                modality: preset.modality,
                option: preset.option,
            }
        } else {
            let is_last = index == heart_count - 1;
            let mut strict_candidates =
                build_candidates(archetype, previous_modality, true, is_last);
            let mut fallback_candidates =
                build_candidates(archetype, previous_modality, false, is_last);

            if is_last && strict_candidates.is_empty() && fallback_candidates.is_empty() {
                strict_candidates = build_candidates(archetype, previous_modality, true, false);
                fallback_candidates = build_candidates(archetype, previous_modality, false, false);
            }

            let candidates = if strict_candidates.is_empty() {
                fallback_candidates
            } else {
                strict_candidates
            };

            if candidates.is_empty() {
                break;
            }

            let (modality, option) = candidates[random.next_below(candidates.len())];

            Beat {
                index: i32::try_from(beats.len()).expect("value fits the target integer type"),
                network,
                local: 0,
                modality,
                option,
            }
        };

        previous_modality = Some(beat.modality);

        if beat.option.contains_evidence(EvidenceType::NextNodeRemote) {
            network = (network + 1).min(MAX_NETWORK_INDEX);
        }

        if beat.modality == Modality::CrossInfo
            && let Some(spec) = &beat.option.cross_info_spec
            && spec.next_mode == NextMode::ReplaceNextBeat
        {
            preset = Some(Preset {
                modality: match spec.next_type {
                    PayloadType::File => Modality::File,
                    PayloadType::ChatLog => Modality::ChatLog,
                },
                option: &spec.next_option,
            });
        }

        beats.push(beat);
    }

    beats
}

/// `ProcMissionBuilder.BuildCandidates`.
pub(super) fn build_candidates<'c>(
    archetype: &'c ArchetypeConfig,
    previous_modality: Option<Modality>,
    exclude_previous_modality: bool,
    exclude_cross_info: bool,
) -> Vec<Candidate<'c>> {
    let mut candidates = Vec::new();

    for verb in &archetype.heart.verbs {
        for modality in &verb.modalities {
            if (exclude_previous_modality && previous_modality == Some(modality.modality))
                || (exclude_cross_info && modality.modality == Modality::CrossInfo)
                || modality.options.is_empty()
            {
                continue;
            }

            candidates.extend(
                modality
                    .options
                    .iter()
                    .map(|option| (modality.modality, option)),
            );
        }
    }

    candidates
}

/// Grey Hack `ProcMissionBuilder.AssignLocalIndexes`.
pub(super) fn assign_local_indexes(beats: &mut [Beat<'_>]) -> HashMap<i32, i32> {
    let mut next_local_by_network: HashMap<i32, i32> = HashMap::new();

    for beat in beats {
        let local = next_local_by_network
            .get(&beat.network)
            .copied()
            .unwrap_or(0);

        beat.local = local;
        next_local_by_network.insert(beat.network, local + 1);
    }

    next_local_by_network
}
