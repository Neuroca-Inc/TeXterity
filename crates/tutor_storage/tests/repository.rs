#![forbid(unsafe_code)]

use tutor_core::{
    AttemptId, AttemptRecord, ExerciseId, HintLevel, LessonId, LessonProgress, Mode, ProfileId,
    SessionId, SkillId, SkillProgress, TimestampMillis,
};
use tutor_storage::{Database, ResetScope, StorageError};

fn profile() -> ProfileId {
    "profile.integration".into()
}

fn attempt() -> AttemptRecord {
    AttemptRecord {
        id: AttemptId::from("attempt.001"),
        session_id: SessionId::from("session.001"),
        profile_id: profile(),
        exercise_id: ExerciseId::from("foundation.superscript.001"),
        content_version: 1,
        mode: Mode::Learning,
        started_at: TimestampMillis::new(1_000),
        response_ms: 2_500,
        correct: true,
        hint_level: HintLevel::None,
        submissions: 1,
        diagnostic_category: None,
    }
}

fn learning_bundle() -> (AttemptRecord, SkillProgress, LessonProgress) {
    let attempt = attempt();
    let skill = SkillProgress::new(profile(), SkillId::from("math.superscript"));
    let mut lesson = LessonProgress::new(profile(), LessonId::from("foundation.superscript"), 1, 1);
    lesson.record_steps(1, TimestampMillis::new(4_000));
    (attempt, skill, lesson)
}

#[test]
fn attempt_progress_export_reset_import_is_atomic_and_lossless() {
    let mut database = Database::open_in_memory().expect("database should open");
    let (attempt, skill, lesson) = learning_bundle();
    database
        .save_attempt_bundle(&attempt, &[skill], Some(&lesson))
        .expect("attempt bundle should commit");
    database
        .save_setting(&profile(), "theme", &"dark")
        .expect("setting should save");

    let original = database
        .export_profile(&profile())
        .expect("profile should export");
    let encoded = serde_json::to_string(&original).expect("export should serialize");
    assert!(!encoded.contains("learner_answer"));
    assert!(!encoded.contains("machine_id"));

    database
        .reset_profile(&profile(), ResetScope::AllProfileData)
        .expect("reset should commit");
    assert_eq!(
        database
            .progress_summary(&profile())
            .expect("summary")
            .attempts,
        0
    );

    database
        .import_profile(&original)
        .expect("valid import should commit");
    let restored = database
        .export_profile(&profile())
        .expect("restored profile should export");
    assert_eq!(restored.attempts, original.attempts);
    assert_eq!(restored.skills, original.skills);
    assert_eq!(restored.lessons, original.lessons);
    assert_eq!(restored.settings, original.settings);
}

#[test]
fn rejected_import_does_not_partially_overwrite_existing_profile() {
    let mut database = Database::open_in_memory().expect("database should open");
    let (attempt, skill, lesson) = learning_bundle();
    database
        .save_attempt_bundle(&attempt, &[skill], Some(&lesson))
        .expect("attempt bundle should commit");
    let before = database
        .export_profile(&profile())
        .expect("profile should export");

    let mut invalid = before.clone();
    invalid.attempts[0].profile_id = ProfileId::from("different.profile");
    let error = database
        .import_profile(&invalid)
        .expect_err("mixed profiles must be rejected");
    assert!(matches!(error, StorageError::Validation(_)));

    let after = database
        .export_profile(&profile())
        .expect("original profile should remain");
    assert_eq!(after.attempts, before.attempts);
    assert_eq!(after.lessons, before.lessons);
}

#[test]
fn export_file_write_is_atomic_and_preserves_replaced_copy() {
    let mut database = Database::open_in_memory().expect("database should open");
    let (attempt, skill, lesson) = learning_bundle();
    database
        .save_attempt_bundle(&attempt, &[skill], Some(&lesson))
        .expect("attempt bundle should commit");
    let export = database
        .export_profile(&profile())
        .expect("profile should export");
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("progress.json");

    assert!(export.write_atomic(&path).expect("first write").is_none());
    let preserved = export
        .write_atomic(&path)
        .expect("replacement write")
        .expect("old export should be preserved");
    assert!(preserved.exists());
    assert_eq!(
        tutor_storage::ProfileExport::read(&path).expect("export should read"),
        export
    );
}

#[test]
fn restart_queries_restore_mastery_lessons_and_recent_history() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("progress.db");
    let (attempt, mut skill, lesson) = learning_bundle();
    skill.mastery = 0.72;
    {
        let mut database = Database::open(&path)
            .expect("database should open")
            .database;
        database
            .save_attempt_bundle(&attempt, &[skill.clone()], Some(&lesson))
            .expect("bundle should commit");
    }

    let database = Database::open(&path)
        .expect("database should reopen")
        .database;
    assert_eq!(
        database
            .load_skill_progress(&profile())
            .expect("skills should load"),
        vec![skill]
    );
    assert_eq!(
        database
            .load_lesson_progress(&profile())
            .expect("lessons should load"),
        vec![lesson]
    );
    assert_eq!(
        database
            .recent_attempts(&profile(), 10)
            .expect("attempts should load"),
        vec![attempt]
    );
}
