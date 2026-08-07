use std::collections::VecDeque;

use eframe::egui;
use tutor_core::{AppRoute, CommandId, SessionId};
use tutor_renderer_ratex::FormulaLayout;
use tutor_storage::ResetScope;

use crate::screens;
use crate::sound::SoundPlayer;
use crate::theme::{self, ThemeTokens};
use crate::{AppResult, FormulaInteraction, TutorRuntime};

#[derive(Debug)]
pub(crate) struct ReferencePreview {
    pub source: String,
    pub profile: Option<String>,
    pub layout: FormulaLayout,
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
    pub(crate) session_return: Option<SessionId>,
    pub(crate) recent_errors: VecDeque<String>,
    pub(crate) include_progress_in_diagnostics: bool,
    pub(crate) sound_player: SoundPlayer,
    pub(crate) tokens: ThemeTokens,
}

impl TutorApp {
    pub fn open(_context: &eframe::CreationContext<'_>) -> AppResult<Self> {
        let paths = crate::AppPaths::discover()?;
        let runtime = TutorRuntime::open(paths)?;
        let recent_errors = runtime.recovery_notice.clone().into_iter().collect();
        Ok(Self {
            runtime,
            formula_interaction: FormulaInteraction::default(),
            interaction_exercise: None,
            reference_interaction: FormulaInteraction::default(),
            reference_search: String::new(),
            reference_preview: None,
            reset_confirmation: None,
            leave_confirmation: false,
            session_return: None,
            recent_errors,
            include_progress_in_diagnostics: false,
            sound_player: SoundPlayer::default(),
            tokens: ThemeTokens::dark(false),
        })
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

    fn open_auxiliary(&mut self, route: AppRoute) {
        if let Some(session_id) = self.runtime.model().session.as_ref().and_then(|session| {
            (!session.phase.is_terminal()).then_some(session.plan.session_id.clone())
        }) {
            self.session_return = Some(session_id);
            self.runtime.exclude_prompt_time(true);
        }
        self.navigate(route);
    }

    fn return_to_session(&mut self) {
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

    fn top_bar(&mut self, root: &mut egui::Ui) {
        let route = self.runtime.model().route.clone();
        let active_session = self.runtime.model().session.as_ref().and_then(|session| {
            (!session.phase.is_terminal()).then_some(session.plan.session_id.clone())
        });
        let in_session = active_session.is_some();
        egui::Panel::top("primary-navigation").show(root, |ui| {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(route == AppRoute::Home, "TeXterity")
                    .on_hover_text("Home")
                    .clicked()
                {
                    if in_session {
                        self.leave_confirmation = true;
                    } else {
                        self.navigate(AppRoute::Home);
                    }
                }
                ui.separator();
                if !in_session {
                    nav_button(self, ui, "Learn", AppRoute::Curriculum, &route);
                    nav_button(self, ui, "Modes", AppRoute::ModeSelect, &route);
                    nav_button(self, ui, "Progress", AppRoute::Progress, &route);
                    nav_button(
                        self,
                        ui,
                        "Reference",
                        AppRoute::CommandReference(None),
                        &route,
                    );
                    nav_button(self, ui, "Achievements", AppRoute::Achievements, &route);
                } else if active_session.is_some() {
                    if matches!(route, AppRoute::CommandReference(_) | AppRoute::Settings) {
                        if ui.button("← Return to session").clicked() {
                            self.return_to_session();
                        }
                    } else {
                        ui.label(egui::RichText::new("Learning session").strong());
                    }
                }
                if !in_session && ui.button("About").clicked() {
                    self.navigate(AppRoute::About);
                }
                if ui.button("⚙ Settings").clicked() {
                    if in_session {
                        self.open_auxiliary(AppRoute::Settings);
                    } else {
                        self.navigate(AppRoute::Settings);
                    }
                }
            });
            ui.add_space(8.0);
        });
    }

    fn notices(&mut self, root: &mut egui::Ui) {
        let recovery = self.runtime.recovery_notice.clone();
        let error = self.runtime.user_error.clone();
        let notification = self.runtime.notification.clone();
        if recovery.is_none() && error.is_none() && notification.is_none() {
            return;
        }
        egui::Panel::top("application-notices").show(root, |ui| {
            if let Some(message) = recovery {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(self.tokens.accent_warm, "Recovery");
                    ui.label(message);
                    if ui.small_button("Dismiss").clicked() {
                        self.runtime.recovery_notice = None;
                    }
                });
            }
            if let Some(message) = error {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(self.tokens.error, "Action needed");
                    ui.label(message);
                    if ui.small_button("Dismiss").clicked() {
                        self.runtime.user_error = None;
                    }
                });
            }
            if let Some(message) = notification {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(self.tokens.success, "Achievement");
                    ui.label(message);
                    if ui.small_button("Dismiss").clicked() {
                        self.runtime.notification = None;
                    }
                });
            }
        });
    }

    fn confirm_leave(&mut self, context: &egui::Context) {
        if !self.leave_confirmation {
            return;
        }
        egui::Window::new("Leave this session?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(context, |ui| {
                ui.label(
                    "The current session will be marked abandoned. Saved attempts remain intact.",
                );
                ui.horizontal(|ui| {
                    if ui.button("Keep learning").clicked() {
                        self.leave_confirmation = false;
                    }
                    if ui.button("Leave session").clicked() {
                        self.leave_confirmation = false;
                        let result = self.runtime.abandon_session();
                        self.report(result);
                    }
                });
            });
    }
}

impl eframe::App for TutorApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        self.tokens = theme::apply(&context, self.runtime.settings());
        self.top_bar(ui);
        self.notices(ui);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(self.tokens.background)
                    .inner_margin(22.0),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("route-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| screens::show(self, ui));
            });
        self.confirm_leave(&context);
    }
}

fn nav_button(
    app: &mut TutorApp,
    ui: &mut egui::Ui,
    label: &str,
    target: AppRoute,
    current: &AppRoute,
) {
    if ui
        .selectable_label(route_family(current) == route_family(&target), label)
        .clicked()
    {
        app.navigate(target);
    }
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
