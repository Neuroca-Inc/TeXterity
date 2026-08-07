//! Deterministic weighted exercise selection with explicit mix constraints.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{ExerciseId, SkillId};

/// Injectable source of deterministic random bits.
pub trait RandomSource {
    /// Returns the next uniformly distributed 64-bit value.
    fn next_u64(&mut self) -> u64;
}

/// Small deterministic SplitMix64 source suitable for reproducible sessions.
///
/// This is not a cryptographic generator.  Its serialized seed and algorithm
/// are intentionally stable so identical content, state, and seed produce an
/// identical exercise sequence.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    /// Creates a deterministic source from a session seed.
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Returns the current serializable generator state.
    pub const fn state(self) -> u64 {
        self.state
    }
}

impl RandomSource for SeededRng {
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }
}

/// Factors multiplied to determine a candidate's weight.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SelectionFactors {
    /// Urgency from review scheduling.
    pub due: f64,
    /// Priority from low mastery.
    pub weakness: f64,
    /// Relevance to the active lesson or pool.
    pub lesson_relevance: f64,
    /// Match between authored difficulty and current ability.
    pub difficulty_fit: f64,
    /// Controlled preference for unseen material.
    pub novelty: f64,
}

impl Default for SelectionFactors {
    fn default() -> Self {
        Self {
            due: 1.0,
            weakness: 1.0,
            lesson_relevance: 1.0,
            difficulty_fit: 1.0,
            novelty: 1.0,
        }
    }
}

impl SelectionFactors {
    fn validate(self, exercise_id: &ExerciseId) -> Result<(), SelectionError> {
        let valid = [
            self.due,
            self.weakness,
            self.lesson_relevance,
            self.difficulty_fit,
            self.novelty,
        ]
        .into_iter()
        .all(|factor| factor.is_finite() && factor >= 0.0);
        if valid {
            Ok(())
        } else {
            Err(SelectionError::InvalidFactor(exercise_id.clone()))
        }
    }

    fn product(self) -> f64 {
        self.due * self.weakness * self.lesson_relevance * self.difficulty_fit * self.novelty
    }
}

/// Renderer-independent exercise information needed by the selector.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ExerciseCandidate {
    /// Stable exercise identifier.
    pub exercise_id: ExerciseId,
    /// Skills practiced by the exercise.
    pub skill_ids: Vec<SkillId>,
    /// Skills that must already be unlocked.
    pub prerequisite_skill_ids: Vec<SkillId>,
    /// Whether the learner has no prior attempt for this exercise.
    pub is_new: bool,
    /// Authored difficulty from one through ten.
    pub difficulty: u8,
    /// Precomputed transparent selection factors.
    pub factors: SelectionFactors,
}

/// Tunable selector constraints.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SelectorConfig {
    /// Number of previous exercises excluded from normal selection.
    pub anti_repeat_window: usize,
    /// Maximum fraction of a planned mixed session owned by one skill.
    pub maximum_skill_share: f64,
    /// Maximum fraction of a planned adaptive session that may be new.
    pub maximum_new_share: f64,
    /// Minimum intervening selections before a failed exercise may return.
    pub failed_reappearance_gap: usize,
}

impl Default for SelectorConfig {
    fn default() -> Self {
        Self {
            anti_repeat_window: 5,
            maximum_skill_share: 0.40,
            maximum_new_share: 0.30,
            failed_reappearance_gap: 2,
        }
    }
}

impl SelectorConfig {
    fn validate(&self) -> Result<(), SelectionError> {
        if self.anti_repeat_window == 0 {
            return Err(SelectionError::InvalidConfiguration(
                "anti-repeat window must be non-zero",
            ));
        }
        if !self.maximum_skill_share.is_finite() || !(0.0..=1.0).contains(&self.maximum_skill_share)
        {
            return Err(SelectionError::InvalidConfiguration(
                "maximum skill share must be within [0, 1]",
            ));
        }
        if !self.maximum_new_share.is_finite() || !(0.0..=1.0).contains(&self.maximum_new_share) {
            return Err(SelectionError::InvalidConfiguration(
                "maximum new share must be within [0, 1]",
            ));
        }
        Ok(())
    }
}

