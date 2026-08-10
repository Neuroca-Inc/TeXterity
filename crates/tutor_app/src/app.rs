use std::collections::VecDeque;

use eframe::egui;
use tutor_core::{AppRoute, CommandId, SessionId};
use tutor_renderer_ratex::FormulaLayout;
use tutor_storage::ResetScope;

use crate::assets::{self, LucideIcon};
use crate::screens;
use crate::settings::AppSettings;
use crate::sound::SoundPlayer;
use crate::theme::{self, ThemeTokens};
use crate::{AppResult, FormulaInteraction, TutorRuntime};

#[derive(Debug)]
pub(crate) struct ReferencePreview {
    pub source: String,
    pub profile: Option<String>,
    pub layout: FormulaLayout,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ProgressSection {
    #[default]
    Overview,
    Skills,
    History,
    Records,
    Data,
}

/// Complete eframe application state.
#[derive(Debug)]
pub struct TutorApp {
    pub(crate) runtime: TutorRuntime,
    pub(crate) formula_interaction: FormulaInteraction,
    pub(crate) interaction_exercise: Option<tutor_core::ExerciseId>,
    pub(crate) reference_interaction: FormulaInteraction,
    pub(crate) reference_search: String,
    pub(crate) reference_preview: Option<ReferencePreview>,
    pub(crate) reset_confirmation: Option<ResetScope>,
    pub(crate) leave_confirmation: bool,
    pub(crate) pending_leave_route: Option<AppRoute>,
    pub(crate) session_return: Option<SessionId>,
    pub(crate) recent_errors: VecDeque<String>,
    pub(crate) include_progress_in_diagnostics: bool,
    pub(crate) sound_player: SoundPlayer,
    pub(crate) tokens: ThemeTokens,
    pub(crate) rail_overlay_open: bool,
    pub(crate) hint_panel_open: bool,
    pub(crate) session_overflow_open: bool,
    pub(crate) answer_focus_key: Option<String>,
    pub(crate) progress_section: ProgressSection,
    pub(crate) settings_draft: Option<AppSettings>,
    pub(crate) settings_error: Option<String>,
    route_epoch: u64,
    last_route: AppRoute,
}

impl TutorApp {
    pub fn open(context: &eframe::CreationContext<'_>) -> AppResult<Self> {
        assets::install(&context.egui_ctx);
        let paths = crate::AppPaths::discover()?;
        let runtime = TutorRuntime::open(paths)?;
        Ok(Self::from_runtime(runtime))
    }

    fn from_runtime(runtime: TutorRuntime) -> Self {
        let recent_errors = runtime.recovery_notice.clone().into_iter().collect();
        let last_route = runtime.model().route.clone();
        Self {
            runtime,
            formula_interaction: FormulaInteraction::default(),
            interaction_exercise: None,
            reference_interaction: FormulaInteraction::default(),
            reference_search: String::new(),
            reference_preview: None,
            reset_confirmation: None,
            leave_confirmation: false,
            pending_leave_route: None,
            session_return: None,
            recent_errors,
            include_progress_in_diagnostics: false,
            sound_player: SoundPlayer::default(),
            tokens: ThemeTokens::dark(false),
            rail_overlay_open: false,
            hint_panel_open: false,
            session_overflow_open: false,
            answer_focus_key: None,
            progress_section: ProgressSection::Overview,
            settings_draft: None,
            settings_error: None,
            route_epoch: 0,
            last_route,
        }
    }

    pub(crate) fn report(&mut self, result: AppResult<()>) {
        match result {
            Ok(()) => self.play_pending_sound(),
            Err(error) => {
                self.runtime.pending_sound = None;
                tracing::error!(error = %error, "application action failed");
                let message = error.user_message();
                self.record_error(message.clone());
                self.runtime.user_error = Some(message);
            }
        }
    }

    pub(crate) fn navigate(&mut self, route: AppRoute) {
        let result = self.runtime.navigate(route);
        self.report(result);
    }

    pub(crate) fn request_leave_to(&mut self, route: AppRoute) {
        self.pending_leave_route = Some(route);
        self.leave_confirmation = true;
    }

    pub(crate) fn open_reference(&mut self, fragment: Option<String>) {
        let command = fragment
            .as_deref()
            .and_then(|source| self.command_for_fragment(source));
        if let Some(command) = &command {
            self.reference_search = command.to_string();
        } else if let Some(fragment) = fragment {
            self.reference_search = fragment;
        }
        self.open_auxiliary(AppRoute::CommandReference(command));
    }

    fn command_for_fragment(&self, fragment: &str) -> Option<CommandId> {
        let fragment = fragment.trim();
        let marker = fragment
            .starts_with('^')
            .then_some("^")
            .or_else(|| fragment.starts_with('_').then_some("_"));
        let command = marker
            .and_then(|marker| {
                self.runtime
                    .catalog()
                    .commands()
                    .iter()
                    .find(|command| command.canonical == marker)
            })
            .or_else(|| {
                self.runtime
                    .catalog()
                    .commands()
                    .iter()
                    .filter(|command| {
                        let canonical = command.canonical.as_str();
                        canonical != "{}"
                            && (fragment.starts_with(canonical)
                                || (canonical.starts_with('\\') && fragment.contains(canonical))
                                || command
                                    .examples
                                    .iter()
                                    .any(|example| example.source.contains(fragment)))
                    })
                    .max_by_key(|command| command.canonical.len())
            })?;
        Some(CommandId::from(command.canonical.clone()))
    }

    pub(crate) fn open_auxiliary(&mut self, route: AppRoute) {
        if let Some(session_id) = self.runtime.model().session.as_ref().and_then(|session| {
            (!session.phase.is_terminal()).then_some(session.plan.session_id.clone())
        }) {
            self.session_return = Some(session_id);
            self.runtime.exclude_prompt_time(true);
        }
        self.navigate(route);
    }

    pub(crate) fn return_to_session(&mut self) {
        let Some(session_id) = self.session_return.take() else {
            return;
        };
        self.runtime.exclude_prompt_time(false);
        self.navigate(AppRoute::Session(session_id));
    }

