use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use tutor_content::{ContentCatalog, ScanFormulaValidator};
use tutor_core::{AppModel, ChallengeRecord, EndlessVariant, Mode, ProfileId};
use tutor_latex::parse;
use tutor_renderer_ratex::{MathStyle, RatexEguiRenderer};
use tutor_storage::Database;

use crate::clock::PromptClock;
use crate::runtime::{SETTINGS_KEY, TutorRuntime, decode_values};
use crate::settings::AppSettings;
use crate::{AppError, AppResult};

/// Stable local paths shown in Settings and used by export/import controls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub database: PathBuf,
    pub default_export: PathBuf,
    pub default_diagnostics: PathBuf,
}

impl AppPaths {
    pub fn discover() -> AppResult<Self> {
        if let Some(path) = std::env::var_os("TEXTERITY_DATA_DIR") {
            return Self::in_directory(PathBuf::from(path));
        }
        let projects = ProjectDirs::from("com", "texterity", "TeXterity")
            .ok_or(AppError::DataDirectoryUnavailable)?;
        Self::in_directory(projects.data_dir().to_path_buf())
    }

    pub fn in_directory(data_dir: impl Into<PathBuf>) -> AppResult<Self> {
        let data_dir = data_dir.into();
        std::fs::create_dir_all(&data_dir).map_err(|source| AppError::CreateDirectory {
            path: data_dir.clone(),
            source,
        })?;
        Ok(Self {
            database: data_dir.join("progress.sqlite3"),
            default_export: data_dir.join("texterity-profile.json"),
            default_diagnostics: data_dir.join("texterity-diagnostics.json"),
            data_dir,
        })
    }
}

impl TutorRuntime {
    pub fn open(paths: AppPaths) -> AppResult<Self> {
        let catalog = ContentCatalog::built_in()?;
        let outcome = Database::open(&paths.database)?;
        let recovery_notice = outcome.recovery.map(|recovery| {
            format!(
                "A damaged progress database was preserved at {} and a fresh database was opened.",
                recovery.preserved_path.display()
            )
        });
        Self::from_parts(paths, catalog, outcome.database, recovery_notice)
    }

    pub fn open_in_directory(path: impl AsRef<Path>) -> AppResult<Self> {
        Self::open(AppPaths::in_directory(path.as_ref().to_path_buf())?)
    }

    pub fn ephemeral() -> AppResult<Self> {
        let paths = AppPaths {
            data_dir: PathBuf::from(":memory:"),
            database: PathBuf::from(":memory:"),
            default_export: PathBuf::from("texterity-profile.json"),
            default_diagnostics: PathBuf::from("texterity-diagnostics.json"),
        };
        Self::from_parts(
            paths,
            ContentCatalog::built_in()?,
            Database::open_in_memory()?,
            None,
        )
    }

    fn from_parts(
        paths: AppPaths,
        catalog: ContentCatalog,
        database: Database,
        recovery_notice: Option<String>,
    ) -> AppResult<Self> {
        let profile_id = ProfileId::from("local.default");
        database.ensure_profile(&profile_id, "Learner")?;
        let mut settings = database
            .load_setting::<AppSettings>(&profile_id, SETTINGS_KEY)?
            .unwrap_or_default();
        if settings.sanitize() {
            // Repairs include legacy shortcut migration and imported-value
            // normalization. Persist them immediately so every later launch
            // observes the same safe settings without a storage migration.
            database.save_setting(&profile_id, SETTINGS_KEY, &settings)?;
        }
        let export = database.export_profile(&profile_id)?;
        let skills = export
            .skills
            .into_iter()
            .map(|item| (item.skill_id.clone(), item))
            .collect();
        let lessons = export
            .lessons
            .into_iter()
            .map(|item| (item.lesson_id.clone(), item))
            .collect();
        let attempted = export
            .attempts
            .iter()
            .map(|item| item.exercise_id.clone())
            .collect();
        let challenge_records = decode_values(export.challenge_records)
            .into_iter()
            .map(|item: ChallengeRecord| (item.challenge_id.clone(), item))
            .collect();
        let achievements = decode_values(export.achievements);
        let summary = database.progress_summary(&profile_id)?;
        Ok(Self {
            model: AppModel::default(),
            catalog,
            database,
            paths,
            profile_id,
            settings,
            summary,
            skills,
            lessons,
            challenge_records,
            achievements,
            attempted,
            selected_mode: Mode::Learning,
            endless_variant: EndlessVariant::Practice,
            endless_pool_id: None,
            endless_planner: None,
            focus_recommendations: Vec::new(),
            focus_before: BTreeMap::new(),
            skill_before: BTreeMap::new(),
            tutorial: None,
            renderer: RatexEguiRenderer::new(),
            formula: None,
            feedback: None,
            user_error: None,
            notification: None,
            recovery_notice,
            guide_visible: false,
            challenge_hints_enabled: false,
            hinted_regions: BTreeSet::new(),
            pending_attempt: None,
            pending_sound: None,
            prompt_clock: PromptClock::new(),
            id_counter: 0,
            longest_clean_streak: 0,
        })
    }
}

