//! Rendu complet de l'interface ratatui : logo ASCII dégradé, panneau de
//! statut, viewport scrollable, popup d'autocomplétion, barre de saisie,
//! spinner et toasts.

use crate::commands::Kind;
use crate::{App, ToastKind};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

pub const SPINNER: &[&str] = &[
    "⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏",
];

const BG: Color = Color::Rgb(7, 9, 13);
const DIM: Color = Color::Rgb(118, 132, 150);
const TEXT: Color = Color::Rgb(214, 221, 230);
const CYAN: Color = Color::Rgb(0, 226, 255);
const MAGENTA: Color = Color::Rgb(214, 60, 255);
const NEON: Color = Color::Rgb(72, 255, 138);
const AMBER: Color = Color::Rgb(255, 190, 80);
const RED: Color = Color::Rgb(255, 92, 92);

/// Logo ASCII « Unslop » (police figlet standard, 6 lignes).
const LOGO: [&[&str; 6]; 6] = [
    &[
        " _   _ ",
        "| | | |",
        "| | | |",
        "| |_| |",
        " \\___/ ",
        "       ",
    ],
    &[
        "       ",
        " _ __  ",
        "| '_ \\ ",
        "| | | |",
        "|_| |_|",
        "       ",
    ],
    &[
        "       ",
        "  ___  ",
        " / __| ",
        " \\__ \\ ",
        " |___/ ",
        "       ",
    ],
    &[" _ ", "| |", "| |", "| |", "|_|", "   "],
    &[
        "       ",
        "  ___  ",
        " / _ \\ ",
        "| (_) |",
        " \\___/ ",
        "       ",
    ],
    &[
        "       ",
        " _ __  ",
        "| '_ \\ ",
        "| |_) |",
        "| .__/ ",
        "|_|    ",
    ],
];

fn logo_rows() -> [String; 6] {
    let mut rows: [String; 6] = Default::default();
    for (row, slot) in rows.iter_mut().enumerate() {
        let mut line = String::new();
        for (i, letter) in LOGO.iter().enumerate() {
            if i > 0 {
                line.push(' ');
            }
            line.push_str(letter[row]);
        }
        *slot = line;
    }
    rows
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    let v = a as f32 + (b as f32 - a as f32) * t;
    v.round().clamp(0.0, 255.0) as u8
}

/// Dégradé cyan électrique → magenta → vert néon.
fn gradient(t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    if t < 0.56 {
        let k = if 0.56 > 0.0 { t / 0.56 } else { 0.0 };
        Color::Rgb(
            lerp(0, 214, k),
            lerp(226, 60, k),
            lerp(255, 255, k),
        )
    } else {
        let k = (t - 0.56) / 0.44;
        Color::Rgb(
            lerp(214, 72, k),
            lerp(60, 255, k),
            lerp(255, 138, k),
        )
    }
}

pub fn draw(app: &mut App, f: &mut Frame) {
    let area = f.area();
    f.render_widget(Block::default().style(Style::default().bg(BG)), area);

    let popup_h = popup_height(app);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(8),
            Constraint::Min(4),
            Constraint::Length(popup_h),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .split(area);

    draw_header(app, f, chunks[0]);
    draw_output(app, f, chunks[1]);
    if popup_h > 0 {
        draw_popup(app, f, chunks[2]);
    }
    draw_input(app, f, chunks[3]);
    draw_footer(app, f, chunks[4]);
    draw_toast(app, f, area);
}

fn popup_height(app: &App) -> u16 {
    let matches = app.popup_matches();
    if matches.is_empty() {
        return 0;
    }
    (matches.len().min(8) as u16) + 2
}

/* ------------------------------- En-tête -------------------------------- */

fn draw_header(app: &App, f: &mut Frame, area: Rect) {
    if area.width >= 82 {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(46), Constraint::Min(30)])
            .split(area);
        draw_logo(f, cols[0]);
        draw_status(app, f, cols[1]);
    } else {
        draw_logo(f, area);
    }
}