    pub(crate) fn prepare_reference(
        &mut self,
        source: &str,
        profile: Option<&str>,
    ) -> AppResult<()> {
        if self.reference_preview.as_ref().is_some_and(|preview| {
            preview.source == source && preview.profile.as_deref() == profile
        }) {
            return Ok(());
        }
        let layout = crate::prepare_reference_layout(&mut self.runtime.renderer, source, profile)?;
        self.reference_preview = Some(ReferencePreview {
            source: source.to_owned(),
            profile: profile.map(str::to_owned),
            layout,
        });
        self.reference_interaction.reset();
        Ok(())
    }

    fn sync_route_state(&mut self) {
        let route = self.runtime.model().route.clone();
        if route == self.last_route {
            return;
        }
        self.last_route = route;
        self.route_epoch = self.route_epoch.wrapping_add(1);
        self.rail_overlay_open = false;
        self.session_overflow_open = false;
        self.settings_error = None;
        if !matches!(self.last_route, AppRoute::Settings) {
            self.settings_draft = None;
        }
    }

    fn rail(&mut self, root: &mut egui::Ui) {
        let narrow = root.available_width() < 1_180.0;
        let collapsed = self.runtime.settings().sidebar_collapsed || narrow;
        let width = if collapsed { 64.0 } else { 232.0 };
        egui::Panel::left("contextual-navigation")
            .exact_size(width)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(self.tokens.rail)
                    .stroke(egui::Stroke::new(1.0, self.tokens.border))
                    .inner_margin(egui::Margin::symmetric(10, 14)),
            )
            .show(root, |ui| self.rail_contents(ui, !collapsed, narrow));

