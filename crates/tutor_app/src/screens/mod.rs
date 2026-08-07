mod home;
mod library;
mod results;
mod session;
mod settings;
mod tutorial_session;

use egui::Ui;
use tutor_core::AppRoute;

use crate::TutorApp;

pub(crate) fn show(app: &mut TutorApp, ui: &mut Ui) {
    let route = app.runtime.model().route.clone();
    match route {
        AppRoute::Home => home::home(app, ui),
        AppRoute::ModeSelect => home::mode_select(app, ui),
        AppRoute::Curriculum => home::curriculum(app, ui),
        AppRoute::LessonOverview(lesson_id) => home::lesson_overview(app, ui, &lesson_id),
        AppRoute::Session(_) => session::session(app, ui),
        AppRoute::SessionResults(_) => results::results(app, ui),
        AppRoute::Progress => library::progress(app, ui),
        AppRoute::CommandReference(command) => library::reference(app, ui, command.as_ref()),
        AppRoute::Achievements => library::achievements(app, ui),
        AppRoute::Settings => settings::settings(app, ui),
        AppRoute::About => settings::about(app, ui),
    }
}

pub(crate) fn page_title(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.heading(title);
    ui.label(egui::RichText::new(subtitle).weak());
    ui.add_space(12.0);
}
