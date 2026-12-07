use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Wrap};
use ratatui::Frame;

use crate::components::secure_input::render_secure_field;
use crate::components::text_input::render_text_field;
use crate::security::sanitize_terminal_text;
use crate::state::{
    ConfirmModalState, PasswordModalFocus, PasswordModalState, ProjectModalFocus, ProjectModalMode,
    ProjectModalState, SecretModalFocus, SecretModalState,
};
use crate::theme::Theme;

pub fn centered_rect(percent_x: u16, height_rows: u16, area: Rect) -> Rect {
    let target_width = ((area.width as u32 * percent_x as u32) / 100)
        .max(40.min(area.width as u32))
        .min(area.width as u32) as u16;
    let target_height = height_rows
        .min(area.height.saturating_sub(2))
        .max(6.min(area.height));

    let x = area.x + area.width.saturating_sub(target_width) / 2;
    let y = area.y + area.height.saturating_sub(target_height) / 2;
    Rect::new(x, y, target_width, target_height)
}

pub fn render_confirm_modal(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    modal: &ConfirmModalState,
) {
    let rect = centered_rect(58, 10, area);
    frame.render_widget(Clear, rect);

    let safe_title = sanitize_terminal_text(&modal.title);
    let block = theme.modal_block(&safe_title, modal.dangerous);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(3),
            Constraint::Length(1),
            Constraint::Length(2),
        ])
        .margin(1)
        .split(inner);

    frame.render_widget(
        Paragraph::new(sanitize_terminal_text(&modal.message))
            .style(theme.elevated())
            .wrap(Wrap { trim: true }),
        chunks[0],
    );

    let confirm_style = if modal.dangerous {
        Style::default()
            .bg(theme.palette.error)
            .fg(theme.palette.bg)
    } else {
        Style::default()
            .bg(theme.palette.accent)
            .fg(theme.palette.bg)
    };
    let footer = Line::from(vec![
        Span::styled(format!(" Enter: {} ", modal.confirm_label), confirm_style),
        Span::raw("   "),
        Span::styled(" Esc: Cancel ", theme.key_cap()),
    ]);
    frame.render_widget(Paragraph::new(footer), chunks[2]);
}

pub fn render_project_modal(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    modal: &ProjectModalState,
) {
    let height = if modal.mode == ProjectModalMode::Create {
        13
    } else {
        10
    };
    let rect = centered_rect(56, height, area);
    frame.render_widget(Clear, rect);

    let title = match modal.mode {
        ProjectModalMode::Create => "Create Project",
        ProjectModalMode::Rename => "Rename Project",
        ProjectModalMode::CreateEnv => "Add Environment",
    };
    let block = theme.modal_block(title, false);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let mut constraints = vec![Constraint::Length(3)];
    if modal.mode == ProjectModalMode::Create {
        constraints.push(Constraint::Length(3));
    }
    constraints.push(Constraint::Length(1));
    constraints.push(Constraint::Min(1));

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints(constraints)
        .split(inner);

    let primary_label = match modal.mode {
        ProjectModalMode::Create => "Project Name (a-z, 0-9, -, _)",
        ProjectModalMode::Rename => "New Project Name",
        ProjectModalMode::CreateEnv => "Environment Name (e.g. preview)",
    };

    render_text_field(
        frame,
        chunks[0],
        theme,
        primary_label,
        &modal.primary,
        "my-web-app",
        modal.primary_cursor,
        modal.focus == ProjectModalFocus::PrimaryInput,
    );

    let (err_idx, hint_idx) = if modal.mode == ProjectModalMode::Create {
        render_text_field(
            frame,
            chunks[1],
            theme,
            "Description (optional)",
            &modal.description,
            "Optional summary",
            modal.desc_cursor,
            modal.focus == ProjectModalFocus::DescriptionInput,
        );
        (2, 3)
    } else {
        (1, 2)
    };

    if let Some(err) = &modal.error {
        frame.render_widget(
            Paragraph::new(Span::styled(sanitize_terminal_text(err), theme.error())),
            chunks[err_idx],
        );
    }

    let hint = Line::from(vec![
        Span::styled(" Enter: Save ", theme.key_cap()),
        Span::raw("  "),
        Span::styled(" Tab: Next field ", theme.key_cap()),
        Span::raw("  "),
        Span::styled(" Esc: Cancel ", theme.key_cap()),
    ]);
    frame.render_widget(Paragraph::new(hint), chunks[hint_idx]);
}

