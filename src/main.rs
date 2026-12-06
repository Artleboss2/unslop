//! Unslop — compilateur de prompts anti-slop, TUI Rust + NVIDIA NIM.
//!
//! Boucle d'événements crossterm, requêtes réseau dans un thread natif,
//! historique de session, presse-papier et popup d'autocomplétion.

mod commands;
mod config;
mod nim_client;
mod ui;

use std::io::{self, Stdout};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers, MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use commands::{SettingCommand, SlashCommand};
use config::Config;

const SPINNER_INTERVAL: Duration = Duration::from_millis(70);
const TOAST_TTL: Duration = Duration::from_millis(4000);
const HISTORY_LIMIT: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Ok,
    Err,
    Info,
}

pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
    pub at: Instant,
}

pub enum Job {
    Compiled(Result<String, String>),
}

pub struct App {
    pub input: Vec<char>,
    pub cursor: usize,
    pub output: String,
    pub scroll: usize,
    pub total_lines: usize,
    pub viewport_width: usize,
    pub viewport_height: usize,
    pub spinner: usize,
    pub loading: bool,
    pub cfg: Config,
    pub cfg_path: String,
    pub history: Vec<String>,
    hist_pos: usize,
    draft: String,
    pub popup_sel: usize,
    popup_suppressed: bool,
    pub toast: Option<Toast>,
    pub quit: bool,
    pub tx: Sender<Job>,
    pub rx: Receiver<Job>,
}

impl App {
    pub fn new(cfg: Config, cfg_path: String, tx: Sender<Job>, rx: Receiver<Job>) -> Self {
        Self {
            input: Vec::new(),
            cursor: 0,
            output: String::new(),
            scroll: 0,
            total_lines: 0,
            viewport_width: 80,
            viewport_height: 20,
            spinner: 0,
            loading: false,
            cfg,
            cfg_path,
            history: Vec::new(),
            hist_pos: 0,
            draft: String::new(),
            popup_sel: 0,
            popup_suppressed: false,
            toast: None,
            quit: false,
            tx,
            rx,
        }
    }

    /* ----------------------------- Saisie ------------------------------ */

    pub fn input_string(&self) -> String {
        self.input.iter().collect()
    }

    pub fn set_input(&mut self, text: &str) {
        self.input = text.chars().collect();
        self.cursor = self.input.len();
        self.popup_suppressed = false;
        self.popup_sel = 0;
    }

    pub fn clear_input(&mut self) {
        self.input.clear();
        self.cursor = 0;
        self.popup_sel = 0;
        self.popup_suppressed = false;
        self.hist_pos = self.history.len();
        self.draft.clear();
    }

    pub fn insert_char(&mut self, c: char) {
        let at = self.cursor.min(self.input.len());
        self.input.insert(at, c);
        self.cursor = at + 1;
    }