/// Mutable selection history for one planned session.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SelectionState {
    planned_length: usize,
    selected_count: usize,
    selected_new_count: usize,
    recent: VecDeque<ExerciseId>,
    skill_counts: BTreeMap<SkillId, usize>,
    failed_at_selection_count: BTreeMap<ExerciseId, usize>,
}

impl SelectionState {
    /// Creates empty selection state for a session with a known planning horizon.
    pub fn new(planned_length: usize) -> Result<Self, SelectionError> {
        if planned_length == 0 {
            return Err(SelectionError::InvalidPlannedLength);
        }
        Ok(Self {
            planned_length,
            selected_count: 0,
            selected_new_count: 0,
            recent: VecDeque::new(),
            skill_counts: BTreeMap::new(),
            failed_at_selection_count: BTreeMap::new(),
        })
    }

    /// Returns the number of exercises selected so far.
    pub const fn selected_count(&self) -> usize {
        self.selected_count
    }

    /// Returns the configured planning horizon.
    pub const fn planned_length(&self) -> usize {
        self.planned_length
    }

    /// Extends a continuing session's quota horizon without discarding its
    /// anti-repeat, failure, novelty, or skill history.
    pub fn extend_planned_length(&mut self, planned_length: usize) -> Result<(), SelectionError> {
        if planned_length == 0 || planned_length < self.selected_count {
            return Err(SelectionError::InvalidPlannedLength);
        }
        self.planned_length = self.planned_length.max(planned_length);
        Ok(())
    }

    /// Returns recent exercise identifiers, oldest first.
    pub fn recent(&self) -> impl ExactSizeIterator<Item = &ExerciseId> {
        self.recent.iter()
    }

    /// Returns how often a skill has appeared.
    pub fn skill_count(&self, skill_id: &SkillId) -> usize {
        self.skill_counts.get(skill_id).copied().unwrap_or(0)
    }

    /// Marks an exercise's latest result as failed.
    pub fn record_failure(&mut self, exercise_id: ExerciseId) {
        self.failed_at_selection_count
            .insert(exercise_id, self.selected_count);
    }