/// Native, display-free package smoke used by installers and clean machines.
pub fn headless_self_check() -> AppResult<String> {
    let paths = AppPaths::discover()?;
    let catalog = ContentCatalog::built_in()?;
    catalog.validate(&ScanFormulaValidator).map_err(|report| {
        let detail = report.issues.first().map_or_else(
            || "unknown validation error".to_owned(),
            |issue| issue.message.clone(),
        );
        AppError::MissingContent(format!("built-in validation: {detail}"))
    })?;
    let tree = parse("x^{2}")?;
    let mut renderer = RatexEguiRenderer::new();
    let layout = renderer.layout(&tree, MathStyle::Display)?;
    if layout.display_item_count() == 0
        || !layout
            .hit_regions
            .iter()
            .any(|region| region.metadata.tooltip.original_fragment == "^{2}")
    {
        return Err(AppError::MissingContent(
            "self-check exponent mapping".to_owned(),
        ));
    }
    let outcome = Database::open(&paths.database)?;
    outcome.database.integrity_check()?;
    Ok(format!(
        "TeXterity self-check OK: {} display items, {} hit regions, SQLite healthy at {}",
        layout.display_item_count(),
        layout.hit_regions.len(),
        paths.database.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_persists_repaired_settings_under_the_existing_key() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let paths = AppPaths::in_directory(directory.path()).expect("application paths");
        let profile_id = ProfileId::from("local.default");

        let outcome = Database::open(&paths.database).expect("database");
        outcome
            .database
            .ensure_profile(&profile_id, "Learner")
            .expect("profile");
        let legacy = AppSettings {
            theme: crate::settings::ThemeChoice::System,
            shortcuts: crate::settings::ShortcutSettings {
                submit: "Enter".to_owned(),
                submit_and_advance: "Ctrl+Enter".to_owned(),
                guide: " alt + g ".to_owned(),
                ..crate::settings::ShortcutSettings::default()
            },
            ..AppSettings::default()
        };
        outcome
            .database
            .save_setting(&profile_id, SETTINGS_KEY, &legacy)
            .expect("legacy settings");
        drop(outcome.database);

        let runtime = TutorRuntime::open(paths.clone()).expect("runtime");
        assert_eq!(
            runtime.settings().theme,
            crate::settings::ThemeChoice::System
        );
        assert_eq!(runtime.settings().shortcuts.submit, "Ctrl+Enter");
        assert_eq!(
            runtime.settings().shortcuts.submit_and_advance,
            "Ctrl+Shift+Enter"
        );
        assert_eq!(runtime.settings().shortcuts.guide, "Alt+G");
        drop(runtime);

        let reopened = Database::open(&paths.database).expect("reopened database");
        let stored = reopened
            .database
            .load_setting::<AppSettings>(&profile_id, SETTINGS_KEY)
            .expect("load repaired settings")
            .expect("stored settings");
        assert_eq!(stored.shortcuts.submit, "Ctrl+Enter");
        assert_eq!(stored.shortcuts.submit_and_advance, "Ctrl+Shift+Enter");
        assert_eq!(stored.shortcuts.guide, "Alt+G");
    }
}