    pub fn backspace(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
            self.input.remove(self.cursor);
        }
    }

    pub fn delete(&mut self) {
        if self.cursor < self.input.len() {
            self.input.remove(self.cursor);
        }
    }

    pub fn move_left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn move_right(&mut self) {
        self.cursor = (self.cursor + 1).min(self.input.len());
    }

    /* --------------------------- Viewport ------------------------------ */

    pub fn set_output(&mut self, text: String) {
        self.output = text;
        self.scroll = 0;
    }

    pub fn scroll_up(&mut self, n: usize) {
        self.scroll = self.scroll.saturating_sub(n);
    }

    pub fn scroll_down(&mut self, n: usize) {
        let limit = self.total_lines.saturating_sub(self.viewport_height.max(1));
        self.scroll = (self.scroll + n).min(limit.max(self.scroll.min(limit)));
        if self.scroll > limit {
            self.scroll = limit;
        }
    }

    /* -------------------------- Presse-papier -------------------------- */

    pub fn copy_output(&mut self) {
        if self.output.trim().is_empty() {
            self.toast("Rien à copier — compile d'abord un prompt.", ToastKind::Err);
            return;
        }
        match arboard::Clipboard::new().and_then(|mut clip| clip.set_text(self.output.clone())) {
            Ok(()) => self.toast("Copié dans le presse-papier !", ToastKind::Ok),
            Err(e) => self.toast(format!("Presse-papier indisponible : {e}"), ToastKind::Err),
        }
    }

    /* ----------------------------- Toasts ------------------------------ */

    pub fn toast(&mut self, message: impl Into<String>, kind: ToastKind) {
        self.toast = Some(Toast {
            message: message.into(),
            kind,
            at: Instant::now(),
        });
    }

    pub fn expire_toast(&mut self) {
        if let Some(t) = &self.toast {
            if t.at.elapsed() >= TOAST_TTL {
                self.toast = None;
            }
        }
    }

    /* ---------------------------- Historique --------------------------- */

    pub fn push_history(&mut self, entry: &str) {
        if entry.trim().is_empty() {
            return;
        }
        if self.history.last().map(|h| h == entry).unwrap_or(false) {
            self.hist_pos = self.history.len();
            return;
        }
        self.history.push(entry.to_string());
        if self.history.len() > HISTORY_LIMIT {
            self.history.remove(0);
        }
        self.hist_pos = self.history.len();
    }

    pub fn history_prev(&mut self) {
        if self.history.is_empty() {
            return;
        }
        if self.hist_pos == self.history.len() {
            self.draft = self.input_string();
        }
        if self.hist_pos > 0 {
            self.hist_pos -= 1;
            let entry = self.history[self.hist_pos].clone();
            self.set_input(&entry);
        }
    }

    pub fn history_next(&mut self) {
        if self.history.is_empty() || self.hist_pos >= self.history.len() {
            return;
        }
        self.hist_pos += 1;
        if self.hist_pos == self.history.len() {
            let draft = self.draft.clone();
            self.set_input(&draft);
        } else {
            let entry = self.history[self.hist_pos].clone();
            self.set_input(&entry);
        }
    }

    /* ----------------------------- Popup ------------------------------- */

    pub fn popup_query(&self) -> Option<(usize, String)> {
        if self.popup_suppressed {
            return None;
        }
        commands::active_token(&self.input_string(), self.cursor)
    }

    pub fn popup_matches(&self) -> Vec<&'static SlashCommand> {
        match self.popup_query() {
            Some((_, fragment)) => commands::filter(&fragment),
            None => Vec::new(),
        }
    }

    pub fn popup_open(&self) -> bool {
        !self.popup_matches().is_empty()
    }

    pub fn popup_next(&mut self) {
        let len = self.popup_matches().len();
        if len > 0 {
            self.popup_sel = (self.popup_sel + 1) % len;
        }
    }

    pub fn popup_prev(&mut self) {
        let len = self.popup_matches().len();
        if len > 0 {
            self.popup_sel = (self.popup_sel + len - 1) % len;
        }
    }

    pub fn close_popup(&mut self) {
        self.popup_suppressed = true;
    }

    /// Complète le jeton slash courant avec la commande sélectionnée.
    pub fn complete_popup(&mut self) {
        let matches = self.popup_matches();
        if matches.is_empty() {
            return;
        }
        let cmd = matches[self.popup_sel.min(matches.len() - 1)];
        let Some((start, _)) = commands::active_token(&self.input_string(), self.cursor) else {
            return;
        };

        let mut end = self.cursor;
        while end < self.input.len() && !self.input[end].is_whitespace() {
            end += 1;
        }

        let inserted: Vec<char> = format!("/{} ", cmd.name).chars().collect();
        let mut new_input: Vec<char> = Vec::new();
        new_input.extend_from_slice(&self.input[..start]);
        let cursor = new_input.len() + inserted.len();
        new_input.extend(inserted);
        new_input.extend_from_slice(&self.input[end..]);

        self.input = new_input;
        self.cursor = cursor.min(self.input.len());
        self.popup_sel = 0;
    }

    /* --------------------------- Jobs réseau --------------------------- */

    pub fn apply_job(&mut self, job: Job) {
        match job {
            Job::Compiled(Ok(text)) => {
                self.loading = false;
                self.set_output(text);
                self.toast("Prompt compilé — Ctrl+C pour copier.", ToastKind::Ok);
            }
            Job::Compiled(Err(err)) => {
                self.loading = false;
                self.set_output(format!(
                    "⚠ ERREUR — {err}\n\nPistes : /api <nvapi-…> pour la clé, /model <nom> pour le modèle, ou réessaie dans un instant."
                ));
                self.toast("Échec de la compilation via NVIDIA NIM.", ToastKind::Err);
            }
        }
    }

    pub fn poll_jobs(&mut self) {
        while let Ok(job) = self.rx.try_recv() {
            self.apply_job(job);
        }
    }
}

