use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::Frame;

use crate::components::command_palette::render_command_palette;
use crate::components::dialog::{
    render_confirm_modal, render_password_modal, render_project_modal, render_secret_modal,
};
use crate::components::header::render_header;
use crate::components::help::render_help_modal;
use crate::components::sidebar::{render_compact_nav, render_sidebar};
use crate::components::status_bar::render_status_bar;
use crate::router::ScreenId;
use crate::screens::{
    backup::render_backup_screen, export::render_export_screen, import::render_import_screen,
    overview::render_overview_screen, projects::render_projects_screen,
    runner::render_runner_screen, secrets::render_secrets_screen, settings::render_settings_screen,
    unlock::render_unlock_screen,
};
use crate::state::{AppState, ModalState};

const COMPACT_NAV_WIDTH_THRESHOLD: u16 = 78;

/// Renders the entire Keepr TUI frame from immutable `AppState`.
pub fn render_app(frame: &mut Frame, state: &AppState) {
    let area = frame.area();
    let theme = state.theme();

    frame.render_widget(
        ratatui::widgets::Block::default().style(theme.app_bg()),
        area,
    );

    if area.width < 40 || area.height < 12 {
        let msg =
            ratatui::widgets::Paragraph::new("Terminal too small for Keepr TUI (minimum 40x12).")
                .style(theme.warning());
        frame.render_widget(msg, area);
        return;
    }

    let shell = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // header + rule
            Constraint::Min(8),    // workspace body
            Constraint::Length(2), // toast/rule + status hints
        ])
        .split(area);

    render_header(frame, shell[0], state, &theme);

    if state.screen == ScreenId::Unlock {
        render_unlock_screen(frame, shell[1], state, &theme);
    } else if shell[1].width >= COMPACT_NAV_WIDTH_THRESHOLD {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(18), Constraint::Min(30)])
            .split(shell[1]);
        render_sidebar(frame, cols[0], state, &theme);
        render_main_screen(frame, padded_area(cols[1]), state, &theme);
    } else {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(6)])
            .split(shell[1]);
        render_compact_nav(frame, rows[0], state, &theme);
        render_main_screen(frame, padded_area(rows[1]), state, &theme);
    }

    render_status_bar(frame, shell[2], state, &theme);

    match &state.modal {
        ModalState::None => {}
        ModalState::Help => render_help_modal(frame, area, &theme),
        ModalState::CommandPalette(pal) => {
            render_command_palette(frame, area, &theme, pal, state.overview.unlocked)
        }
        ModalState::Confirm(conf) => render_confirm_modal(frame, area, &theme, conf),
        ModalState::Project(proj) => render_project_modal(frame, area, &theme, proj),
        ModalState::Secret(sec) => render_secret_modal(frame, area, &theme, sec),
        ModalState::PasswordChange(pwd) => render_password_modal(frame, area, &theme, pwd),
    }
}

fn render_main_screen(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    theme: &crate::theme::Theme,
) {
    match state.screen {
        ScreenId::Unlock => render_unlock_screen(frame, area, state, theme),
        ScreenId::Overview => render_overview_screen(frame, area, state, theme),
        ScreenId::Projects => render_projects_screen(frame, area, state, theme),
        ScreenId::Secrets => render_secrets_screen(frame, area, state, theme),
        ScreenId::Run => render_runner_screen(frame, area, state, theme),
        ScreenId::Import => render_import_screen(frame, area, state, theme),
        ScreenId::Export => render_export_screen(frame, area, state, theme),
        ScreenId::Backup => render_backup_screen(frame, area, state, theme),
        ScreenId::Settings => render_settings_screen(frame, area, state, theme),
    }
}

fn padded_area(area: Rect) -> Rect {
    Rect::new(
        area.x.saturating_add(1),
        area.y,
        area.width.saturating_sub(2),
        area.height,
    )
}
