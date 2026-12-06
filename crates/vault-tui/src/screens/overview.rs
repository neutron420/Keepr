use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::error::{format_bytes_human, format_duration_compact, format_timestamp_utc};
use crate::security::sanitize_terminal_text;
use crate::state::{AppState, ShellFocus};
use crate::theme::Theme;

pub fn render_overview_screen(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let focused = state.focus == ShellFocus::Main;
    let ov = &state.overview;

    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(12), Constraint::Length(6)])
        .split(area);

    let top_cols = if outer[0].width >= 86 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
            .split(outer[0])
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(11), Constraint::Min(7)])
            .split(outer[0])
    };

    let identity_block = theme.panel_block("Vault Integrity & Format", focused);
    let id_inner = identity_block.inner(top_cols[0]);
    frame.render_widget(identity_block, top_cols[0]);

    let vault_id = ov
        .vault_id
        .map(|v| v.to_string())
        .unwrap_or_else(|| " - ".to_string());
    let kdf_line = match (ov.kdf_memory_kib, ov.kdf_iterations, ov.kdf_parallelism) {
        (Some(m), Some(t), Some(p)) => format!("Argon2id ({} KiB, t={}, p={})", m, t, p),
        _ => "Argon2id".to_string(),
    };
    let hello_status = if ov.windows_hello_enrolled {
        "Enrolled (desktop MSIX)"
    } else {
        "Not enrolled"
    };

    let identity_lines = vec![
        kv_line(
            "Path",
            sanitize_terminal_text(&ov.vault_path.display().to_string()),
            theme,
        ),
        kv_line("Vault ID", vault_id, theme),
        kv_line(
            "Container",
            ov.format_version
                .map(|v| format!("DEVV v{} · gen {}", v, ov.generation.unwrap_or(1)))
                .unwrap_or_else(|| " - ".to_string()),
            theme,
        ),
        kv_line("KDF", kdf_line, theme),
        kv_line(
            "Cipher",
            "XChaCha20-Poly1305 + HKDF-SHA256".to_string(),
            theme,
        ),
        kv_line("File Size", format_bytes_human(ov.file_size_bytes), theme),
        kv_line(
            "Updated",
            ov.updated_at
                .map(format_timestamp_utc)
                .unwrap_or_else(|| " - ".into()),
            theme,
        ),
        kv_line(
            "Key-File",
            if ov.key_file_configured {
                "Attached"
            } else {
                "None"
            }
            .to_string(),
            theme,
        ),
        kv_line("Win Hello", hello_status.to_string(), theme),
    ];
    frame.render_widget(Paragraph::new(identity_lines), id_inner);

    let session_block = theme.panel_block("Active Session & Workspace", false);
    let sess_inner = session_block.inner(top_cols[1]);
    frame.render_widget(session_block, top_cols[1]);

    let active_proj = state
        .active_project
        .as_deref()
        .map(sanitize_terminal_text)
        .unwrap_or_else(|| "None selected".to_string());
    let total_env_count: usize = state.projects.iter().map(|p| p.environments.len()).sum();

    let session_lines = vec![
        kv_line(
            "Session",
            format!(
                "Unlocked ({} remaining)",
                format_duration_compact(ov.idle_remaining_secs)
            ),
            theme,
        ),
        kv_line(
            "Idle Limit",
            format_duration_compact(ov.idle_timeout_secs),
            theme,
        ),
        kv_line(
            "OS Monitor",
            "Active (locks on Win+L / sleep)".to_string(),
            theme,
        ),
        kv_line(
            "ACL Policy",
            "Windows NTFS Current User + SYSTEM".to_string(),
            theme,
        ),
        kv_line("Projects", ov.project_count.to_string(), theme),
        kv_line("Secrets", ov.secret_count.to_string(), theme),
        kv_line("Envs Total", total_env_count.to_string(), theme),
        kv_line(
            "Workspace",
            format!(
                "{} [{}]",
                active_proj,
                sanitize_terminal_text(&state.active_env)
            ),
            theme,
        ),
    ];
    frame.render_widget(Paragraph::new(session_lines), sess_inner);

    let actions_block = theme.panel_block("Quick Actions", false);
    let act_inner = actions_block.inner(outer[1]);
    frame.render_widget(actions_block, outer[1]);

    let actions = vec![
        Line::from(vec![
            Span::styled("  [2] Projects  ", theme.accent()),
            Span::styled(
                "Browse, create & rename project containers   ",
                theme.subtitle(),
            ),
            Span::styled("[3] Secrets  ", theme.accent()),
            Span::styled("Inspect & edit environment variables", theme.subtitle()),
        ]),
        Line::from(vec![
            Span::styled("  [4] Run       ", theme.accent()),
            Span::styled(
                "Execute commands with in-memory env inject  ",
                theme.subtitle(),
            ),
            Span::styled("[5] Import   ", theme.accent()),
            Span::styled("Preview & merge .env files safely", theme.subtitle()),
        ]),
        Line::from(vec![
            Span::styled("  [n] New Proj  ", theme.accent()),
            Span::styled("Create a project   ", theme.subtitle()),
            Span::styled("[r] Reload Disk  ", theme.accent()),
            Span::styled("Sync changes   ", theme.subtitle()),
            Span::styled("[L] Lock  ", theme.warning()),
            Span::styled("Zeroize session memory", theme.subtitle()),
        ]),
    ];
    frame.render_widget(Paragraph::new(actions), act_inner);
}

fn kv_line<'a>(label: &'a str, value: String, theme: &'a Theme) -> Line<'a> {
    Line::from(vec![
        Span::styled(format!("  {:<12} ", label), theme.muted()),
        Span::styled(value, theme.title()),
    ])
}