        if narrow && self.rail_overlay_open {
            let position = root.ctx().content_rect().left_top();
            egui::Area::new("navigation-overlay".into())
                .order(egui::Order::Foreground)
                .fixed_pos(position)
                .show(root.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(self.tokens.rail)
                        .stroke(egui::Stroke::new(1.0, self.tokens.border))
                        .inner_margin(egui::Margin::symmetric(12, 14))
                        .show(ui, |ui| {
                            ui.set_width(208.0);
                            ui.set_min_height(root.ctx().content_rect().height() - 28.0);
                            self.rail_contents(ui, true, true);
                        });
                });
        }
    }

    fn rail_contents(&mut self, ui: &mut egui::Ui, expanded: bool, narrow: bool) {
        ui.set_min_height(ui.available_height());
        ui.horizontal(|ui| {
            let logo = assets::logo(ui, 38.0);
            let home = ui
                .interact(logo.rect, ui.id().with("logo-home"), egui::Sense::click())
                .on_hover_text("Home");
            home.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "TeXterity Home")
            });
            if home.clicked() {
                if self.active_session_id().is_some() {
                    self.request_leave_to(AppRoute::Home);
                } else {
                    self.navigate(AppRoute::Home);
                }
            }
            if expanded {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if assets::icon_button(
                        ui,
                        LucideIcon::PanelLeftClose,
                        "Collapse navigation",
                        18.0,
                        self.tokens.muted_text,
                    )
                    .clicked()
                    {
                        if narrow {
                            self.rail_overlay_open = false;
                        } else {
                            self.set_sidebar_collapsed(true);
                        }
                    }
                });
            }
        });
        if !expanded {
            ui.add_space(10.0);
            if assets::icon_button(
                ui,
                if narrow {
                    LucideIcon::Menu
                } else {
                    LucideIcon::PanelLeftOpen
                },
                "Open navigation",
                18.0,
                self.tokens.muted_text,
            )
            .clicked()
            {
                if narrow {
                    self.rail_overlay_open = true;
                } else {
                    self.set_sidebar_collapsed(false);
                }
            }
        }
        ui.add_space(28.0);

        if self.active_session_id().is_some() {
            self.session_rail(ui, expanded);
        } else {
            self.standard_rail(ui, expanded);
        }
    }

    fn standard_rail(&mut self, ui: &mut egui::Ui, expanded: bool) {
        let route = self.runtime.model().route.clone();
        for (label, icon, target) in [
            ("Learn", LucideIcon::BookOpen, AppRoute::Curriculum),
            ("Practice", LucideIcon::Dumbbell, AppRoute::ModeSelect),
            (
                "Progress",
                LucideIcon::ChartNoAxesCombined,
                AppRoute::Progress,
            ),
            (
                "Reference",
                LucideIcon::LibraryBig,
                AppRoute::CommandReference(None),
            ),
            ("Achievements", LucideIcon::Trophy, AppRoute::Achievements),
        ] {
            let selected = route_family(&route) == route_family(&target);
            if rail_item(ui, label, icon, selected, expanded, self.tokens).clicked() {
                self.navigate(target);
            }
            ui.add_space(4.0);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            if rail_item(
                ui,
                "Settings",
                LucideIcon::Settings,
                route == AppRoute::Settings,
                expanded,
                self.tokens,
            )
            .clicked()
            {
                self.navigate(AppRoute::Settings);
            }
        });
    }

    fn session_rail(&mut self, ui: &mut egui::Ui, expanded: bool) {
        let route = self.runtime.model().route.clone();
        if matches!(route, AppRoute::CommandReference(_) | AppRoute::Settings) {
            if rail_item(
                ui,
                "Return to lesson",
                LucideIcon::ArrowLeft,
                false,
                expanded,
                self.tokens,
            )
            .clicked()
            {
                self.return_to_session();
            }
            ui.add_space(18.0);
        }
        if expanded {
            ui.label(
                egui::RichText::new("CURRENT LESSON")
                    .size(12.0)
                    .strong()
                    .color(self.tokens.muted_text),
            );
            ui.add_space(10.0);
            if let Some(session) = self.runtime.model().session.as_ref() {
                if let Some(lesson) = session
                    .plan
                    .lesson_id
                    .as_ref()
                    .and_then(|id| self.runtime.catalog().lesson(id))
                {
                    ui.label(
                        egui::RichText::new(screens::home::track_title(&lesson.track))
                            .size(13.0)
                            .color(self.tokens.accent),
                    );
                    ui.strong(&lesson.title);
                } else {
                    ui.strong(crate::planner::mode_name(session.plan.mode));
                }
                ui.add_space(14.0);
                let total = session.plan.exercises.len();
                let current = session.current_index.saturating_add(1).min(total);
                ui.label(format!("Exercise {current} of {total}"));
                ui.add(
                    egui::ProgressBar::new(if total == 0 {
                        0.0
                    } else {
                        current as f32 / total as f32
                    })
                    .desired_height(4.0)
                    .fill(self.tokens.accent),
                );
            }
        } else {
            ui.label(assets::icon(LucideIcon::BookOpen, 19.0, self.tokens.accent))
                .on_hover_text("Current lesson");
        }

        ui.allocate_ui_with_layout(
            ui.available_size(),
            egui::Layout::bottom_up(egui::Align::LEFT),
            |ui| {
                if rail_item(
                    ui,
                    "Settings",
                    LucideIcon::Settings,
                    route == AppRoute::Settings,
                    expanded,
                    self.tokens,
                )
                .clicked()
                {
                    self.open_auxiliary(AppRoute::Settings);
                }
                if rail_item(
                    ui,
                    "Reference",
                    LucideIcon::LibraryBig,
                    matches!(route, AppRoute::CommandReference(_)),
                    expanded,
                    self.tokens,
                )
                .clicked()
                {
                    self.open_auxiliary(AppRoute::CommandReference(None));
                }
            },
        );
    }

    fn set_sidebar_collapsed(&mut self, collapsed: bool) {
        if self.runtime.settings().sidebar_collapsed == collapsed {
            return;
        }
        self.runtime.settings_mut().sidebar_collapsed = collapsed;
        let result = self.runtime.save_settings();
        self.report(result);
    }

    fn active_session_id(&self) -> Option<SessionId> {
        self.runtime.model().session.as_ref().and_then(|session| {
            (!session.phase.is_terminal()).then_some(session.plan.session_id.clone())
        })
    }

    fn notices(&mut self, root: &mut egui::Ui, workbench: bool) {
        let recovery = self.runtime.recovery_notice.clone();
        let error = self.runtime.user_error.clone();
        let notification = self.runtime.notification.clone();
        if recovery.is_none() && error.is_none() && notification.is_none() {
            return;
        }
        if workbench {
            if recovery.is_none() && error.is_none() {
                return;
            }
            let screen = root.ctx().content_rect();
            let width = 480.0_f32.min(screen.width() - 24.0);
            egui::Area::new("application-notice-overlay".into())
                .order(egui::Order::Foreground)
                .fixed_pos(egui::pos2(
                    screen.center().x - width * 0.5,
                    screen.top() + 12.0,
                ))
                .show(root.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(self.tokens.surface)
                        .stroke(egui::Stroke::new(1.0, self.tokens.border))
                        .corner_radius(5.0)
                        .inner_margin(egui::Margin::symmetric(14, 8))
                        .show(ui, |ui| {
                            ui.set_width(width - 28.0);
                            if let Some(message) = recovery {
                                notice_row(
                                    ui,
                                    "Recovery",
                                    &message,
                                    self.tokens.accent_warm,
                                    || self.runtime.recovery_notice = None,
                                );
                            }
                            if let Some(message) = error {
                                notice_row(
                                    ui,
                                    "Action needed",
                                    &message,
                                    self.tokens.error,
                                    || self.runtime.user_error = None,
                                );
                            }
                        });
                });
            return;
        }
        egui::Panel::top("application-notices")
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(self.tokens.surface)
                    .stroke(egui::Stroke::new(1.0, self.tokens.border))
                    .inner_margin(egui::Margin::symmetric(18, 10)),
            )
            .show(root, |ui| {
                if let Some(message) = recovery {
                    notice_row(ui, "Recovery", &message, self.tokens.accent_warm, || {
                        self.runtime.recovery_notice = None;
                    });
                }
                if let Some(message) = error {
                    notice_row(ui, "Action needed", &message, self.tokens.error, || {
                        self.runtime.user_error = None;
                    });
                }
                if let Some(message) = notification {
                    notice_row(ui, "Achievement", &message, self.tokens.success, || {
                        self.runtime.notification = None;
                    });
                }
            });
    }

    fn confirm_leave(&mut self, context: &egui::Context) {
        if !self.leave_confirmation {
            return;
        }
        let response = egui::Modal::new("leave-session-modal".into())
            .backdrop_color(egui::Color32::from_black_alpha(176))
            .frame(
                egui::Frame::new()
                    .fill(self.tokens.surface)
                    .stroke(egui::Stroke::new(1.0, self.tokens.border))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::same(24)),
            )
            .show(context, |ui| {
                ui.set_max_width(440.0);
                ui.heading("Leave this session?");
                ui.label(
                    "The session will be marked abandoned. Attempts already saved remain intact.",
                );
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if ui.button("Keep learning").clicked() {
                        self.leave_confirmation = false;
                        self.pending_leave_route = None;
                    }
                    if ui.button("Leave session").clicked() {
                        self.leave_confirmation = false;
                        let target = self.pending_leave_route.take().unwrap_or(AppRoute::Home);
                        let result = self
                            .runtime
                            .abandon_session()
                            .and_then(|()| self.runtime.navigate(target));
                        self.report(result);
                    }
                });
            });
        if response.should_close() {
            self.leave_confirmation = false;
            self.pending_leave_route = None;
        }
    }
}

impl eframe::App for TutorApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        self.tokens = theme::apply(&context, self.runtime.settings());
        self.sync_route_state();
        let route = self.runtime.model().route.clone();
        let workbench = matches!(route, AppRoute::Session(_));
        if !workbench {
            self.rail(ui);
        }
        self.notices(ui, workbench);
        let owns_scroll = matches!(
            route,
            AppRoute::Progress | AppRoute::CommandReference(_) | AppRoute::Settings
        );
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(self.tokens.background)
                    .inner_margin(if workbench { 20.0 } else { 30.0 }),
            )
            .show(ui, |ui| {
                if workbench || owns_scroll {
                    screens::show(self, ui);
                } else {
                    let scroll_id = ("route-scroll", route_family(&route), self.route_epoch);
                    egui::ScrollArea::vertical()
                        .id_salt(scroll_id)
                        .auto_shrink([false, false])
                        .show(ui, |ui| screens::show(self, ui));
                }
            });
        self.confirm_leave(&context);
    }
}