fn draw_logo(f: &mut Frame, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Rgb(0, 120, 150)))
        .style(Style::default().bg(BG));
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let rows = logo_rows();
    let width = rows[0].chars().count().max(1);
    let mut lines: Vec<Line> = Vec::new();
    for row in rows.iter().take(inner.height as usize) {
        let mut spans: Vec<Span> = Vec::new();
        for (col, ch) in row.chars().enumerate().take(inner.width as usize) {
            if ch == ' ' {
                spans.push(Span::raw(" "));
            } else {
                let t = col as f32 / (width - 1).max(1) as f32;
                spans.push(Span::styled(
                    ch.to_string(),
                    Style::default()
                        .fg(gradient(t))
                        .add_modifier(Modifier::BOLD),
                ));
            }
        }
        lines.push(Line::from(spans));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

fn draw_status(app: &App, f: &mut Frame, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Rgb(0, 120, 150)))
        .style(Style::default().bg(BG))
        .title(Line::from(Span::styled(
            " STATUS ",
            Style::default().fg(CYAN).add_modifier(Modifier::BOLD),
        )));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let (api_text, api_color) = if app.cfg.connected() {
        ("CONNECTÉE", NEON)
    } else {
        ("MANQUANTE", RED)
    };

    let label = |s: &'static str| Span::styled(format!("{s:<8}"), Style::default().fg(DIM));

    let mut lines = vec![
        Line::from(vec![
            label("API"),
            Span::styled(
                format!("● {api_text}"),
                Style::default().fg(api_color).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            label("Modèle"),
            Span::styled(
                truncate(app.cfg.model_name(), inner.width.saturating_sub(9) as usize),
                Style::default().fg(TEXT),
            ),
        ]),
        Line::from(vec![
            label("Clé"),
            Span::styled(app.cfg.masked_key(), Style::default().fg(TEXT)),
        ]),
        Line::from(Span::styled(
            "──────────",
            Style::default().fg(Color::Rgb(40, 48, 60)),
        )),
        Line::from(Span::styled(
            "Ctrl+C copier · Ctrl+Q quitter",
            Style::default().fg(DIM),
        )),
        Line::from(Span::styled(
            "Ctrl+P/N histo · PgUp/PgDn scroll",
            Style::default().fg(DIM),
        )),
    ];
    if inner.height as usize > lines.len() {
        lines.push(Line::from(Span::styled(
            "/api <clé> · /model <nom>",
            Style::default().fg(AMBER),
        )));
    } else if let Some(last) = lines.last_mut() {
        *last = Line::from(Span::styled(
            "/api <clé> · /model <nom>",
            Style::default().fg(AMBER),
        ));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

/* ------------------------------ Viewport -------------------------------- */

fn draw_output(app: &mut App, f: &mut Frame, area: Rect) {
    let title = if app.loading {
        Span::styled(
            format!(
                " {} Compilation via NVIDIA NIM… ",
                SPINNER[app.spinner % SPINNER.len()]
            ),
            Style::default().fg(AMBER).add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            " MEGA-PROMPT ",
            Style::default().fg(CYAN).add_modifier(Modifier::BOLD),
        )
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if app.loading {
            AMBER
        } else {
            Color::Rgb(0, 120, 150)
        }))
        .style(Style::default().bg(BG))
        .title(Line::from(title));

    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    app.viewport_width = inner.width as usize;
    app.viewport_height = inner.height as usize;

    let width = inner.width as usize;
    let mut lines = if app.output.trim().is_empty() {
        placeholder_lines()
    } else {
        build_styled_lines(&app.output, width)
    };
    if app.loading {
        lines.insert(
            0,
            Line::from(Span::styled(
                format!(
                    "{}  génération en cours ({}), patiente…",
                    SPINNER[app.spinner % SPINNER.len()],
                    app.cfg.model_name()
                ),
                Style::default().fg(AMBER),
            )),
        );
        lines.insert(1, Line::from(""));
    }

    app.total_lines = lines.len();
    let max_scroll = lines.len().saturating_sub(inner.height as usize);
    if app.scroll > max_scroll {
        app.scroll = max_scroll;
    }

    let visible: Vec<Line> = lines
        .into_iter()
        .skip(app.scroll)
        .take(inner.height as usize)
        .collect();
    f.render_widget(Paragraph::new(visible), inner);
}

fn placeholder_lines() -> Vec<Line<'static>> {
    vec![
        Line::from(""),
        Line::from(Span::styled(
            "  Tape ton idée, ajoute des formules avec /, puis Entrée.",
            Style::default().fg(TEXT),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  Exemple :  /web /3d_web /godmode site vitrine pour un studio d'architecture",
            Style::default().fg(DIM),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  Le mega-prompt s'affiche ici → Ctrl+C pour le copier.",
            Style::default().fg(DIM),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  /api nvapi-…  pour activer NVIDIA NIM (sinon assemblage local hors-ligne)",
            Style::default().fg(AMBER),
        )),
        Line::from(""),
        Line::from(Span::styled(
            format!(
                "  Modèles gratuits : {}",
                crate::commands::MODEL_SUGGESTIONS.join(" · ")
            ),
            Style::default().fg(DIM),
        )),
    ]
}

