use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, List, ListItem, Paragraph};
use ratatui::Frame;

use crate::components::dialog::centered_rect;
use crate::components::text_input::render_text_field;
use crate::router::ScreenId;
use crate::security::sanitize_terminal_text;
use crate::state::CommandPaletteState;
use crate::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteCommandId {
    GoOverview,
    GoProjects,
    GoSecrets,
    GoRun,
    GoImport,
    GoExport,
    GoBackup,
    GoSettings,
    CycleEnvironment,
    NewProject,
    AddSecret,
    RevealSelectedSecret,
    ReloadFromDisk,
    ToggleColorProfile,
    ToggleBorders,
    ToggleReducedMotion,
    OpenHelp,
    LockVault,
    Quit,
}

#[derive(Clone, Copy, Debug)]
pub struct PaletteCommand {
    pub id: PaletteCommandId,
    pub category: &'static str,
    pub label: &'static str,
    pub shortcut: &'static str,
}

pub const PALETTE_COMMANDS: [PaletteCommand; 19] = [
    PaletteCommand {
        id: PaletteCommandId::GoOverview,
        category: "Navigate",
        label: "Open Overview",
        shortcut: "1",
    },
    PaletteCommand {
        id: PaletteCommandId::GoProjects,
        category: "Navigate",
        label: "Open Projects",
        shortcut: "2",
    },
    PaletteCommand {
        id: PaletteCommandId::GoSecrets,
        category: "Navigate",
        label: "Open Secrets",
        shortcut: "3",
    },
    PaletteCommand {
        id: PaletteCommandId::GoRun,
        category: "Navigate",
        label: "Open Command Runner",
        shortcut: "4",
    },
    PaletteCommand {
        id: PaletteCommandId::GoImport,
        category: "Navigate",
        label: "Open .env Import",
        shortcut: "5",
    },
    PaletteCommand {
        id: PaletteCommandId::GoExport,
        category: "Navigate",
        label: "Open .env Export",
        shortcut: "6",
    },
    PaletteCommand {
        id: PaletteCommandId::GoBackup,
        category: "Navigate",
        label: "Open Backup & Recovery",
        shortcut: "7",
    },
    PaletteCommand {
        id: PaletteCommandId::GoSettings,
        category: "Navigate",
        label: "Open Settings",
        shortcut: "8",
    },
    PaletteCommand {
        id: PaletteCommandId::CycleEnvironment,
        category: "Workspace",
        label: "Switch Active Environment",
        shortcut: "v",
    },
    PaletteCommand {
        id: PaletteCommandId::NewProject,
        category: "Workspace",
        label: "Create New Project",
        shortcut: "n",
    },
    PaletteCommand {
        id: PaletteCommandId::AddSecret,
        category: "Secrets",
        label: "Add New Secret Variable",
        shortcut: "a",
    },
    PaletteCommand {
        id: PaletteCommandId::RevealSelectedSecret,
        category: "Secrets",
        label: "Reveal / Hide Selected Secret",
        shortcut: "r",
    },
    PaletteCommand {
        id: PaletteCommandId::ReloadFromDisk,
        category: "Vault",
        label: "Sync Vault State from Disk",
        shortcut: "Ctrl+R",
    },
    PaletteCommand {
        id: PaletteCommandId::ToggleColorProfile,
        category: "Appearance",
        label: "Toggle Dark Slate / ANSI-16 Colors",
        shortcut: "",
    },
    PaletteCommand {
        id: PaletteCommandId::ToggleBorders,
        category: "Appearance",
        label: "Toggle Unicode / ASCII Borders",
        shortcut: "",
    },
    PaletteCommand {
        id: PaletteCommandId::ToggleReducedMotion,
        category: "Appearance",
        label: "Toggle Reduced Motion",
        shortcut: "",
    },
    PaletteCommand {
        id: PaletteCommandId::OpenHelp,
        category: "System",
        label: "Show Keyboard Shortcuts",
        shortcut: "?",
    },
    PaletteCommand {
        id: PaletteCommandId::LockVault,
        category: "Security",
        label: "Lock Vault Session Immediately",
        shortcut: "L",
    },
    PaletteCommand {
        id: PaletteCommandId::Quit,
        category: "System",
        label: "Lock & Exit Keepr TUI",
        shortcut: "q",
    },
];