fn rail_item(
    ui: &mut egui::Ui,
    label: &str,
    icon: LucideIcon,
    selected: bool,
    expanded: bool,
    tokens: ThemeTokens,
) -> egui::Response {
    let size = egui::vec2(if expanded { ui.available_width() } else { 42.0 }, 40.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let fill = if selected {
        tokens.surface
    } else if response.hovered() {
        tokens.raised
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 4.0, fill);
    if selected {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.left_top(), egui::vec2(3.0, rect.height())),
            2.0,
            tokens.accent,
        );
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(9.0)), |ui| {
        ui.horizontal_centered(|ui| {
            ui.label(assets::icon(
                icon,
                18.0,
                if selected { tokens.accent } else { tokens.text },
            ));
            if expanded {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(label).size(15.0).color(if selected {
                    tokens.text
                } else {
                    tokens.muted_text
                }));
            }
        });
    });
    let response = response.on_hover_text(label);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response
}

fn notice_row(
    ui: &mut egui::Ui,
    title: &str,
    message: &str,
    color: egui::Color32,
    dismiss: impl FnOnce(),
) {
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(color, egui::RichText::new(title).strong());
        ui.label(message);
        if ui.small_button("Dismiss").clicked() {
            dismiss();
        }
    });
}

fn route_family(route: &AppRoute) -> &'static str {
    match route {
        AppRoute::Home => "home",
        AppRoute::ModeSelect => "modes",
        AppRoute::Curriculum | AppRoute::LessonOverview(_) => "learn",
        AppRoute::Session(_) | AppRoute::SessionResults(_) => "session",
        AppRoute::Progress => "progress",
        AppRoute::CommandReference(_) => "reference",
        AppRoute::Achievements => "achievements",
        AppRoute::Settings => "settings",
        AppRoute::About => "about",
    }
}

#[allow(dead_code)]
fn _command_route(command: CommandId) -> AppRoute {
    AppRoute::CommandReference(Some(command))
}

#[cfg(test)]
mod ui_snapshots {
    use egui_kittest::kittest::Queryable;
    use egui_kittest::{Harness, SnapshotResults};
    use tutor_core::{
        ChallengeId, Mode, ProfileId, SessionPhase, SessionResult, SkillId, SkillProgress,
        TimestampMillis,
    };

    use super::*;
    use crate::TutorialStage;
    use crate::settings::{AppSettings, ThemeChoice};

    #[derive(Clone, Copy)]
    enum Scene {
        Home,
        Curriculum,
        Practice,
        Progress,
        Reference,
        Achievements,
        Settings,
        About,
        Results,
        Session,
    }

    #[test]
    fn major_routes_match_reviewed_dark_snapshots() {
        let mut results = SnapshotResults::new();
        for (scene, name) in [
            (Scene::Home, "route_home_dark_1536x1024"),
            (Scene::Curriculum, "route_curriculum_dark_1536x1024"),
            (Scene::Practice, "route_practice_dark_1536x1024"),
            (Scene::Progress, "route_progress_dark_1536x1024"),
            (Scene::Reference, "route_reference_dark_1536x1024"),
            (Scene::Achievements, "route_achievements_dark_1536x1024"),
            (Scene::Settings, "route_settings_dark_1536x1024"),
            (Scene::About, "route_about_dark_1536x1024"),
            (Scene::Results, "route_results_dark_1536x1024"),
        ] {
            results.extend(snapshot(
                scene,
                name,
                [1_536.0, 1_024.0],
                ThemeChoice::Dark,
                false,
                1.0,
            ));
        }
        results.unwrap();
    }

    #[test]
    fn workbench_matches_each_supported_theme_and_scale() {
        let mut results = SnapshotResults::new();
        for (name, size, theme, high_contrast, scale) in [
            (
                "session_dark_1536x1024",
                [1_536.0, 1_024.0],
                ThemeChoice::Dark,
                false,
                1.0,
            ),
            (
                "session_dark_1024x700",
                [1_024.0, 700.0],
                ThemeChoice::Dark,
                false,
                1.0,
            ),
            (
                "session_light_1024x700",
                [1_024.0, 700.0],
                ThemeChoice::Light,
                false,
                1.0,
            ),
            (
                "session_dark_high_contrast_1024x700",
                [1_024.0, 700.0],
                ThemeChoice::Dark,
                true,
                1.0,
            ),
            (
                "session_light_high_contrast_1024x700",
                [1_024.0, 700.0],
                ThemeChoice::Light,
                true,
                1.0,
            ),
            (
                "session_dark_200_percent_1024x700",
                [1_024.0, 700.0],
                ThemeChoice::Dark,
                false,
                2.0,
            ),
        ] {
            results.extend(snapshot(
                Scene::Session,
                name,
                size,
                theme,
                high_contrast,
                scale,
            ));
        }
        results.unwrap();
    }