fn style_for(raw: &str, in_code: &mut bool) -> Style {
    let trimmed = raw.trim_start();
    if trimmed.starts_with("```") {
        *in_code = !*in_code;
        return Style::default().fg(Color::Rgb(96, 200, 130));
    }
    if *in_code {
        return Style::default().fg(Color::Rgb(126, 220, 158));
    }
    if trimmed.starts_with("# ") {
        return Style::default()
            .fg(CYAN)
            .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    }
    if trimmed.starts_with("## ") || trimmed.starts_with("### ") {
        return Style::default().fg(MAGENTA).add_modifier(Modifier::BOLD);
    }
    if trimmed.starts_with('⚠') {
        return Style::default().fg(RED).add_modifier(Modifier::BOLD);
    }
    if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
        return Style::default().fg(Color::Rgb(196, 212, 228));
    }
    if trimmed.starts_with('>') {
        return Style::default().fg(DIM).add_modifier(Modifier::ITALIC);
    }
    Style::default().fg(TEXT)
}

fn build_styled_lines(text: &str, width: usize) -> Vec<Line<'static>> {
    let mut out: Vec<Line<'static>> = Vec::new();
    let mut in_code = false;
    let width = width.max(8);
    for raw in text.lines() {
        let style = style_for(raw, &mut in_code);
        if raw.trim().is_empty() {
            out.push(Line::from(""));
            continue;
        }
        for chunk in wrap_line(raw, width) {
            out.push(Line::from(Span::styled(chunk, style)));
        }
    }
    out
}

fn wrap_line(raw: &str, width: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();

    for word in raw.split(' ') {
        let word_len = word.chars().count();
        if current.is_empty() {
            if word_len > width {
                let mut buf = String::new();
                for ch in word.chars() {
                    if buf.chars().count() == width {
                        out.push(std::mem::take(&mut buf));
                    }
                    buf.push(ch);
                }
                current = buf;
            } else {
                current.push_str(word);
            }
            continue;
        }
        if current.chars().count() + 1 + word_len <= width {
            current.push(' ');
            current.push_str(word);
        } else {
            out.push(std::mem::take(&mut current));
            if word_len > width {
                let mut buf = String::new();
                for ch in word.chars() {
                    if buf.chars().count() == width {
                        out.push(std::mem::take(&mut buf));
                    }
                    buf.push(ch);
                }
                current = buf;
            } else {
                current.push_str(word);
            }
        }
    }
    if !current.is_empty() || out.is_empty() {
        out.push(current);
    }
    out
}

/* -------------------------------- Popup --------------------------------- */

