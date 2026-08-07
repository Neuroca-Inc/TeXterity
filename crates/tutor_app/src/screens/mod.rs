pub(crate) mod home;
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
    ui.label(
        egui::RichText::new(subtitle)
            .size(15.0)
            .color(ui.visuals().weak_text_color()),
    );
    ui.add_space(20.0);
}

#[cfg(test)]
pub(super) fn responsive_columns(
    available_width: f32,
    wide_minimum: f32,
    compact: usize,
    wide: usize,
) -> usize {
    if available_width < wide_minimum {
        compact
    } else {
        wide
    }
}

#[cfg(test)]
mod tests {
    use super::responsive_columns;

    #[test]
    fn minimum_window_and_double_scale_choose_compact_layouts() {
        assert_eq!(responsive_columns(980.0, 1_080.0, 1, 2), 1);
        assert_eq!(responsive_columns(490.0, 700.0, 2, 4), 2);
        assert_eq!(responsive_columns(490.0, 760.0, 1, 2), 1);
        assert_eq!(responsive_columns(1_136.0, 1_080.0, 1, 2), 2);
    }
}