/* ------------------------------ Terminal -------------------------------- */

fn setup_terminal() -> io::Result<Terminal<CrosstermBackend<Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    Terminal::new(backend)
}

fn restore_terminal(terminal: &mut Terminal<CrosstermBackend<Stdout>>) {
    let _ = disable_raw_mode();
    let _ = execute!(
        terminal.backend_mut(),
        DisableMouseCapture,
        LeaveAlternateScreen
    );
    let _ = terminal.show_cursor();
}

fn main() {
    let (cfg, warning) = Config::load();
    let (tx, rx) = mpsc::channel();
    let mut app = App::new(cfg, Config::path_display(), tx, rx);
    if let Some(note) = warning {
        app.toast(note, ToastKind::Info);
    }

    let mut terminal = match setup_terminal() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("Terminal indisponible ({e}). Unslop a besoin d'un terminal interactif.");
            return;
        }
    };

    let result = run(&mut terminal, &mut app);
    restore_terminal(&mut terminal);

    if let Err(e) = result {
        eprintln!("Erreur terminal : {e}");
    }
}

fn run(terminal: &mut Terminal<CrosstermBackend<Stdout>>, app: &mut App) -> io::Result<()> {
    loop {
        app.poll_jobs();
        terminal.draw(|frame| ui::draw(app, frame))?;

        if app.quit {
            return Ok(());
        }

        if event::poll(SPINNER_INTERVAL)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => handle_key(app, key),
                Event::Mouse(mouse) => match mouse.kind {
                    MouseEventKind::ScrollUp => app.scroll_up(3),
                    MouseEventKind::ScrollDown => app.scroll_down(3),
                    _ => {}
                },
                _ => {}
            }
        } else {
            app.spinner = app.spinner.wrapping_add(1);
            app.expire_toast();
        }
    }
}

fn handle_key(app: &mut App, key: KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

    // Raccourcis globaux.
    if ctrl {
        match key.code {
            KeyCode::Char('c') => {
                app.copy_output();
                return;
            }
            KeyCode::Char('q') => {
                app.quit = true;
                return;
            }
            KeyCode::Char('u') => {
                app.clear_input();
                return;
            }
            KeyCode::Char('p') => {
                app.history_prev();
                return;
            }
            KeyCode::Char('n') => {
                app.history_next();
                return;
            }
            _ => return,
        }
    }

    match key.code {
        KeyCode::F(2) => {
            app.copy_output();
            return;
        }
        KeyCode::Esc => {
            if app.popup_open() {
                app.close_popup();
            } else {
                app.quit = true;
            }
            return;
        }
        _ => {}
    }

    if app.popup_open() {
        match key.code {
            KeyCode::Up => {
                app.popup_prev();
                return;
            }
            KeyCode::Down => {
                app.popup_next();
                return;
            }
            KeyCode::Tab | KeyCode::Enter => {
                app.complete_popup();
                return;
            }
            _ => {}
        }
    }

    match key.code {
        KeyCode::Enter => submit(app),
        KeyCode::Char(c) => {
            app.insert_char(c);
            app.popup_sel = 0;
            app.popup_suppressed = false;
        }
        KeyCode::Backspace => {
            app.backspace();
            app.popup_sel = 0;
        }
        KeyCode::Delete => app.delete(),
        KeyCode::Left => app.move_left(),
        KeyCode::Right => app.move_right(),
        KeyCode::Home => app.cursor = 0,
        KeyCode::End => app.cursor = app.input.len(),
        KeyCode::Up => app.scroll_up(2),
        KeyCode::Down => app.scroll_down(2),
        KeyCode::PageUp => {
            let step = app.viewport_height.saturating_sub(2).max(1);
            app.scroll_up(step);
        }
        KeyCode::PageDown => {
            let step = app.viewport_height.saturating_sub(2).max(1);
            app.scroll_down(step);
        }
        _ => {}
    }
}