fn draw_popup(app: &App, f: &mut Frame, area: Rect) {
    let matches = app.popup_matches();
    if matches.is_empty() || area.height < 3 {
        return;
    }

    let height = ((matches.len() as u16) + 2).min(area.height);
    let width = area.width.saturating_sub(2).min(74);
    let x = area.x + 1;
    let y = area.y + area.height - height;
    let rect = Rect::new(x, y, width, height);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(MAGENTA))
        .style(Style::default().bg(Color::Rgb(13, 16, 24)))
        .title(Line::from(Span::styled(
            " Commandes  ↑↓ naviguer · Tab compléter · Échap fermer ",
            Style::default().fg(MAGENTA).add_modifier(Modifier::BOLD),
        )));

    let inner = block.inner(rect);
    f.render_widget(Clear, rect);
    f.render_widget(block, rect);
    if inner.height == 0 || inner.width == 0 {
        return;
    }

    let selected = app.popup_sel.min(matches.len() - 1);
    let name_width = 16usize.min(inner.width as usize / 2);
    let desc_width = (inner.width as usize).saturating_sub(name_width + 3);

    let mut lines: Vec<Line> = Vec::new();
    for (idx, cmd) in matches.iter().take(inner.height as usize).enumerate() {
        let chosen = idx == selected;
        let base = if chosen {
            Style::default()
                .bg(Color::Rgb(24, 46, 60))
                .fg(Color::White)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(DIM)
        };
        let kind_color = match cmd.kind {
            Kind::Formula => CYAN,
            Kind::Setting => AMBER,
        };
        let name_style = if chosen {
            base.fg(Color::White)
        } else {
            Style::default().fg(kind_color)
        };
        let marker = if chosen { "› " } else { "  " };

        lines.push(Line::from(vec![
            Span::styled(marker.to_string(), base),
            Span::styled(pad(&format!("/{}", cmd.name), name_width), name_style),
            Span::styled(" ", base),
            Span::styled(
                truncate(cmd.description, desc_width.saturating_sub(2)),
                base.fg(if chosen { Color::Rgb(230, 236, 245) } else { DIM }),
            ),
        ]));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

/* ------------------------------ Saisie ---------------------------------- */

fn draw_input(app: &mut App, f: &mut Frame, area: Rect) {
    let hint = if app.popup_open() {
        " ↑↓ choisir · Tab/Entrée compléter "
    } else {
        " Entrée compiler · / formules · Ctrl+C copier "
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(CYAN))
        .style(Style::default().bg(BG))
        .title(Line::from(Span::styled(
            " PROMPT ",
            Style::default().fg(CYAN).add_modifier(Modifier::BOLD),
        )))
        .title(Line::from(Span::styled(
            hint.to_string(),
            Style::default().fg(DIM),
        )));
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let prefix = "› ";
    let avail = (inner.width as usize).saturating_sub(prefix.chars().count());
    let cursor = app.cursor.min(app.input.len());
    let offset = cursor.saturating_sub(avail.saturating_sub(1));
    let visible: String = app.input.iter().skip(offset).take(avail).collect();

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                prefix,
                Style::default().fg(MAGENTA).add_modifier(Modifier::BOLD),
            ),
            Span::styled(visible, Style::default().fg(Color::White)),
        ])),
        inner,
    );

    let cx = inner.x as usize + prefix.chars().count() + (cursor - offset);
    let max_x = inner.x as usize + inner.width as usize - 1;
    f.set_cursor_position(Position::new(cx.min(max_x) as u16, inner.y));
}

/* ------------------------------- Footer --------------------------------- */

fn draw_footer(app: &App, f: &mut Frame, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(20), Constraint::Length(area.width.min(54))])
        .split(area);
    let left = if app.loading {
        format!(
            "{} thread réseau actif — l'interface reste fluide",
            SPINNER[app.spinner % SPINNER.len()]
        )
    } else {
        format!("{} formules · {}", crate::commands::all().len(), "100 % gratuit & open-source")
    };
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!(" {left}"),
            Style::default().fg(DIM),
        )))
        .alignment(Alignment::Left),
        cols[0],
    );
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("{} ", truncate(&app.cfg_path, 52)),
            Style::default().fg(Color::Rgb(70, 82, 96)),
        )))
        .alignment(Alignment::Right),
        cols[1],
    );
}