    #[test]
    fn workbench_keyboard_focus_and_accessibility_contract() {
        let mut harness = Harness::builder()
            .with_size([1_024.0, 700.0])
            .build_eframe(|context| {
                assets::install(&context.egui_ctx);
                let mut runtime = TutorRuntime::ephemeral().expect("ephemeral runtime");
                prepare_session(&mut runtime);
                TutorApp::from_runtime(runtime)
            });
        harness.run();

        assert_eq!(
            harness
                .query_all_by_role_and_label(egui::accesskit::Role::Button, "Hint")
                .count(),
            1,
            "the workbench exposes exactly one Hint action"
        );
        assert!(harness.query_by_label("Open navigation").is_some());
        assert!(harness.query_by_label("Reference").is_some());
        assert!(harness.query_by_label("Settings").is_some());
        assert!(
            harness
                .query_by_label("Rendered formula. Focus to navigate syntax regions.")
                .is_some()
        );
        let primary_action_rect = harness.get_by_label("Check answer").rect();
        assert!(
            primary_action_rect.max.y <= 700.0,
            "the primary action must stay inside the minimum-height viewport; got {primary_action_rect:?}"
        );

        {
            let editor = harness.get_by_role(egui::accesskit::Role::MultilineTextInput);
            editor.focus();
        }
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();
        let session = harness
            .state()
            .runtime
            .model()
            .session
            .as_ref()
            .expect("active session");
        assert_eq!(session.answer, "\n");
        assert_eq!(session.submissions_for_prompt, 0);

        harness.key_press(egui::Key::Tab);
        harness.run();
        assert!(
            !harness
                .get_by_role(egui::accesskit::Role::MultilineTextInput)
                .is_focused(),
            "Tab must leave the editor"
        );
        harness.run();
        assert!(
            !harness
                .get_by_role(egui::accesskit::Role::MultilineTextInput)
                .is_focused(),
            "one-shot autofocus must not steal focus back"
        );

        let canonical = harness
            .state()
            .runtime
            .current_exercise()
            .expect("current exercise")
            .canonical_latex
            .clone();
        harness
            .state_mut()
            .runtime
            .answer_changed(canonical)
            .expect("canonical answer");
        {
            let editor = harness.get_by_role(egui::accesskit::Role::MultilineTextInput);
            editor.focus();
        }
        harness.run();
        harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::Enter);
        harness.run();
        let session = harness
            .state()
            .runtime
            .model()
            .session
            .as_ref()
            .expect("feedback session");
        assert_eq!(session.current_index, 0);
        assert_eq!(session.phase, tutor_core::SessionPhase::FeedbackShown);