    fn record_selection(&mut self, candidate: &ExerciseCandidate, config: &SelectorConfig) {
        self.selected_count = self.selected_count.saturating_add(1);
        self.selected_new_count += usize::from(candidate.is_new);
        for skill_id in &candidate.skill_ids {
            let count = self.skill_counts.entry(skill_id.clone()).or_default();
            *count = count.saturating_add(1);
        }
        self.recent.push_back(candidate.exercise_id.clone());
        while self.recent.len() > config.anti_repeat_window {
            self.recent.pop_front();
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn skill_limit(&self, config: &SelectorConfig) -> usize {
        ((self.planned_length as f64 * config.maximum_skill_share).floor() as usize).max(1)
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn new_limit(&self, config: &SelectorConfig) -> usize {
        (self.planned_length as f64 * config.maximum_new_share).floor() as usize
    }
}

/// Deterministic weighted selector.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Selector {
    /// Active selector constants.
    pub config: SelectorConfig,
}

impl Selector {
    /// Selects and records the next candidate.
    ///
    /// Candidate ordering does not affect the result: eligible candidates are
    /// sorted by stable exercise ID before the injected random value is used.
    pub fn select_next<R: RandomSource>(
        &self,
        random: &mut R,
        candidates: &[ExerciseCandidate],
        unlocked_skills: &BTreeSet<SkillId>,
        state: &mut SelectionState,
    ) -> Result<Option<ExerciseCandidate>, SelectionError> {
        self.config.validate()?;
        if state.selected_count >= state.planned_length {
            return Ok(None);
        }
        for candidate in candidates {
            if candidate.skill_ids.is_empty() {
                return Err(SelectionError::MissingTargetSkill(
                    candidate.exercise_id.clone(),
                ));
            }
            if !(1..=10).contains(&candidate.difficulty) {
                return Err(SelectionError::InvalidDifficulty(
                    candidate.exercise_id.clone(),
                ));
            }
            candidate.factors.validate(&candidate.exercise_id)?;
        }

        let mut strict = self.eligible_candidates(candidates, unlocked_skills, state, false);
        let relaxed_recent = strict.is_empty();
        if relaxed_recent {
            strict = self.eligible_candidates(candidates, unlocked_skills, state, true);
        }
        if strict.is_empty() {
            return Ok(None);
        }

        strict.sort_by(|left, right| left.exercise_id.cmp(&right.exercise_id));
        let chosen_index = weighted_index(random, &strict, relaxed_recent, state);
        let chosen = strict[chosen_index].clone();
        state.record_selection(&chosen, &self.config);
        Ok(Some(chosen))
    }

    fn eligible_candidates<'a>(
        &self,
        candidates: &'a [ExerciseCandidate],
        unlocked_skills: &BTreeSet<SkillId>,
        state: &SelectionState,
        allow_recent: bool,
    ) -> Vec<&'a ExerciseCandidate> {
        let mut eligible = candidates
            .iter()
            .filter(|candidate| {
                candidate
                    .prerequisite_skill_ids
                    .iter()
                    .all(|skill| unlocked_skills.contains(skill))
            })
            .filter(|candidate| {
                state
                    .failed_at_selection_count
                    .get(&candidate.exercise_id)
                    .is_none_or(|failed_at| {
                        state.selected_count.saturating_sub(*failed_at)
                            >= self.config.failed_reappearance_gap
                    })
            })
            .filter(|candidate| allow_recent || !state.recent.contains(&candidate.exercise_id))
            .collect::<Vec<_>>();
        let skill_limit = state.skill_limit(&self.config);
        let skill_limited = eligible
            .iter()
            .copied()
            .filter(|candidate| {
                candidate
                    .skill_ids
                    .iter()
                    .all(|skill| state.skill_count(skill) < skill_limit)
            })
            .collect::<Vec<_>>();
        if !skill_limited.is_empty() {
            eligible = skill_limited;
        }
        let new_limit = state.new_limit(&self.config);
        let new_limited = eligible
            .iter()
            .copied()
            .filter(|candidate| !candidate.is_new || state.selected_new_count < new_limit)
            .collect::<Vec<_>>();
        if !new_limited.is_empty() {
            eligible = new_limited;
        }
        eligible
    }
}

#[allow(clippy::cast_precision_loss)]
fn random_unit<R: RandomSource>(random: &mut R) -> f64 {
    let mantissa = random.next_u64() >> 11;
    mantissa as f64 / ((1_u64 << 53) as f64)
}

fn weighted_index<R: RandomSource>(
    random: &mut R,
    candidates: &[&ExerciseCandidate],
    relaxed_recent: bool,
    state: &SelectionState,
) -> usize {
    let weights: Vec<f64> = candidates
        .iter()
        .map(|candidate| {
            let anti_repeat = if relaxed_recent && state.recent.contains(&candidate.exercise_id) {
                0.10
            } else {
                1.0
            };
            candidate.factors.product() * anti_repeat
        })
        .collect();
    let total: f64 = weights.iter().sum();
    if total <= f64::EPSILON {
        #[allow(clippy::cast_possible_truncation)]
        let index = (random_unit(random) * candidates.len() as f64).floor() as usize;
        return index.min(candidates.len() - 1);
    }

    let mut threshold = random_unit(random) * total;
    for (index, weight) in weights.iter().enumerate() {
        if threshold < *weight {
            return index;
        }
        threshold -= weight;
    }
    candidates.len() - 1
}

/// Invalid selector input or configuration.
#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum SelectionError {
    /// The session planning horizon was empty.
    #[error("planned session length must be greater than zero")]
    InvalidPlannedLength,
    /// A named configuration invariant was violated.
    #[error("invalid selector configuration: {0}")]
    InvalidConfiguration(&'static str),
    /// An exercise had a negative, infinite, or not-a-number factor.
    #[error("exercise {0} has an invalid selection factor")]
    InvalidFactor(ExerciseId),
    /// An exercise had no target skills.
    #[error("exercise {0} must target at least one skill")]
    MissingTargetSkill(ExerciseId),
    /// Difficulty was outside the authored one-through-ten range.
    #[error("exercise {0} difficulty must be between 1 and 10")]
    InvalidDifficulty(ExerciseId),
}