fn draw_toast(app: &App, f: &mut Frame, area: Rect) {
    let Some(toast) = &app.toast else { return };
    let (color, icon) = match toast.kind {
        ToastKind::Ok => (NEON, "✔"),
        ToastKind::Err => (RED, "✖"),
        ToastKind::Info => (AMBER, "ℹ"),
    };
    let text = format!(" {icon} {} ", toast.message);
    let width = (text.chars().count() as u16 + 2).min(area.width.saturating_sub(2));
    let height = 3;
    if area.height < height + 4 || width < 8 {
        return;
    }
    let rect = Rect::new(
        area.x + area.width.saturating_sub(width + 2),
        area.y + area.height.saturating_sub(height + 6),
        width,
        height,
    );
    f.render_widget(Clear, rect);
    f.render_widget(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(color))
            .style(Style::default().bg(Color::Rgb(12, 16, 22)))
            .title(Line::from(Span::styled(
                " Unslop ",
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ))),
        rect,
    );
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            truncate(&text, width.saturating_sub(2) as usize),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ))),
        Rect::new(rect.x + 1, rect.y + 1, rect.width.saturating_sub(2), 1),
    );
}

/* ------------------------------- Utilitaires ---------------------------- */

fn truncate(text: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    let count = text.chars().count();
    if count <= max {
        return text.to_string();
    }
    if max <= 1 {
        return "…".to_string();
    }
    let mut out: String = text.chars().take(max - 1).collect();
    out.push('…');
    out
}

fn pad(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count >= width {
        return text.chars().take(width).collect();
    }
    let mut out = text.to_string();
    out.push_str(&" ".repeat(width - count));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_spells_unslop_on_six_rows_of_equal_width() {
        let rows = logo_rows();
        let width = rows[0].chars().count();
        assert_eq!(width, 43);
        for row in rows.iter() {
            assert_eq!(row.chars().count(), width, "largeur de ligne incohérente");
        }
        // Les 6 lignes doivent contenir les formes des 6 lettres.
        assert!(rows[1].contains("_ __"));
        assert!(rows[4].contains("|_| |_|"));
        assert!(rows[5].trim().contains("|_|"));
    }

    #[test]
    fn gradient_stays_inside_rgb_bounds() {
        for i in 0..=20 {
            let t = i as f32 / 20.0;
            match gradient(t) {
                Color::Rgb(_, _, _) => {}
                other => panic!("couleur inattendue : {other:?}"),
            }
        }
    }

    #[test]
    fn wrapping_never_exceeds_the_width() {
        let text = "Un prompt très long avec des mots de tailles variables et/ou des références techniques impossiblesacouper";
        for chunk in wrap_line(text, 20) {
            assert!(chunk.chars().count() <= 20, "ligne trop longue : {chunk}");
        }
    }

    #[test]
    fn styled_lines_mark_headings_and_code() {
        let src = "# Titre\n## Section\n```\nlet x = 1;\n```\ntexte";
        let lines = build_styled_lines(src, 40);
        assert_eq!(lines.len(), 6);
        // Le style est porté par les spans (titre = cyan souligné, code = vert).
        assert_eq!(lines[0].spans[0].style.fg, Some(CYAN));
        assert_eq!(lines[3].spans[0].style.fg, Some(Color::Rgb(126, 220, 158)));
    }

    #[test]
    fn truncate_and_pad_are_width_safe() {
        assert_eq!(truncate("abcdef", 4), "abc…");
        assert_eq!(truncate("abc", 4), "abc");
        assert_eq!(pad("ab", 5), "ab   ");
        assert_eq!(pad("abcdef", 3), "abc");
    }
}