pub fn filtered_palette_commands(query: &str, unlocked: bool) -> Vec<PaletteCommand> {
    let q = query.trim().to_lowercase();
    PALETTE_COMMANDS
        .iter()
        .copied()
        .filter(|cmd| {
            if !unlocked {
                let allowed = matches!(
                    cmd.id,
                    PaletteCommandId::ToggleColorProfile
                        | PaletteCommandId::ToggleBorders
                        | PaletteCommandId::ToggleReducedMotion
                        | PaletteCommandId::OpenHelp
                        | PaletteCommandId::Quit
                );
                if !allowed {
                    return false;
                }
            }
            q.is_empty()
                || cmd.label.to_lowercase().contains(&q)
                || cmd.category.to_lowercase().contains(&q)
        })
        .collect()
}

pub fn render_command_palette(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    palette: &CommandPaletteState,
    unlocked: bool,
) {
    let rect = centered_rect(62, 18, area);
    frame.render_widget(Clear, rect);

    let block = theme.modal_block("Command Palette", false);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(1),
        ])
        .split(inner);

    render_text_field(
        frame,
        chunks[0],
        theme,
        "Filter commands",
        &palette.query,
        "Type command or screen name...",
        palette.cursor,
        true,
    );

    let matches = filtered_palette_commands(&palette.query, unlocked);
    let selected = palette.selected.min(matches.len().saturating_sub(1));

    let items: Vec<ListItem> = if matches.is_empty() {
        vec![ListItem::new(Span::styled(
            "  No matching commands",
            theme.muted(),
        ))]
    } else {
        matches
            .iter()
            .enumerate()
            .map(|(i, cmd)| {
                let row_style = if i == selected {
                    theme.selected_row()
                } else {
                    Style::default().bg(theme.palette.elevated)
                };
                let pointer = if i == selected {
                    theme.glyphs.pointer
                } else {
                    " "
                };
                ListItem::new(Line::from(vec![
                    Span::styled(format!(" {} ", pointer), theme.accent()),
                    Span::styled(format!("{:<11}", cmd.category), theme.muted()),
                    Span::styled(
                        sanitize_terminal_text(cmd.label),
                        Style::default().fg(theme.palette.text_primary),
                    ),
                    Span::raw("  "),
                    Span::styled(cmd.shortcut, theme.subtitle()),
                ]))
                .style(row_style)
            })
            .collect()
    };

    frame.render_widget(List::new(items), chunks[1]);

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" Enter: Run ", theme.key_cap()),
            Span::raw("  "),
            Span::styled(" Up/Down: Select ", theme.key_cap()),
            Span::raw("  "),
            Span::styled(" Esc: Close ", theme.key_cap()),
        ])),
        chunks[2],
    );
}

pub fn screen_for_palette_command(id: PaletteCommandId) -> Option<ScreenId> {
    match id {
        PaletteCommandId::GoOverview => Some(ScreenId::Overview),
        PaletteCommandId::GoProjects => Some(ScreenId::Projects),
        PaletteCommandId::GoSecrets => Some(ScreenId::Secrets),
        PaletteCommandId::GoRun => Some(ScreenId::Run),
        PaletteCommandId::GoImport => Some(ScreenId::Import),
        PaletteCommandId::GoExport => Some(ScreenId::Export),
        PaletteCommandId::GoBackup => Some(ScreenId::Backup),
        PaletteCommandId::GoSettings => Some(ScreenId::Settings),
        _ => None,
    }
}