pub fn render_secret_modal(frame: &mut Frame, area: Rect, theme: &Theme, modal: &SecretModalState) {
    let rect = centered_rect(64, 17, area);
    frame.render_widget(Clear, rect);

    let title = if modal.is_edit {
        "Edit Variable"
    } else {
        "Add Variable"
    };
    let block = theme.modal_block(title, false);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(2),
            Constraint::Length(1),
            Constraint::Min(1),
        ])
        .split(inner);

    render_text_field(
        frame,
        chunks[0],
        theme,
        if modal.is_edit {
            "Variable Key (fixed)"
        } else {
            "Variable Key (A-Z, 0-9, _)"
        },
        &modal.key,
        "DATABASE_URL",
        modal.key_cursor,
        modal.focus == SecretModalFocus::Key,
    );

    let val_label = if modal.is_edit {
        "New Value (leave empty to keep current)"
    } else {
        "Secret Value"
    };
    render_secure_field(
        frame,
        chunks[1],
        theme,
        val_label,
        &modal.value,
        modal.mask_value,
        if modal.is_edit {
            "(unchanged unless typed)"
        } else {
            "Enter secret value..."
        },
        modal.focus == SecretModalFocus::Value,
    );

    render_text_field(
        frame,
        chunks[2],
        theme,
        "Category / Tag (optional)",
        &modal.category,
        "Database, Auth, Stripe...",
        modal.category_cursor,
        modal.focus == SecretModalFocus::Category,
    );

    let toggle_label = if modal.is_secret {
        format!(
            "[{}] Mark as sensitive secret (masked in UI)",
            theme.glyphs.ok
        )
    } else {
        "[ ] Plain configuration variable".to_string()
    };
    let toggle_style = if modal.focus == SecretModalFocus::IsSecretToggle {
        theme.accent()
    } else {
        theme.subtitle()
    };
    frame.render_widget(
        Paragraph::new(Span::styled(toggle_label, toggle_style)),
        chunks[3],
    );

    if let Some(err) = &modal.error {
        frame.render_widget(
            Paragraph::new(Span::styled(sanitize_terminal_text(err), theme.error())),
            chunks[4],
        );
    }

    let hint = Line::from(vec![
        Span::styled(" Enter: Save ", theme.key_cap()),
        Span::raw("  "),
        Span::styled(" Ctrl+G: Gen 32ch ", theme.key_cap()),
        Span::raw("  "),
        Span::styled(" Ctrl+H: Peek ", theme.key_cap()),
        Span::raw("  "),
        Span::styled(" Tab: Field ", theme.key_cap()),
        Span::raw("  "),
        Span::styled(" Esc: Cancel ", theme.key_cap()),
    ]);
    frame.render_widget(Paragraph::new(hint), chunks[5]);
}

pub fn render_password_modal(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    modal: &PasswordModalState,
) {
    let rect = centered_rect(58, 13, area);
    frame.render_widget(Clear, rect);

    let block = theme.modal_block("Change Master Password", false);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(1),
            Constraint::Min(1),
        ])
        .split(inner);

    render_secure_field(
        frame,
        chunks[0],
        theme,
        "New Master Password (min 12 chars)",
        &modal.new_password,
        modal.mask_input,
        "At least 12 characters...",
        modal.focus == PasswordModalFocus::NewPassword,
    );
    render_secure_field(
        frame,
        chunks[1],
        theme,
        "Confirm New Password",
        &modal.confirm_password,
        modal.mask_input,
        "Repeat password...",
        modal.focus == PasswordModalFocus::ConfirmPassword,
    );

    if let Some(err) = &modal.error {
        frame.render_widget(
            Paragraph::new(Span::styled(sanitize_terminal_text(err), theme.error())),
            chunks[2],
        );
    }

    let hint = Line::from(vec![
        Span::styled(" Enter: Re-wrap Key Slot ", theme.key_cap()),
        Span::raw("  "),
        Span::styled(" Ctrl+H: Peek ", theme.key_cap()),
        Span::raw("  "),
        Span::styled(" Esc: Cancel ", theme.key_cap()),
    ]);
    frame.render_widget(Paragraph::new(hint), chunks[3]);
}