        harness.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::Enter);
        harness.run();
        assert_eq!(
            harness
                .state()
                .runtime
                .model()
                .session
                .as_ref()
                .expect("advanced session")
                .current_index,
            1,
            "either check shortcut advances exactly once during feedback"
        );

        {
            let editor = harness.get_by_role(egui::accesskit::Role::MultilineTextInput);
            editor.focus();
        }
        harness.run();
        assert_eq!(
            harness
                .state()
                .runtime
                .model()
                .session
                .as_ref()
                .expect("active session before key repeat")
                .submissions_for_prompt,
            0,
            "advancing to a fresh prompt must reset its submission count"
        );
        harness.key_down_modifiers(egui::Modifiers::CTRL, egui::Key::Enter);
        harness.run();
        assert_eq!(
            harness
                .state()
                .runtime
                .model()
                .session
                .as_ref()
                .expect("active session after initial key-down")
                .submissions_for_prompt,
            1,
            "the initial non-repeat check chord submits once"
        );
        harness.event_modifiers(
            egui::Event::Key {
                key: egui::Key::Enter,
                pressed: true,
                modifiers: egui::Modifiers::CTRL,
                repeat: true,
                physical_key: None,
            },
            egui::Modifiers::CTRL,
        );
        harness.run();
        assert_eq!(
            harness
                .state()
                .runtime
                .model()
                .session
                .as_ref()
                .expect("active session")
                .submissions_for_prompt,
            1,
            "key-repeat events must not submit a second time"
        );
        harness.key_up(egui::Key::Enter);
    }

    #[test]
    fn fresh_profile_completes_grouping_tutorial_through_the_real_ui() {
        let mut harness = app_harness(TutorRuntime::ephemeral().expect("ephemeral runtime"));
        harness.run();

        click_label(&mut harness, "Choose a lesson");
        assert!(harness.query_by_label("Group with Braces").is_some());
        click_label(&mut harness, "Start Tutorial");

        assert!(harness.query_by_label("LESSON BRIEF").is_some());
        click_label(&mut harness, "Try it");
        assert_eq!(
            harness
                .state()
                .runtime
                .tutorial_state()
                .map(|state| state.stage),
            Some(TutorialStage::CompleteFragment)
        );

        replace_multiline_editor(&mut harness, "{x+z}");
        click_label(&mut harness, "Check fragment");
        assert_eq!(
            harness
                .state()
                .runtime
                .tutorial_state()
                .map(|state| state.stage),
            Some(TutorialStage::Production)
        );
        assert!(harness.query_by_label("SOURCE OBJECTIVE").is_some());
        assert!(
            harness
                .query_all_by_label_contains("group the highlighted expression")
                .next()
                .is_some()
        );

        let hovered = hover_formula_fragment(&mut harness, |fragment| fragment == "+");
        assert_eq!(hovered, "+");
        assert!(harness.query_by_label("+").is_some());

        replace_multiline_editor(&mut harness, "{x+z}");
        click_label(&mut harness, "Check answer");
        assert!(harness.query_by_label("Correct").is_some());

        let runtime = &harness.state().runtime;
        assert_eq!(runtime.summary().attempts, 1);
        let braces = runtime
            .skills()
            .get(&SkillId::from("syntax.braces"))
            .expect("braces evidence");
        assert_eq!(braces.independent_correct_attempts, 1);
        let persisted = runtime
            .database
            .export_profile(&runtime.profile_id)
            .expect("persisted profile");
        assert_eq!(persisted.attempts.len(), 1);
        assert_eq!(
            persisted.attempts[0].exercise_id.as_str(),
            "foundation.grouping.001"
        );

        click_label(&mut harness, "Continue");
        assert_eq!(
            harness
                .state()
                .runtime
                .model()
                .session
                .as_ref()
                .expect("continued session")
                .current_index,
            1
        );
    }

    #[test]
    fn brace_free_counterfactual_is_rejected_without_independent_mastery() {
        let mut harness = app_harness(TutorRuntime::ephemeral().expect("ephemeral runtime"));
        harness.run();
        click_label(&mut harness, "Choose a lesson");
        click_action_near_label(&mut harness, "Group with Braces", "Practice");
        assert!(harness.query_by_label("SOURCE OBJECTIVE").is_some());

        replace_multiline_editor(&mut harness, "x+z");
        click_label(&mut harness, "Check answer");

        assert!(harness.query_by_label("Needs revision").is_some());
        assert!(matches!(
            harness.state().runtime.feedback(),
            Some(crate::Feedback::Incorrect { .. })
        ));
        assert_eq!(harness.state().runtime.summary().attempts, 1);
        let braces = harness
            .state()
            .runtime
            .skills()
            .get(&SkillId::from("syntax.braces"))
            .expect("incorrect attempt is persisted as evidence");
        assert_eq!(braces.independent_correct_attempts, 0);
        assert_eq!(braces.mastery, 0.0);
        assert_eq!(braces.incorrect_attempts, 1);
    }

    #[test]
    fn visual_reconstruction_accepts_equivalent_superscript_source_through_ui() {
        let mut runtime = TutorRuntime::ephemeral().expect("ephemeral runtime");
        seed_stable_skill(&mut runtime, "syntax.braces");
        seed_stable_skill(&mut runtime, "math.symbols");
        let mut harness = app_harness(runtime);
        harness.run();

        click_label(&mut harness, "Choose a lesson");
        assert!(harness.query_by_label("Raise the Power").is_some());
        click_action_near_label(&mut harness, "Raise the Power", "Practice");
        assert_eq!(
            harness
                .state()
                .runtime
                .current_exercise_id()
                .map(tutor_core::ExerciseId::as_str),
            Some("foundation.superscript.001")
        );
        assert!(harness.query_by_label("SOURCE OBJECTIVE").is_none());
        assert!(harness.query_by_label("EXACT-SOURCE DRILL").is_none());

        replace_multiline_editor(&mut harness, "x^2");
        click_label(&mut harness, "Check answer");
        assert!(harness.query_by_label("Correct").is_some());
        assert_eq!(
            harness
                .state()
                .runtime
                .skills()
                .get(&SkillId::from("math.superscript"))
                .map(|progress| progress.independent_correct_attempts),
            Some(1)
        );
    }

    #[test]
    fn exact_source_drill_rejects_equivalent_source_then_accepts_exact_text() {
        let mut harness = app_harness(TutorRuntime::ephemeral().expect("ephemeral runtime"));
        harness.run();
        click_label(&mut harness, "Choose a lesson");
        click_action_near_label(&mut harness, "Group with Braces", "Practice");

        {
            let app = harness.state_mut();
            let session = app
                .runtime
                .model
                .session
                .as_mut()
                .expect("grouping session");
            session.current_index = 13;
            session.phase = SessionPhase::PromptShown;
            session.answer.clear();
            session.submissions_for_prompt = 0;
            session.pending_submission = None;
            app.runtime.reset_prompt_ui();
            app.runtime.refresh_formula().expect("exact-source formula");
            app.answer_focus_key = None;
            app.interaction_exercise = None;
            app.formula_interaction.reset();
        }
        harness.run();

        let canonical = harness
            .state()
            .runtime
            .current_exercise()
            .expect("exact-source exercise")
            .canonical_latex
            .clone();
        assert_eq!(
            harness
                .state()
                .runtime
                .current_exercise_id()
                .map(tutor_core::ExerciseId::as_str),
            Some("foundation.grouping.014")
        );
        assert!(harness.query_by_label("EXACT-SOURCE DRILL").is_some());
        assert!(harness.query_by_label(&canonical).is_some());

        replace_multiline_editor(&mut harness, "(r+1)(y-1)");
        click_label(&mut harness, "Check answer");
        assert!(harness.query_by_label("Needs revision").is_some());
        assert!(matches!(
            harness.state().runtime.feedback(),
            Some(crate::Feedback::Incorrect { .. })
        ));

        replace_multiline_editor(&mut harness, &canonical);
        click_label(&mut harness, "Check answer");
        assert!(
            harness.query_by_label("Correct").is_some(),
            "exact source feedback: {:?}; answer: {:?}",
            harness.state().runtime.feedback(),
            harness
                .state()
                .runtime
                .model()
                .session
                .as_ref()
                .map(|session| (session.answer.as_str(), session.submissions_for_prompt))
        );
        assert_eq!(harness.state().runtime.summary().attempts, 2);
    }

    #[test]
    fn representative_curriculum_contracts_submit_through_real_workbench_ui() {
        struct Case {
            lesson_id: &'static str,
            exercise_id: &'static str,
            objective: Option<&'static str>,
        }

        let cases = [
            Case {
                lesson_id: "intermediate.text-spacing",
                exercise_id: "intermediate.text-spacing.001",
                objective: Some("SOURCE OBJECTIVE"),
            },
            Case {
                lesson_id: "intermediate.matrices",
                exercise_id: "intermediate.matrices.001",
                objective: Some("SOURCE OBJECTIVE"),
            },
            Case {
                lesson_id: "intermediate.aligned",
                exercise_id: "intermediate.aligned.001",
                objective: Some("SOURCE OBJECTIVE"),
            },
            Case {
                lesson_id: "advanced-math.sets-logic",
                exercise_id: "advanced-math.sets-logic.001",
                objective: None,
            },
            Case {
                lesson_id: "advanced-physics.chemistry",
                exercise_id: "advanced-physics.chemistry.001",
                objective: Some("SOURCE OBJECTIVE"),
            },
            Case {
                lesson_id: "advanced-physics.units",
                exercise_id: "advanced-physics.units.001",
                objective: Some("SOURCE OBJECTIVE"),
            },
            Case {
                lesson_id: "advanced-physics.quantum-states",
                exercise_id: "advanced-physics.quantum-states.001",
                objective: None,
            },
        ];

        for case in cases {
            let mut runtime = TutorRuntime::ephemeral().expect("ephemeral runtime");
            runtime.settings.tooltip_delay_ms = 0;
            runtime
                .start_lesson(case.lesson_id.into(), Mode::Learning)
                .unwrap_or_else(|error| panic!("{}: {error}", case.lesson_id));
            let canonical = runtime
                .current_exercise()
                .expect("representative exercise")
                .canonical_latex
                .clone();
            assert_eq!(
                runtime
                    .current_exercise_id()
                    .map(tutor_core::ExerciseId::as_str),
                Some(case.exercise_id)
            );
            let mut harness = app_harness(runtime);
            harness.run();

            if let Some(objective) = case.objective {
                assert!(
                    harness.query_by_label(objective).is_some(),
                    "{} must expose its source contract",
                    case.lesson_id
                );
            } else {
                assert!(
                    harness.query_by_label("SOURCE OBJECTIVE").is_none(),
                    "{} is visual reconstruction",
                    case.lesson_id
                );
            }

            if case.lesson_id == "advanced-physics.quantum-states" {
                let layout = &harness
                    .state()
                    .runtime
                    .formula()
                    .expect("quantum formula")
                    .layout;
                assert!(layout.source.contains(r"\bra"));
                assert!(layout.expanded_source.contains(r"\left\langle"));
                let original =
                    hover_formula_fragment(&mut harness, |fragment| fragment.contains(r"\bra"));
                assert!(original.contains(r"\bra"));
                assert!(harness.query_by_label(&original).is_some());
                assert!(
                    harness.query_by_label_contains("Primitive form:").is_some(),
                    "the inspector must show the expanded primitive without replacing authored source"
                );
            }

            replace_multiline_editor(&mut harness, &canonical);
            click_label(&mut harness, "Check answer");
            assert!(
                harness.query_by_label("Correct").is_some(),
                "{} should accept its canonical source through the workbench",
                case.lesson_id
            );
            assert_eq!(harness.state().runtime.summary().attempts, 1);
        }
    }

    #[test]
    fn manual_rail_preference_persists_and_narrow_auto_collapse_does_not_overwrite_it() {
        let mut harness = app_harness(TutorRuntime::ephemeral().expect("ephemeral runtime"));
        harness.run();

        click_label(&mut harness, "Collapse navigation");
        assert!(harness.state().runtime.settings().sidebar_collapsed);
        assert!(persisted_settings(&harness).sidebar_collapsed);

        click_label(&mut harness, "Open navigation");
        assert!(!harness.state().runtime.settings().sidebar_collapsed);
        assert!(!persisted_settings(&harness).sidebar_collapsed);

        harness.set_size(egui::vec2(900.0, 700.0));
        harness.run();
        assert!(
            harness.query_by_label("Open navigation").is_some(),
            "narrow layouts auto-collapse the rail"
        );
        assert!(
            !harness.state().runtime.settings().sidebar_collapsed,
            "responsive auto-collapse must preserve the manual preference"
        );
        assert!(!persisted_settings(&harness).sidebar_collapsed);

        click_label(&mut harness, "Open navigation");
        assert!(harness.state().rail_overlay_open);
        assert!(!harness.state().runtime.settings().sidebar_collapsed);
        assert!(!persisted_settings(&harness).sidebar_collapsed);
    }

    fn app_harness(mut runtime: TutorRuntime) -> Harness<'static, TutorApp> {
        runtime.settings.tooltip_delay_ms = 0;
        Harness::builder()
            .with_size([1_536.0, 1_024.0])
            .build_eframe(move |context| {
                assets::install(&context.egui_ctx);
                TutorApp::from_runtime(runtime)
            })
    }

    fn click_label(harness: &mut Harness<'_, TutorApp>, label: &str) {
        harness.get_by_label(label).click_accesskit();
        harness.run();
    }

    fn click_action_near_label(
        harness: &mut Harness<'_, TutorApp>,
        row_label: &str,
        action_label: &str,
    ) {
        let row_y = harness.get_by_label(row_label).rect().center().y;
        let action = harness
            .get_all_by_role_and_label(egui::accesskit::Role::Button, action_label)
            .min_by(|left, right| {
                (left.rect().center().y - row_y)
                    .abs()
                    .total_cmp(&(right.rect().center().y - row_y).abs())
            })
            .expect("lesson action");
        action.click();
        harness.remove_cursor();
        harness.run();
    }

    fn replace_multiline_editor(harness: &mut Harness<'_, TutorApp>, source: &str) {
        harness
            .get_by_role(egui::accesskit::Role::MultilineTextInput)
            .focus();
        harness.run();
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        harness.run();
        harness
            .get_by_role(egui::accesskit::Role::MultilineTextInput)
            .type_text(source);
        harness.run();
        let runtime = &harness.state().runtime;
        let actual = if matches!(
            runtime.tutorial_state().map(|state| state.stage),
            Some(TutorialStage::CompleteFragment)
        ) {
            runtime
                .tutorial_state()
                .map(|state| state.fragment_answer.as_str())
        } else {
            runtime
                .model()
                .session
                .as_ref()
                .map(|session| session.answer.as_str())
        };
        assert_eq!(actual, Some(source));
    }

    fn hover_formula_fragment(
        harness: &mut Harness<'_, TutorApp>,
        predicate: impl Fn(&str) -> bool,
    ) -> String {
        let viewport = harness
            .get_by_label("Rendered formula. Focus to navigate syntax regions.")
            .rect();
        let (point, fragment, shift) = {
            let runtime = &harness.state().runtime;
            let formula = runtime.formula().expect("prepared formula");
            let regions = formula
                .layout
                .hit_regions
                .iter()
                .filter(|region| predicate(&region.metadata.tooltip.original_fragment))
                .collect::<Vec<_>>();
            assert!(!regions.is_empty(), "matching formula region");
            let font_size = crate::widgets::formula_font_size(
                &formula.layout,
                viewport.width(),
                runtime.settings.formula_scale,
            );
            let formula_width = formula.layout.metrics.width_em * font_size;
            let formula_height = formula.layout.metrics.total_height_em() * font_size;
            let origin = egui::pos2(
                viewport.center().x - formula_width / 2.0,
                viewport.center().y - formula_height / 2.0,
            );
            let mut selected = None;
            let mut fallback = None;
            'regions: for region in &regions {
                for target in region
                    .rectangles
                    .iter()
                    .chain(std::iter::once(&region.bounds))
                {
                    for (x, y) in [(0.5, 0.5), (0.25, 0.5), (0.75, 0.5)] {
                        let local = egui::pos2(
                            target.min_x + target.width() * x,
                            target.min_y + target.height() * y,
                        );
                        let point = egui::pos2(
                            origin.x + local.x * font_size,
                            origin.y + local.y * font_size,
                        );
                        fallback.get_or_insert((
                            point,
                            region.metadata.tooltip.original_fragment.clone(),
                            false,
                        ));
                        for shift in [false, true] {
                            if formula
                                .layout
                                .hit_test_points(point, origin, font_size, shift)
                                .is_some_and(|hit| {
                                    predicate(&hit.metadata.tooltip.original_fragment)
                                })
                            {
                                selected = Some((
                                    point,
                                    region.metadata.tooltip.original_fragment.clone(),
                                    shift,
                                ));
                                break 'regions;
                            }
                        }
                    }
                }
            }
            selected.or(fallback).expect("region hover point")
        };
        if shift {
            harness.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
        }
        harness.hover_at(point);
        harness.run();
        if shift {
            harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        }
        let selected = harness
            .state()
            .formula_interaction
            .selected(
                &harness
                    .state()
                    .runtime
                    .formula()
                    .expect("prepared formula after hover")
                    .layout,
            )
            .map(|region| region.metadata.tooltip.original_fragment.clone())
            .unwrap_or_else(|| {
                panic!("formula hover did not select requested region {fragment:?}")
            });
        harness.remove_cursor();
        selected
    }

    fn seed_stable_skill(runtime: &mut TutorRuntime, skill: &str) {
        let skill_id = SkillId::from(skill);
        let mut progress = SkillProgress::new(runtime.profile_id.clone(), skill_id.clone());
        progress.attempts = 8;
        progress.independent_correct_attempts = 8;
        progress.mastery = 0.90;
        progress.recent_independent_results = vec![true, true, true];
        assert!(progress.is_stable(&Default::default()));
        runtime.skills.insert(skill_id, progress);
    }

    fn persisted_settings(harness: &Harness<'_, TutorApp>) -> AppSettings {
        let runtime = &harness.state().runtime;
        runtime
            .database
            .load_setting(&runtime.profile_id, crate::runtime::SETTINGS_KEY)
            .expect("read persisted settings")
            .expect("persisted app_settings_v1")
    }

    fn snapshot(
        scene: Scene,
        name: &str,
        size: [f32; 2],
        theme: ThemeChoice,
        high_contrast: bool,
        ui_scale: f32,
    ) -> SnapshotResults {
        let mut harness = Harness::builder().with_size(size).build_eframe(|context| {
            assets::install(&context.egui_ctx);
            let mut runtime = TutorRuntime::ephemeral().expect("ephemeral runtime");
            runtime.settings.theme = theme;
            runtime.settings.high_contrast = high_contrast;
            runtime.settings.ui_scale = ui_scale;
            prepare_scene(&mut runtime, scene);
            TutorApp::from_runtime(runtime)
        });
        harness.run();
        harness.remove_cursor();
        harness.run();
        harness.snapshot(name);
        harness.take_snapshot_results()
    }

    fn prepare_scene(runtime: &mut TutorRuntime, scene: Scene) {
        match scene {
            Scene::Home => {}
            Scene::Curriculum => runtime
                .navigate(AppRoute::Curriculum)
                .expect("curriculum route"),
            Scene::Practice => runtime
                .navigate(AppRoute::ModeSelect)
                .expect("practice route"),
            Scene::Progress => runtime
                .navigate(AppRoute::Progress)
                .expect("progress route"),
            Scene::Reference => runtime
                .navigate(AppRoute::CommandReference(None))
                .expect("reference route"),
            Scene::Achievements => runtime
                .navigate(AppRoute::Achievements)
                .expect("achievements route"),
            Scene::Settings => runtime
                .navigate(AppRoute::Settings)
                .expect("settings route"),
            Scene::About => runtime.navigate(AppRoute::About).expect("about route"),
            Scene::Results => prepare_results(runtime),
            Scene::Session => prepare_session(runtime),
        }
    }

    fn prepare_session(runtime: &mut TutorRuntime) {
        runtime
            .start_lesson("foundation.grouping".into(), Mode::Tutorial)
            .expect("tutorial session");
        for _ in 0..2 {
            if matches!(
                runtime.tutorial_state().map(|state| state.stage),
                Some(TutorialStage::Explain | TutorialStage::Demonstrate)
            ) {
                runtime
                    .advance_tutorial_prelude()
                    .expect("advance tutorial brief");
            }
        }
        let expected = runtime
            .tutorial_step(TutorialStage::CompleteFragment)
            .and_then(|step| match step {
                tutor_content::TutorialStep::CompleteFragment {
                    expected_fragment, ..
                } => Some(expected_fragment.clone()),
                _ => None,
            })
            .expect("authored fragment");
        runtime
            .tutorial_fragment_changed(expected)
            .expect("fragment answer");
        assert!(
            runtime
                .submit_tutorial_fragment()
                .expect("fragment submission")
        );
    }

    fn prepare_results(runtime: &mut TutorRuntime) {
        let session_id: SessionId = "snapshot-session".into();
        runtime.model.last_result = Some(SessionResult {
            session_id: session_id.clone(),
            profile_id: ProfileId::from("local.default"),
            mode: Mode::Challenge,
            lesson_id: None,
            challenge_id: Some(ChallengeId::from("challenge.foundation")),
            content_version: 1,
            started_at: TimestampMillis::new(1_000),
            finished_at: TimestampMillis::new(91_000),
            active_response_ms: 82_000,
            correct_exercises: 8,
            first_try_correct_exercises: 7,
            prompts_reached: 8,
            incorrect_submissions: 1,
            assisted: false,
            score: 7_850,
            longest_clean_streak: 6,
        });
        runtime
            .navigate(AppRoute::SessionResults(session_id))
            .expect("results route");
    }
}