/// Traite la soumission : configuration locale (/api, /model) ou compilation.
fn submit(app: &mut App) {
    let raw = app.input_string();
    let trimmed = raw.trim().to_string();
    if trimmed.is_empty() {
        app.toast(
            "Saisis une idée (ajoute des formules avec /).",
            ToastKind::Err,
        );
        return;
    }

    match commands::parse_setting(&trimmed) {
        SettingCommand::Api(key) => {
            app.cfg.api_key = key;
            match app.cfg.save() {
                Ok(()) => app.toast("Clé API enregistrée — API CONNECTÉE.", ToastKind::Ok),
                Err(e) => app.toast(format!("Clé en mémoire, non sauvegardée : {e}"), ToastKind::Err),
            }
            app.clear_input();
            return;
        }
        SettingCommand::Model(model) => {
            app.cfg.model = model;
            match app.cfg.save() {
                Ok(()) => app.toast("Modèle NVIDIA NIM mis à jour.", ToastKind::Ok),
                Err(e) => app.toast(format!("Modèle en mémoire, non sauvegardé : {e}"), ToastKind::Err),
            }
            app.clear_input();
            return;
        }
        SettingCommand::MissingApiKey => {
            app.toast("Usage : /api nvapi-…", ToastKind::Err);
            return;
        }
        SettingCommand::MissingModelName => {
            app.toast("Usage : /model meta/llama-3.3-70b-instruct", ToastKind::Err);
            return;
        }
        SettingCommand::None => {}
    }

    if app.loading {
        app.toast("Une compilation est déjà en cours…", ToastKind::Info);
        return;
    }

    let cmds = commands::extract(&trimmed);
    let idea = commands::stripped_idea(&trimmed);
    app.push_history(&trimmed);
    app.clear_input();

    if !app.cfg.connected() {
        let prompt = commands::local_prompt(&idea, &cmds);
        app.set_output(format!(
            "⚠ HORS-LIGNE — aucune clé API. Ajoute-la avec /api <nvapi-…> pour activer l'optimisation NVIDIA NIM.\n\n{prompt}"
        ));
        app.toast(
            "Hors-ligne : mega-prompt assemblé localement.",
            ToastKind::Info,
        );
        return;
    }

    app.loading = true;
    app.set_output(String::from("Compilation en cours…"));
    let cfg = app.cfg.clone();
    let tx = app.tx.clone();
    thread::spawn(move || {
        let result = nim_client::compile(&cfg, &idea, &cmds);
        let _ = tx.send(Job::Compiled(result));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_app() -> App {
        let (tx, rx) = mpsc::channel();
        App::new(Config::default(), "config.json".to_string(), tx, rx)
    }

    #[test]
    fn typing_edits_at_the_cursor() {
        let mut app = test_app();
        for c in "slop".chars() {
            app.insert_char(c);
        }
        assert_eq!(app.input_string(), "slop");
        app.move_left();
        app.move_left();
        app.insert_char('X');
        assert_eq!(app.input_string(), "slXop");
        app.backspace();
        assert_eq!(app.input_string(), "slop");
        app.delete();
        assert_eq!(app.input_string(), "slp");
    }

    #[test]
    fn popup_filters_and_completes() {
        let mut app = test_app();
        app.set_input("/sc");
        assert!(app.popup_open());
        assert_eq!(app.popup_matches()[0].name, "scroll_video");
        app.complete_popup();
        assert_eq!(app.input_string(), "/scroll_video ");
        assert!(app.cursor == app.input.len());

        app.set_input("/a");
        let names: Vec<&str> = app.popup_matches().iter().map(|c| c.name).collect();
        assert!(names.contains(&"api"));
        assert!(names.contains(&"apk_app"));
    }

    #[test]
    fn escape_closes_popup_without_quitting() {
        let mut app = test_app();
        app.set_input("/we");
        assert!(app.popup_open());
        app.close_popup();
        assert!(!app.popup_open());
        assert!(!app.quit);
    }

    #[test]
    fn history_walks_back_and_forth() {
        let mut app = test_app();
        app.push_history("/web un site");
        app.push_history("/3d_web une scène");
        app.history_prev();
        assert_eq!(app.input_string(), "/3d_web une scène");
        app.history_prev();
        assert_eq!(app.input_string(), "/web un site");
        app.history_next();
        assert_eq!(app.input_string(), "/3d_web une scène");
        app.history_next();
        assert_eq!(app.input_string(), "");
    }

    #[test]
    fn horizontal_scroll_math_keeps_the_cursor_visible() {
        let mut app = test_app();
        app.set_input("/godmode un projet très long avec beaucoup de texte");
        assert_eq!(app.cursor, app.input.len());
        app.set_output("abc".to_string());
        assert_eq!(app.scroll, 0);
    }
}
