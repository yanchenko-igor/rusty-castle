//! GTK4 presentation: a three-mode studio layout.
//!
//! The window is a left rail of destinations, a header with the mode's primary
//! action, the board, a mode-specific context panel, and a move strip. Each
//! mode owns its panel; nothing is stacked.

pub mod board;
pub mod helpers;
pub mod messages;
pub mod online;
pub mod pieces;

use std::cell::RefCell;
use std::rc::Rc;

use gtk4 as gtk;

use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, DrawingArea, ListBox, Orientation, ScrolledWindow};

use crate::adapters::engine_settings::{EngineDefaults, EnginePreset, EnginePurpose, EngineRole};
use crate::adapters::engines::Protocol;
use crate::application::Session;
use crate::application::clock::TimeControl;
use crate::application::engine_session::{EngineSession, Handshake};

use helpers::{ask_promotion, cycle_piece, format_duration, square_name};

const APP_ID: &str = "io.github.yanchenko_igor.RustyCastle";

type Shared = Rc<RefCell<Session>>;
type EngineSlot = Rc<RefCell<Option<EngineSession>>>;
type RunSlot = Rc<RefCell<Option<crate::application::tournament_run::TournamentRun>>>;

pub fn run() -> gtk::glib::ExitCode {
    let mut flags = gtk::gio::ApplicationFlags::empty();
    if std::env::var_os("RUSTY_CASTLE_MULTI_INSTANCE").is_some() {
        flags |= gtk::gio::ApplicationFlags::NON_UNIQUE;
    }
    let app = Application::builder()
        .application_id(APP_ID)
        .flags(flags)
        .build();
    app.connect_activate(build_ui);
    app.run()
}

/// The clocks and captured material for the two sides of the board.
///
/// The top row is Black's normally and White's when the board is flipped.
#[derive(Clone)]
struct ClockView {
    top: gtk::Label,
    bottom: gtk::Label,
    top_captured: CapturedView,
    bottom_captured: CapturedView,
}

impl ClockView {
    fn new() -> Self {
        let top = clock_label();
        top.set_tooltip_text(Some("Opponent's clock"));
        let bottom = clock_label();
        bottom.set_tooltip_text(Some("Your clock"));
        Self {
            top,
            bottom,
            top_captured: CapturedView::new(),
            bottom_captured: CapturedView::new(),
        }
    }

    /// Shows the remaining time, whose turn it is, and the captures.
    ///
    /// With no clock, both labels preview the selected time control.
    fn update(&self, session: &Session, flipped: bool, control: TimeControl) {
        use crate::application::clock::Side;

        let top_side = if flipped { Side::White } else { Side::Black };
        let bottom_side = top_side.other();
        let taken = crate::application::material::captured(session);

        let (top_pieces, top_lead) = if top_side == Side::White {
            (&taken.white, taken.white_lead())
        } else {
            (&taken.black, taken.black_lead())
        };
        let (bottom_pieces, bottom_lead) = if bottom_side == Side::White {
            (&taken.white, taken.white_lead())
        } else {
            (&taken.black, taken.black_lead())
        };
        self.top_captured.set_piece_white(top_side != Side::White);
        self.bottom_captured
            .set_piece_white(bottom_side != Side::White);
        self.top_captured.update(top_pieces, top_lead);
        self.bottom_captured.update(bottom_pieces, bottom_lead);

        if let Some((clock, _)) = session.review_clock() {
            show_clock(
                &self.top,
                &format_duration(clock.remaining(top_side)),
                false,
            );
            show_clock(
                &self.bottom,
                &format_duration(clock.remaining(bottom_side)),
                false,
            );
            return;
        }
        if session.is_reviewing_history() {
            // Games recorded before clocks were stored have no times.
            show_clock(&self.top, "--:--", false);
            show_clock(&self.bottom, "--:--", false);
            return;
        }
        let Some(clock) = session.clock() else {
            let preview = format_duration(control.starting_time());
            show_clock(&self.top, &preview, false);
            show_clock(&self.bottom, &preview, false);
            return;
        };
        let running = clock.is_running();
        show_clock(
            &self.top,
            &format_duration(clock.remaining(top_side)),
            running && clock.turn() == top_side,
        );
        show_clock(
            &self.bottom,
            &format_duration(clock.remaining(bottom_side)),
            running && clock.turn() == bottom_side,
        );
    }
}

/// The size of one captured-piece icon.
const CAPTURE_ICON: i32 = 26;
/// A gap between groups of different captured pieces.
const CAPTURE_GROUP_GAP: f64 = 4.0;

/// The captured pieces for one side, followed by its material lead when ahead.
#[derive(Clone)]
struct CapturedView {
    area: gtk::DrawingArea,
    points: gtk::Label,
    state: Rc<RefCell<CaptureState>>,
    piece_white: Rc<std::cell::Cell<bool>>,
}

#[derive(Default)]
struct CaptureState {
    pieces: Vec<char>,
    lead: Option<i32>,
}

/// Consecutive runs of the same piece, in display order.
fn capture_runs(pieces: &[char]) -> Vec<(char, usize)> {
    let mut runs: Vec<(char, usize)> = Vec::new();
    for &letter in pieces {
        match runs.last_mut() {
            Some((last, count)) if *last == letter => *count += 1,
            _ => runs.push((letter, 1)),
        }
    }
    runs
}

/// The width of the stacked captured pieces.
///
/// Pieces in one group overlap by half their width, so five pawns take three
/// icon widths rather than five.
fn capture_width(pieces: &[char]) -> i32 {
    let size = CAPTURE_ICON as f64;
    let step = size / 2.0;
    let mut width = 0.0;
    for (group, (_, count)) in capture_runs(pieces).iter().enumerate() {
        if group > 0 {
            width += CAPTURE_GROUP_GAP;
        }
        width += size + (*count as f64 - 1.0) * step;
    }
    width.ceil() as i32
}

impl CapturedView {
    fn new() -> Self {
        let area = gtk::DrawingArea::new();
        area.set_content_height(CAPTURE_ICON);
        area.set_content_width(0);
        area.set_tooltip_text(Some("Captured pieces"));
        let state = Rc::new(RefCell::new(CaptureState::default()));
        let piece_white = Rc::new(std::cell::Cell::new(false));
        let draw_state = state.clone();
        let draw_piece_white = piece_white.clone();
        area.set_draw_func(move |_, cr, _, _| {
            let state = draw_state.borrow();
            if state.pieces.is_empty() {
                return;
            }
            let size = CAPTURE_ICON as f64;
            let step = size / 2.0;

            // Black pieces would disappear against the dark panel, so the
            // captured set sits on a quiet slate tray.
            rounded_rect(cr, 0.0, 0.0, capture_width(&state.pieces) as f64, size, 6.0);
            cr.set_source_rgb(0.788, 0.812, 0.839);
            let _ = cr.fill();

            let mut x = 0.0;
            for (group, (letter, count)) in capture_runs(&state.pieces).iter().enumerate() {
                if group > 0 {
                    x += CAPTURE_GROUP_GAP;
                }
                for index in 0..*count {
                    pieces::draw_piece(
                        cr,
                        *letter,
                        draw_piece_white.get(),
                        x + index as f64 * step,
                        0.0,
                        size,
                    );
                }
                x += size + (*count as f64 - 1.0) * step;
            }
        });
        let points = gtk::Label::new(Some(""));
        points.set_xalign(0.0);
        points.add_css_class("monospace");
        Self {
            area,
            points,
            state,
            piece_white,
        }
    }

    /// Sets the colour of the captured pieces shown in this row.
    fn set_piece_white(&self, white: bool) {
        if self.piece_white.get() != white {
            self.piece_white.set(white);
            self.area.queue_draw();
        }
    }

    fn update(&self, captured: &[char], lead: Option<i32>) {
        let changed = {
            let mut state = self.state.borrow_mut();
            let changed = state.pieces.as_slice() != captured || state.lead != lead;
            if changed {
                state.pieces = captured.to_vec();
                state.lead = lead;
            }
            changed
        };
        if changed {
            self.points
                .set_text(&lead.map(|points| format!("+{points}")).unwrap_or_default());
            if lead.is_some() {
                self.points.add_css_class("material-lead");
            } else {
                self.points.remove_css_class("material-lead");
            }
            self.area.set_content_width(capture_width(captured));
            self.area.queue_draw();
        }
    }
}

fn clock_label() -> gtk::Label {
    let label = gtk::Label::new(Some("05:00"));
    label.add_css_class("monospace");
    label.add_css_class("title-2");
    label.add_css_class("dim-label");
    label.add_css_class("clock-pill");
    label.set_width_chars(8);
    label
}

fn show_clock(label: &gtk::Label, text: &str, active: bool) {
    if active {
        // The side to move is bold; the other clock is dimmed.
        label.set_markup(&format!("<b>{text}</b>"));
        label.remove_css_class("dim-label");
        label.add_css_class("clock-active");
    } else {
        label.set_text(text);
        label.add_css_class("dim-label");
        label.remove_css_class("clock-active");
    }
}

/// The review result: a status line and a per-side statistics table.
#[derive(Clone)]
struct ReviewView {
    container: gtk::Box,
    status: gtk::Label,
    table: gtk::Grid,
    white: Vec<gtk::Label>,
    black: Vec<gtk::Label>,
    white_total: gtk::Label,
    black_total: gtk::Label,
}

impl ReviewView {
    fn new() -> Self {
        let container = gtk::Box::new(Orientation::Vertical, 6);
        let status = gtk::Label::new(Some(""));
        status.set_xalign(0.0);
        status.set_wrap(true);
        status.add_css_class("dim-label");
        container.append(&status);

        let table = gtk::Grid::builder()
            .column_spacing(12)
            .row_spacing(2)
            .build();
        table.add_css_class("review-table");
        table.set_halign(gtk::Align::Start);

        let corner = gtk::Label::new(Some("Move"));
        corner.set_xalign(0.0);
        corner.add_css_class("dim-label");
        table.attach(&corner, 0, 0, 1, 1);
        let white_header = gtk::Label::new(Some("White"));
        white_header.set_xalign(1.0);
        white_header.add_css_class("dim-label");
        table.attach(&white_header, 1, 0, 1, 1);
        let black_header = gtk::Label::new(Some("Black"));
        black_header.set_xalign(1.0);
        black_header.add_css_class("dim-label");
        table.attach(&black_header, 2, 0, 1, 1);

        let mut white = Vec::new();
        let mut black = Vec::new();
        for (row, quality) in crate::application::review::CATEGORIES.iter().enumerate() {
            let name = gtk::Box::new(Orientation::Horizontal, 6);
            name.append(&quality_badge(*quality));
            let label = gtk::Label::new(Some(quality.title()));
            label.set_xalign(0.0);
            name.append(&label);
            let white_count = count_label();
            let black_count = count_label();
            table.attach(&name, 0, row as i32 + 1, 1, 1);
            table.attach(&white_count, 1, row as i32 + 1, 1, 1);
            table.attach(&black_count, 2, row as i32 + 1, 1, 1);
            white.push(white_count);
            black.push(black_count);
        }

        let total = gtk::Label::new(Some("Total"));
        total.set_xalign(0.0);
        total.add_css_class("dim-label");
        let white_total = count_label();
        let black_total = count_label();
        let row = crate::application::review::CATEGORIES.len() as i32 + 1;
        table.attach(&total, 0, row, 1, 1);
        table.attach(&white_total, 1, row, 1, 1);
        table.attach(&black_total, 2, row, 1, 1);

        table.set_visible(false);
        container.append(&table);
        Self {
            container,
            status,
            table,
            white,
            black,
            white_total,
            black_total,
        }
    }

    /// Clears both the status line and the table.
    fn clear(&self) {
        self.status.set_text("");
        self.table.set_visible(false);
    }

    /// Shows progress or an error, hiding any stale table.
    fn set_status(&self, text: &str) {
        self.status.set_text(text);
        self.table.set_visible(false);
    }

    /// Shows the per-side table for a finished review.
    fn show(&self, review: &crate::application::review::Review, white_moves_first: bool) {
        if review.is_empty() {
            self.set_status("no moves to grade");
            return;
        }
        let (white, black) = review.sides(white_moves_first);
        for (index, quality) in crate::application::review::CATEGORIES.iter().enumerate() {
            self.white[index].set_text(&white.count(*quality).to_string());
            self.black[index].set_text(&black.count(*quality).to_string());
        }
        self.white_total.set_text(&white.total().to_string());
        self.black_total.set_text(&black.total().to_string());
        self.status.set_text("");
        self.table.set_visible(true);
    }
}

fn rounded_rect(cr: &gtk4::cairo::Context, x: f64, y: f64, width: f64, height: f64, radius: f64) {
    use std::f64::consts::{FRAC_PI_2, PI, TAU};

    let r = radius.min(width / 2.0).min(height / 2.0);
    cr.new_path();
    cr.arc(x + r, y + r, r, PI, PI + FRAC_PI_2);
    cr.arc(x + width - r, y + r, r, PI + FRAC_PI_2, TAU);
    cr.arc(x + width - r, y + height - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + height - r, r, FRAC_PI_2, PI);
    cr.close_path();
}

/// A small grade badge for a review-table row.
fn quality_badge(quality: crate::application::review::MoveQuality) -> gtk::DrawingArea {
    const ICON: i32 = 24;
    let area = gtk::DrawingArea::new();
    area.set_content_width(ICON);
    area.set_content_height(ICON);
    area.set_tooltip_text(Some(quality.title()));
    area.set_draw_func(move |_, cr, width, height| {
        let radius = width.min(height) as f64 * 0.38;
        board::draw_quality_badge(cr, width as f64 / 2.0, height as f64 / 2.0, radius, quality);
    });
    area
}

fn count_label() -> gtk::Label {
    let label = gtk::Label::new(Some("0"));
    label.set_xalign(1.0);
    label.set_width_chars(3);
    label.add_css_class("monospace");
    label
}

/// The side the user wants to play in the next game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SideChoice {
    White,
    Black,
    Random,
}

/// A random Chess960 start index, chosen once per new game.
fn chess960_index() -> u32 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.subsec_nanos())
        .unwrap_or_default();
    nanos % 960
}

impl SideChoice {
    fn resolve(self) -> crate::application::clock::Side {
        use crate::application::clock::Side;
        match self {
            Self::White => Side::White,
            Self::Black => Side::Black,
            Self::Random => {
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|elapsed| elapsed.subsec_nanos())
                    .unwrap_or_default();
                if nanos.is_multiple_of(2) {
                    Side::White
                } else {
                    Side::Black
                }
            }
        }
    }
}

/// A readable default name for a preset created from an engine command.
fn preset_name(command: &str) -> String {
    let binary = command.split_whitespace().next().unwrap_or("Engine");
    let name = std::path::Path::new(binary)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(binary);
    let name = name.strip_suffix(".exe").unwrap_or(name);
    if name.is_empty() {
        "Engine".to_owned()
    } else {
        name.to_owned()
    }
}

/// Shared state the views read and write.
struct App {
    session: Shared,
    engine: EngineSlot,
    run: RunSlot,
    board: DrawingArea,
    status: gtk::Label,
    moves: ListBox,
    entry: gtk::Entry,
    /// Guards against re-entrancy when rebuilding the move list.
    updating: Rc<std::cell::Cell<bool>>,
    /// The square the user picked, if any.
    selected: Rc<RefCell<Option<usize>>>,
    /// Edit mode: clicking a square cycles its piece.
    edit: gtk::ToggleButton,
    /// The engine command configured on the Engines page.
    ///
    /// Every screen that needs an engine reads this; none of them configure it.
    engine_command: Rc<RefCell<String>>,
    /// Search depth for engine moves, set on the Engines page.
    depth: Rc<std::cell::Cell<u32>>,
    /// Engine option values, set on the Engines page.
    engine_options: Rc<RefCell<crate::application::engine_options::OptionValues>>,
    /// Where the engine configuration above is persisted.
    engine_settings: Rc<RefCell<crate::adapters::engine_settings::EngineSettingsStore>>,
    /// Named engine configurations for quick switching.
    engine_presets: Rc<RefCell<Vec<EnginePreset>>>,
    /// The preset currently open in the editor.
    selected_preset: Rc<std::cell::Cell<usize>>,
    /// The default preset for analysis and for computer opponents.
    engine_defaults: Rc<std::cell::Cell<EngineDefaults>>,
    /// The engine options advertised for the active command.
    engine_available: Rc<RefCell<Option<(String, crate::application::engine_options::OptionSet)>>>,
    /// Whether the running engine was started with Chess960 enabled.
    engine_chess960: Rc<std::cell::Cell<Option<bool>>>,
    /// The tournament Run button, re-enabled when a game ends.
    run_button: gtk::Button,
    /// Standings and finished games, shown after each game.
    results: gtk::Label,
    /// The list of finished games, clickable for review.
    games_list: gtk::ListBox,
    /// The statistics table for the selected game's review.
    review_view: ReviewView,
    /// Every game played, local or tournament.
    history: Rc<RefCell<crate::application::history::GameHistory>>,
    /// SQLite store that persists the history.
    history_store: Rc<RefCell<crate::adapters::history_store::HistoryStore>>,
    /// The history entry the session's game came from, when it is a stored one.
    ///
    /// A finished review is saved back onto that entry.
    history_index: Rc<std::cell::Cell<Option<usize>>>,
    /// The engine's verdict on each move of the game being reviewed.
    ///
    /// Empty until a review has run, so an ordinary game shows no marks.
    review: Rc<RefCell<crate::application::review::Review>>,
    /// The clocks drawn above and below the board.
    clock_display: ClockView,
    /// Whether the board is shown from Black's side.
    flipped: Rc<std::cell::Cell<bool>>,
    /// Whether the opponent is played by the engine.
    opponent_computer: Rc<std::cell::Cell<bool>>,
    /// The side the user chose for the next game.
    side_choice: Rc<std::cell::Cell<SideChoice>>,
    /// The selected time control.
    time_control: Rc<std::cell::Cell<TimeControl>>,
    /// The selected variant profile index.
    variant_index: Rc<std::cell::Cell<usize>>,
    /// Online identity, tailcat transport, challenges, and active game.
    online: Rc<RefCell<online::OnlineState>>,
    online_ui: Rc<RefCell<Option<Rc<online::OnlineUi>>>>,
    online_panel: Rc<RefCell<Option<Rc<online::OnlinePanel>>>>,
    online_view: Rc<RefCell<Option<online::OnlineView>>>,
    messages_ui: Rc<RefCell<Option<Rc<messages::MessagesUi>>>>,
    window: ApplicationWindow,
}

/// Keeps each role's default on a preset that is enabled for it.
fn normalized_defaults(presets: &[EnginePreset], defaults: EngineDefaults) -> EngineDefaults {
    let pick = |current: Option<usize>, role: EngineRole| {
        current
            .filter(|index| {
                presets
                    .get(*index)
                    .is_some_and(|preset| preset.purpose.includes(role))
            })
            .or_else(|| {
                presets
                    .iter()
                    .position(|preset| preset.purpose.includes(role))
            })
    };
    EngineDefaults {
        analysis: pick(defaults.analysis, EngineRole::Analysis),
        opponent: pick(defaults.opponent, EngineRole::Opponent),
    }
}

impl App {
    /// Redraws everything that depends on session state.
    fn refresh(&self) {
        let (status_text, history, inspected) = {
            let session = self.session.borrow();
            self.clock_display
                .update(&session, self.flipped.get(), self.time_control.get());
            (
                session.status_text(),
                session
                    .history()
                    .iter()
                    .map(|record| record.san.clone())
                    .collect::<Vec<_>>(),
                session.inspected_index(),
            )
        };
        self.status.set_text(&status_text);
        let review = self.review.borrow().clone();
        self.updating.set(true);
        rebuild_move_list(&self.moves, &history, inspected, &review);
        self.updating.set(false);
        self.board.queue_draw();
    }

    /// Writes the active engine configuration to the preferences file.
    fn save_engine_settings(&self) {
        let settings = crate::adapters::engine_settings::EngineSettings {
            command: self.engine_command.borrow().clone(),
            depth: self.depth.get(),
            options: self.engine_options.borrow().clone(),
        };
        let index = self.selected_preset.get();
        let mut presets = self.engine_presets.borrow_mut();
        if let Some(preset) = presets.get_mut(index) {
            preset.settings = settings.clone();
        }
        let defaults = self.engine_defaults.get();
        let mut store = self.engine_settings.borrow_mut();
        let _ = store.save(&settings);
        let _ = store.save_presets(&presets, defaults);
    }

    /// Persists the preset list and both default selections.
    fn save_presets(&self) {
        let presets = self.engine_presets.borrow();
        let defaults = self.engine_defaults.get();
        let _ = self
            .engine_settings
            .borrow_mut()
            .save_presets(&presets, defaults);
    }

    /// Opens one preset in the editor and applies it to the engine fields.
    fn apply_preset(&self, index: usize) {
        let Some(preset) = self.engine_presets.borrow().get(index).cloned() else {
            return;
        };
        *self.engine_command.borrow_mut() = preset.settings.command.clone();
        self.depth.set(preset.settings.depth);
        *self.engine_options.borrow_mut() = preset.settings.options.clone();
        self.selected_preset.set(index);
        self.save_engine_settings();
    }

    fn add_preset(&self) {
        let mut presets = self.engine_presets.borrow_mut();
        let index = presets.len();
        presets.push(EnginePreset {
            name: format!("Engine {}", index + 1),
            purpose: EnginePurpose::Both,
            settings: crate::adapters::engine_settings::EngineSettings::default(),
        });
        let mut defaults = self.engine_defaults.get();
        for role in [EngineRole::Analysis, EngineRole::Opponent] {
            if defaults.for_role(role).is_none() {
                defaults.set_role(role, Some(index));
            }
        }
        self.engine_defaults
            .set(normalized_defaults(&presets, defaults));
        drop(presets);
        self.apply_preset(index);
    }

    fn remove_preset(&self, index: usize) {
        let mut presets = self.engine_presets.borrow_mut();
        if index >= presets.len() {
            return;
        }
        presets.remove(index);
        let mut defaults = self.engine_defaults.get();
        for role in [EngineRole::Analysis, EngineRole::Opponent] {
            let current = defaults.for_role(role);
            defaults.set_role(
                role,
                current.and_then(|current| {
                    if current == index {
                        None
                    } else if current > index {
                        Some(current - 1)
                    } else {
                        Some(current)
                    }
                }),
            );
        }
        let defaults = normalized_defaults(&presets, defaults);
        let selected = self.selected_preset.get();
        let next = if presets.is_empty() {
            0
        } else if selected > index {
            selected - 1
        } else {
            selected.min(presets.len() - 1)
        };
        drop(presets);
        self.engine_defaults.set(defaults);
        if self.engine_presets.borrow().is_empty() {
            *self.engine_command.borrow_mut() = String::new();
            self.depth.set(4);
            *self.engine_options.borrow_mut() =
                crate::application::engine_options::OptionValues::default();
            self.selected_preset.set(0);
            self.stop_engine();
            self.save_engine_settings();
        } else {
            self.apply_preset(next);
        }
    }

    /// Changes what a preset may be used for and repairs its defaults.
    fn set_preset_purpose(&self, index: usize, purpose: EnginePurpose) {
        let mut presets = self.engine_presets.borrow_mut();
        let Some(preset) = presets.get_mut(index) else {
            return;
        };
        let before = self.engine_defaults.get();
        preset.purpose = purpose;
        let mut defaults = before;
        for role in [EngineRole::Analysis, EngineRole::Opponent] {
            if purpose.includes(role) && before.for_role(role).is_none() {
                defaults.set_role(role, Some(index));
            }
        }
        let defaults = normalized_defaults(&presets, defaults);
        drop(presets);
        self.engine_defaults.set(defaults);
        self.save_presets();
    }

    /// Makes the selected preset the default for one role.
    fn set_default_for(&self, role: EngineRole) {
        let index = self.selected_preset.get();
        let eligible = self
            .engine_presets
            .borrow()
            .get(index)
            .is_some_and(|preset| preset.purpose.includes(role));
        if !eligible {
            return;
        }
        let mut defaults = self.engine_defaults.get();
        defaults.set_role(role, Some(index));
        self.engine_defaults.set(defaults);
        self.save_presets();
    }

    /// The settings of the default preset for a role.
    fn settings_for_role(
        &self,
        role: EngineRole,
    ) -> Option<crate::adapters::engine_settings::EngineSettings> {
        let presets = self.engine_presets.borrow();
        self.engine_defaults
            .get()
            .preset(&presets, role)
            .map(|preset| preset.settings.clone())
    }

    /// Persists the last used play time control.
    fn save_time_control(&self) {
        let value = self.time_control.get().to_key();
        let _ = self.engine_settings.borrow_mut().save_time_control(&value);
    }

    /// Plays a move from the entry box or a board click.
    fn play(self: &Rc<Self>, text: &str) {
        // A tournament game takes the move first.
        if self.run.borrow().is_some() {
            let result = {
                let mut slot = self.run.borrow_mut();
                slot.as_mut().expect("checked").play_human_move(text)
            };
            match result {
                Ok(()) => {
                    self.entry.set_text("");
                    sync_run(&self.run, &self.session);
                    self.refresh();
                    self.status.set_text("your move played — engine thinking");
                    advance_run(
                        &self.run,
                        RunView {
                            session: &self.session,
                            board: &self.board,
                            moves: &self.moves,
                            updating: &self.updating,
                            status: &self.status,
                            run_button: &self.run_button,
                            results: &self.results,
                            games_list: &self.games_list,
                            history: &self.history,
                            history_store: &self.history_store,
                            history_index: &self.history_index,
                            clock_display: &self.clock_display,
                            flipped: &self.flipped,
                            time_control: &self.time_control,
                        },
                    );
                }
                Err(error) => self.status.set_text(&format!("{error}")),
            }
            return;
        }

        if crate::presentation::online::has_active_game(self) {
            crate::presentation::online::play_online(self, text);
            return;
        }

        let result = {
            let mut session = self.session.borrow_mut();
            if session.variant().is_some() {
                session.play_variant_move(text)
            } else if session.inspected_index().is_some() {
                session.play_variation_move(text)
            } else {
                session
                    .play_coordinate_move(text)
                    .or_else(|_| session.play_san_move(text))
            }
        };
        match result {
            Ok(()) => {
                self.entry.set_text("");
                // A played move makes this a different game from any stored one.
                if self.history_index.get().is_some() {
                    self.history_index.set(None);
                    self.review.borrow_mut().reset();
                    self.review_view.clear();
                }
                self.refresh();
                self.record_if_finished();
                if self.opponent_computer.get() {
                    self.ask_engine();
                }
            }
            Err(error) => self.status.set_text(&format!("{error}")),
        }
    }

    /// Starts a fresh game from the Play setup choices.
    fn start_game(&self) {
        use crate::application::clock::Side;

        if online::has_active_game(self) {
            self.status
                .set_text("finish the online game before starting another game");
            return;
        }

        let opponent_computer = self.opponent_computer.get();
        let control = self.time_control.get();
        let human_side = self.side_choice.get().resolve();
        let profile = crate::domain::variants::PROFILES
            .get(self.variant_index.get())
            .copied()
            .unwrap_or(crate::domain::variants::PROFILES[0]);
        let chess960 = profile.chess960;

        // Launch (or stop) the engine before touching the game, so an invalid
        // configuration does not leave a running clock behind.
        if opponent_computer {
            if let Err(error) = self.start_engine_for(EngineRole::Opponent, chess960) {
                self.status.set_text(&format!("engine: {error}"));
                return;
            }
        } else {
            self.stop_engine();
        }

        // A standalone game leaves any tournament run.
        if let Some(mut run) = self.run.borrow_mut().take() {
            run.cancel();
        }

        {
            let mut session = self.session.borrow_mut();
            session.new_profile_game(profile, chess960_index());
            session.start_clock(control);
            if let Some(clock) = session.clock_mut() {
                clock.start();
            }
        }

        self.flipped.set(human_side == Side::Black);
        self.history_index.set(None);
        self.review.borrow_mut().reset();
        self.review_view.clear();
        self.refresh();

        let side_name = if human_side == Side::White {
            "White"
        } else {
            "Black"
        };
        let opponent = if opponent_computer {
            "computer"
        } else {
            "human"
        };
        let engine_note = if opponent_computer && chess960 {
            " · UCI_Chess960 enabled"
        } else {
            ""
        };
        self.status.set_text(&format!(
            "game started — you play {side_name} against a {opponent}{engine_note}"
        ));

        // If the computer owns the side to move, let it open the game.
        if opponent_computer && human_side == Side::Black {
            self.ask_engine();
        }
    }

    /// Starts the default engine for a role if it is not already running.
    ///
    /// A running engine is reused only when its Chess960 mode matches; the
    /// option must change with the game type.
    fn ensure_engine(&self, role: EngineRole, chess960: bool) -> Result<(), String> {
        if self.engine.borrow().is_some() && self.engine_chess960.get() == Some(chess960) {
            Ok(())
        } else {
            self.start_engine_for(role, chess960)
        }
    }

    /// Launches the default engine for a role.
    fn start_engine_for(&self, role: EngineRole, chess960: bool) -> Result<(), String> {
        let settings = self.settings_for_role(role).ok_or_else(|| {
            format!(
                "configure a default {} engine on the Engines page first",
                role.label()
            )
        })?;
        let command = settings.command.clone();
        if command.trim().is_empty() {
            return Err("configure an engine command on the Engines page first".to_owned());
        }
        let mut parts = command.split_whitespace();
        let Some(binary) = parts.next() else {
            return Err("empty engine command".to_owned());
        };
        let args: Vec<&str> = parts.collect();
        let mut session = EngineSession::launch(binary, &args, Protocol::Uci)
            .map_err(|error| format!("{error}"))?;
        session.set_depth(settings.depth);
        let mut options = settings.options;
        options.set("UCI_Chess960", if chess960 { "true" } else { "false" });
        session.set_options(options);
        let available = session.read_options();
        if let Err(error) = session.apply_options(&available) {
            let _ = session.shutdown();
            return Err(format!("{error}"));
        }
        if let Some(old) = self.engine.borrow_mut().take() {
            let _ = old.shutdown();
        }
        *self.engine.borrow_mut() = Some(session);
        self.engine_chess960.set(Some(chess960));
        Ok(())
    }

    fn stop_engine(&self) {
        self.engine_chess960.set(None);
        if let Some(engine) = self.engine.borrow_mut().take() {
            let _ = engine.shutdown();
        }
    }

    /// Records the local game in the history once it has ended.
    fn record_if_finished(&self) {
        let entry = {
            let session = self.session.borrow();
            if !session.is_game_over() {
                return;
            }
            session.to_history_entry("Local game")
        };
        let Some(entry) = entry else {
            return;
        };
        let mut history = self.history.borrow_mut();
        // Avoid recording the same game twice.
        if history.entries().last() == Some(&entry) {
            if let Some(index) = history.len().checked_sub(1) {
                self.history_index.set(Some(index));
            }
            return;
        }
        let _ = history.record(entry);
        if let Some(index) = history.len().checked_sub(1) {
            self.history_index.set(Some(index));
        }
        let _ = self.history_store.borrow_mut().save(&history);
        rebuild_games_list(&self.games_list, &history, &self.updating);
    }

    /// Asks the configured engine for a reply to the current position.
    fn ask_engine(&self) {
        let mut slot = self.engine.borrow_mut();
        let Some(engine) = slot.as_mut() else {
            return;
        };
        self.status.set_text("computer is thinking…");
        let position = self.session.borrow().accepted_position().clone();
        if let Err(error) = engine.request_move(&position) {
            self.status.set_text(&format!("engine: {error}"));
            return;
        }
        drop(slot);

        let engine = self.engine.clone();
        let session = self.session.clone();
        let board = self.board.clone();
        let status = self.status.clone();
        let moves = self.moves.clone();
        let updating = self.updating.clone();
        let history = self.history.clone();
        let history_store = self.history_store.clone();
        let history_index = self.history_index.clone();
        let review = self.review.clone();
        let review_view = self.review_view.clone();
        let clock_display = self.clock_display.clone();
        let flipped = self.flipped.clone();
        let time_control = self.time_control.clone();
        let games_list = self.games_list.clone();
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
            // A timeout stops and drops the engine; stop polling as well so a
            // late bestmove cannot be applied to a finished game.
            if engine.borrow().is_none() || session.borrow().is_game_over() {
                return gtk::glib::ControlFlow::Break;
            }
            let result = {
                let slot = engine.borrow();
                slot.as_ref().and_then(|engine| engine.poll_move())
            };
            match result {
                Some(Ok(mv)) => {
                    let applied = session.borrow_mut().play_coordinate_move(&mv);
                    match applied {
                        Ok(()) => {
                            // The engine's move makes this a different game from
                            // any stored one, as with a human move.
                            if history_index.get().is_some() {
                                history_index.set(None);
                                review.borrow_mut().reset();
                                review_view.clear();
                            }
                            // The engine's move must update the move list and
                            // the game-over state, not just the board.
                            let (history_san, inspected, over, outcome) = {
                                let session = session.borrow();
                                (
                                    session
                                        .history()
                                        .iter()
                                        .map(|record| record.san.clone())
                                        .collect::<Vec<_>>(),
                                    session.inspected_index(),
                                    session.is_game_over(),
                                    session.outcome(),
                                )
                            };
                            let empty = crate::application::review::Review::new();
                            updating.set(true);
                            rebuild_move_list(&moves, &history_san, inspected, &empty);
                            updating.set(false);
                            board.queue_draw();
                            clock_display.update(
                                &session.borrow(),
                                flipped.get(),
                                time_control.get(),
                            );

                            if over {
                                let text = outcome.unwrap_or_else(|| "*".to_owned());
                                status.set_text(&format!("game over: {text}"));
                                // Record the finished game in the history.
                                let entry = session.borrow().to_history_entry("Local game");
                                if let Some(entry) = entry {
                                    let mut history = history.borrow_mut();
                                    if history.entries().last() != Some(&entry) {
                                        let _ = history.record(entry);
                                        let _ = history_store.borrow_mut().save(&history);
                                        rebuild_games_list(&games_list, &history, &updating);
                                    }
                                    if let Some(index) = history.len().checked_sub(1) {
                                        history_index.set(Some(index));
                                    }
                                }
                            } else {
                                status.set_text("your move");
                            }
                        }
                        Err(error) => {
                            status.set_text(&format!("engine move {mv} rejected: {error}"))
                        }
                    }
                    gtk::glib::ControlFlow::Break
                }
                Some(Err(error)) => {
                    engine.borrow_mut().take();
                    status.set_text(&format!("engine stopped: {error}"));
                    gtk::glib::ControlFlow::Break
                }
                None => gtk::glib::ControlFlow::Continue,
            }
        });
    }
}

/// Applies the application stylesheet and asks the platform for a dark base.
fn install_style() {
    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_interface_color_scheme(gtk::InterfaceColorScheme::Dark);
    }
    let provider = gtk::CssProvider::new();
    provider.load_from_string(include_str!("style.css"));
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn build_ui(app: &Application) {
    crate::adapters::migration::migrate_legacy_data();
    install_style();

    let session: Shared = Rc::new(RefCell::new(Session::default()));
    let engine: EngineSlot = Rc::new(RefCell::new(None));
    let run: RunSlot = Rc::new(RefCell::new(None));

    let board = DrawingArea::builder()
        .content_width(440)
        .content_height(440)
        .hexpand(true)
        .vexpand(true)
        .build();

    let status = gtk::Label::new(Some(&session.borrow().status_text()));
    status.set_xalign(0.0);
    status.set_selectable(true);
    status.set_ellipsize(gtk::pango::EllipsizeMode::End);
    status.add_css_class("monospace");
    status.add_css_class("status-bar");

    let moves = ListBox::new();
    moves.set_selection_mode(gtk::SelectionMode::Single);
    moves.add_css_class("moves-list");

    let entry = gtk::Entry::builder()
        .placeholder_text("Move (e2e4 or Nf3)")
        .build();

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Rusty Castle")
        .default_width(1280)
        .default_height(880)
        .build();

    let edit = gtk::ToggleButton::with_label("Edit");
    let run_button = gtk::Button::with_label("Run");
    run_button.add_css_class("primary");
    run_button.set_sensitive(false);
    let results = gtk::Label::new(Some(""));
    results.set_xalign(0.0);
    results.set_wrap(true);
    results.set_selectable(true);
    results.add_css_class("monospace");

    let games_list = gtk::ListBox::new();
    games_list.set_selection_mode(gtk::SelectionMode::Single);
    games_list.add_css_class("history-list");

    let review_view = ReviewView::new();

    let history_path = crate::adapters::history_store::default_path();
    let (history_store, history, history_error) =
        match crate::adapters::history_store::HistoryStore::open(&history_path) {
            Ok(store) => match store.load() {
                Ok(history) => (store, history, None),
                Err(error) => (
                    crate::adapters::history_store::HistoryStore::open_in_memory()
                        .expect("in-memory history database"),
                    crate::application::history::GameHistory::new(),
                    Some(error),
                ),
            },
            Err(error) => (
                crate::adapters::history_store::HistoryStore::open_in_memory()
                    .expect("in-memory history database"),
                crate::application::history::GameHistory::new(),
                Some(error),
            ),
        };

    let clock_display = ClockView::new();

    let engine_settings_path = crate::adapters::preferences::default_path();
    let mut engine_store =
        match crate::adapters::engine_settings::EngineSettingsStore::open(&engine_settings_path) {
            Ok(store) => store,
            Err(_) => crate::adapters::engine_settings::EngineSettingsStore::new(
                engine_settings_path,
                crate::adapters::preferences::Preferences::default(),
            ),
        };
    let mut engine_presets = engine_store.presets();
    if engine_presets.is_empty() {
        let settings = engine_store.settings();
        if !settings.command.trim().is_empty() {
            engine_presets.push(EnginePreset {
                name: preset_name(&settings.command),
                purpose: EnginePurpose::Both,
                settings,
            });
        }
    }
    let mut engine_defaults = normalized_defaults(&engine_presets, engine_store.defaults());
    if !engine_presets.is_empty() {
        let _ = engine_store.save_presets(&engine_presets, engine_defaults);
    }
    let selected_preset = if engine_presets.is_empty() {
        0
    } else {
        engine_defaults
            .analysis
            .or(engine_defaults.opponent)
            .unwrap_or(0)
            .min(engine_presets.len() - 1)
    };
    if engine_presets.is_empty() {
        engine_defaults = EngineDefaults::default();
    }
    let engine_settings = engine_presets
        .get(selected_preset)
        .map(|preset| preset.settings.clone())
        .unwrap_or_else(|| engine_store.settings());
    let saved_time_control = engine_store
        .time_control()
        .and_then(|value| TimeControl::from_key(&value))
        .unwrap_or_else(|| TimeControl::incremental(300, 0));

    let app_state = Rc::new(App {
        session,
        engine,
        run,
        board,
        status,
        moves,
        entry,
        updating: Rc::new(std::cell::Cell::new(false)),
        selected: Rc::new(RefCell::new(None)),
        edit,
        engine_command: Rc::new(RefCell::new(engine_settings.command.clone())),
        depth: Rc::new(std::cell::Cell::new(engine_settings.depth)),
        engine_options: Rc::new(RefCell::new(engine_settings.options.clone())),
        engine_settings: Rc::new(RefCell::new(engine_store)),
        engine_presets: Rc::new(RefCell::new(engine_presets)),
        selected_preset: Rc::new(std::cell::Cell::new(selected_preset)),
        engine_defaults: Rc::new(std::cell::Cell::new(engine_defaults)),
        engine_available: Rc::new(RefCell::new(None)),
        engine_chess960: Rc::new(std::cell::Cell::new(None)),
        run_button: run_button.clone(),
        results: results.clone(),
        games_list: games_list.clone(),
        review_view: review_view.clone(),
        history: Rc::new(RefCell::new(history)),
        history_store: Rc::new(RefCell::new(history_store)),
        history_index: Rc::new(std::cell::Cell::new(None)),
        review: Rc::new(RefCell::new(crate::application::review::Review::new())),
        clock_display: clock_display.clone(),
        flipped: Rc::new(std::cell::Cell::new(false)),
        opponent_computer: Rc::new(std::cell::Cell::new(true)),
        side_choice: Rc::new(std::cell::Cell::new(SideChoice::White)),
        time_control: Rc::new(std::cell::Cell::new(saved_time_control)),
        variant_index: Rc::new(std::cell::Cell::new(0)),
        online: Rc::new(RefCell::new(online::OnlineState::load())),
        online_ui: Rc::new(RefCell::new(None)),
        online_panel: Rc::new(RefCell::new(None)),
        online_view: Rc::new(RefCell::new(None)),
        messages_ui: Rc::new(RefCell::new(None)),
        window: window.clone(),
    });

    // Keep the board square and let it grow with the window. The fixed
    // measurements cover the rail, panel, margins, header, move strip, clocks,
    // and card padding; the rest is available for the board.
    {
        let board = app_state.board.clone();
        let window = app_state.window.clone();
        let last = Rc::new(std::cell::Cell::new(0i32));
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(150), move || {
            if window.width() <= 0 || window.height() <= 0 {
                return gtk::glib::ControlFlow::Continue;
            }
            let by_width = window.width() - 472;
            let by_height = window.height() - 438;
            let side = by_width.min(by_height).clamp(320, 760);
            if last.get() != side {
                last.set(side);
                board.set_content_width(side);
                board.set_content_height(side);
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    // Tick the clock once a second. The display is part of the board area, so
    // the timer lives here rather than inside the Play panel.
    {
        let app = app_state.clone();
        gtk::glib::timeout_add_local(std::time::Duration::from_secs(1), move || {
            if online::handle_clock_tick(&app) {
                return gtk::glib::ControlFlow::Continue;
            }
            let mut session = app.session.borrow_mut();
            if session.clock().is_none() {
                return gtk::glib::ControlFlow::Continue;
            }
            if !session.clock().is_some_and(|clock| clock.is_running()) {
                return gtk::glib::ControlFlow::Continue;
            }
            if session.is_game_over() {
                if let Some(clock) = session.clock_mut() {
                    clock.pause();
                }
                let outcome = session.outcome().unwrap_or_else(|| "*".to_owned());
                app.clock_display
                    .update(&session, app.flipped.get(), app.time_control.get());
                drop(session);
                app.status.set_text(&format!("game over: {outcome}"));
                return gtk::glib::ControlFlow::Continue;
            }
            let side = session.clock().expect("clock present").turn();
            let result = session
                .clock_mut()
                .expect("clock present")
                .tick(std::time::Duration::from_secs(1));
            if result.is_err() {
                session.timeout(side);
            }
            let outcome = session.outcome();
            app.clock_display
                .update(&session, app.flipped.get(), app.time_control.get());
            drop(session);
            if result.is_err() {
                // The engine must not get to move after its clock expired.
                app.stop_engine();
                let side_name = match side {
                    crate::application::clock::Side::White => "White",
                    crate::application::clock::Side::Black => "Black",
                };
                let outcome = outcome.unwrap_or_else(|| "*".to_owned());
                app.status.set_text(&format!(
                    "game over: {outcome} — {side_name} ran out of time"
                ));
                app.record_if_finished();
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    // ---- Layout -----------------------------------------------------------
    // One board and one move strip; only the context panel changes with mode.
    // A widget can have a single parent, so the board is not duplicated.
    let panel_stack = gtk::Stack::new();
    panel_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    panel_stack.set_valign(gtk::Align::Fill);
    // Use the active page's height, so a taller Analyze/Engines page does not
    // make the Play setup scroll when it already fits.
    panel_stack.set_vhomogeneous(false);
    panel_stack.add_named(&build_play_panel(&app_state), Some("play"));
    panel_stack.add_named(&build_analyze_panel(&app_state), Some("analyze"));
    let (online_panel, online_panel_ui) = online::build_online_panel(&app_state);
    *app_state.online_panel.borrow_mut() = Some(online_panel_ui);
    panel_stack.add_named(&online_panel, Some("online"));

    let mode_title = gtk::Label::new(Some("Play"));
    mode_title.add_css_class("mode-title");
    let mode_hint = gtk::Label::new(Some("Board, clocks, and opponents"));
    mode_hint.add_css_class("dim-label");
    mode_hint.add_css_class("mode-hint");
    let mode_header = gtk::Box::new(Orientation::Horizontal, 12);
    mode_header.add_css_class("mode-header");
    mode_header.append(&mode_title);
    mode_header.append(&mode_hint);

    let board_page = board_and_panel(&app_state, &panel_stack);
    let engines_page = scroll_page(&build_engines_screen(&app_state));
    let (identities_page, identities_ui) = online::build_identities_screen(&app_state);
    *app_state.online_ui.borrow_mut() = Some(identities_ui);
    let identities_page = scroll_page(&identities_page);
    let (messages_page, messages_ui) = messages::build_messages_screen(&app_state);
    *app_state.messages_ui.borrow_mut() = Some(messages_ui);
    let messages_page = scroll_page(&messages_page);
    let content_stack = gtk::Stack::new();
    content_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    content_stack.set_vhomogeneous(false);
    content_stack.set_vexpand(true);
    content_stack.set_hexpand(true);
    content_stack.add_named(&board_page, Some("board"));
    content_stack.add_named(&engines_page, Some("engines"));
    content_stack.add_named(&identities_page, Some("identities"));
    content_stack.add_named(&messages_page, Some("messages"));

    let move_strip = build_move_strip(&app_state);
    let view = gtk::Box::new(Orientation::Vertical, 0);
    view.set_hexpand(true);
    view.set_vexpand(true);
    view.append(&mode_header);
    view.append(&content_stack);
    view.append(&move_strip);

    let rail = gtk::Box::new(Orientation::Vertical, 6);
    rail.add_css_class("rail");
    rail.set_width_request(72);
    rail.set_margin_top(12);
    rail.set_margin_bottom(12);

    let mark = gtk::Label::new(Some("\u{265C}"));
    mark.add_css_class("app-mark");
    mark.set_size_request(40, 40);
    mark.set_halign(gtk::Align::Center);
    mark.set_valign(gtk::Align::Center);
    mark.set_margin_bottom(14);
    rail.append(&mark);

    let mut group: Option<gtk::ToggleButton> = None;
    let mut nav_play: Option<gtk::ToggleButton> = None;
    for (name, label, icon_name) in [
        ("play", "Play", "media-playback-start-symbolic"),
        ("analyze", "Analyze", "edit-find-symbolic"),
        ("engines", "Engines", "preferences-system-symbolic"),
        ("identities", "Identities", "system-users-symbolic"),
        ("messages", "Messages", "mail-message-new-symbolic"),
    ] {
        let button = gtk::ToggleButton::new();
        button.add_css_class("nav-button");
        button.set_width_request(60);
        button.set_halign(gtk::Align::Center);
        button.set_tooltip_text(Some(label));

        let content = gtk::Box::new(Orientation::Vertical, 4);
        content.set_halign(gtk::Align::Center);
        let icon = gtk::Image::from_icon_name(icon_name);
        icon.set_pixel_size(22);
        let text = gtk::Label::new(Some(label));
        text.add_css_class("nav-label");
        content.append(&icon);
        content.append(&text);
        button.set_child(Some(&content));

        if name == "play" {
            nav_play = Some(button.clone());
        }
        if let Some(previous) = &group {
            button.set_group(Some(previous));
        } else {
            group = Some(button.clone());
            button.set_active(true);
        }
        let app = app_state.clone();
        let panel_stack = panel_stack.clone();
        let content_stack = content_stack.clone();
        let move_strip = move_strip.clone();
        let mode_title = mode_title.clone();
        let mode_hint = mode_hint.clone();
        button.connect_toggled(move |button| {
            if button.is_active() {
                mode_title.set_text(label);
                mode_hint.set_text(match name {
                    "play" => "Board, clocks, and opponents",
                    "analyze" => "Engine review and game history",
                    "identities" => "Tailcat identity, contacts, and challenges",
                    "messages" => "Chat with your online opponents",
                    _ => "Engine presets, purposes, and role defaults",
                });
                if name == "play" && online::has_active_game(&app) {
                    mode_title.set_text("Online");
                    mode_hint.set_text("Online game over tailcat");
                }
                match name {
                    "engines" => {
                        content_stack.set_visible_child_name("engines");
                        move_strip.set_visible(false);
                    }
                    "identities" => {
                        content_stack.set_visible_child_name("identities");
                        move_strip.set_visible(false);
                    }
                    "messages" => {
                        content_stack.set_visible_child_name("messages");
                        move_strip.set_visible(false);
                        messages::refresh_messages_ui(&app);
                    }
                    _ => {
                        content_stack.set_visible_child_name("board");
                        if name == "play" && online::has_active_game(&app) {
                            panel_stack.set_visible_child_name("online");
                        } else {
                            panel_stack.set_visible_child_name(name);
                        }
                        move_strip.set_visible(true);
                    }
                }
            }
        });
        rail.append(&button);
    }

    if let Some(nav_play) = nav_play {
        *app_state.online_view.borrow_mut() = Some(online::OnlineView {
            panel_stack: panel_stack.clone(),
            content_stack: content_stack.clone(),
            move_strip: move_strip.clone(),
            mode_title: mode_title.clone(),
            mode_hint: mode_hint.clone(),
            nav_play,
        });
    }

    let root = gtk::Box::new(Orientation::Horizontal, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);
    root.append(&rail);
    root.append(&view);
    app_state.window.set_child(Some(&root));
    {
        let app = app_state.clone();
        app_state.window.connect_close_request(move |_| {
            online::shutdown_online(&app);
            app.stop_engine();
            gtk::glib::Propagation::Proceed
        });
    }

    wire_board(&app_state);
    wire_entry(&app_state);
    wire_keys(&app_state);
    wire_move_list(&app_state);

    app_state.refresh();
    {
        let app = app_state.clone();
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
            online::poll_online_events(&app);
            gtk::glib::ControlFlow::Continue
        });
    }
    {
        let history = app_state.history.borrow();
        rebuild_games_list(&app_state.games_list, &history, &app_state.updating);
    }
    if let Some(error) = history_error {
        app_state
            .status
            .set_text(&format!("history database unavailable: {error}"));
    }
    app_state.window.present();
}

/// Wraps a full-page screen so tall content scrolls instead of forcing the
/// window's minimum height.
fn scroll_page(child: &impl IsA<gtk::Widget>) -> ScrolledWindow {
    ScrolledWindow::builder()
        .child(child)
        .hscrollbar_policy(gtk::PolicyType::Automatic)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .build()
}

/// A board plus a context panel, the shape every mode shares.
fn board_and_panel(app: &Rc<App>, panel: &impl IsA<gtk::Widget>) -> gtk::Box {
    let board_area = gtk::Box::new(Orientation::Vertical, 4);
    board_area.add_css_class("board-card");
    board_area.set_hexpand(false);
    board_area.set_vexpand(true);
    board_area.set_halign(gtk::Align::Center);
    board_area.set_valign(gtk::Align::Start);
    // Black plays from the top of the board, white from the bottom.
    board_area.append(&player_row(
        &app.clock_display.top_captured,
        &app.clock_display.top,
    ));
    board_area.append(&app.board);
    board_area.append(&player_row(
        &app.clock_display.bottom_captured,
        &app.clock_display.bottom,
    ));

    let row = gtk::Box::new(Orientation::Horizontal, 20);
    row.set_hexpand(false);
    row.set_vexpand(true);
    row.set_halign(gtk::Align::Center);
    row.set_margin_top(12);
    row.set_margin_bottom(20);
    row.set_margin_start(20);
    row.set_margin_end(20);
    // The context panel can outgrow a short window; scroll it rather than
    // letting the card clip its controls.
    let panel_scroll = ScrolledWindow::builder()
        .child(panel)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .build();
    row.append(&board_area);
    row.append(&panel_scroll);
    row
}

/// A player's captured pieces and material lead on the left, its clock on the
/// right, spanning the board's width.
fn player_row(captured: &CapturedView, clock: &gtk::Label) -> gtk::Box {
    let row = gtk::Box::new(Orientation::Horizontal, 6);
    row.set_hexpand(true);
    row.append(&captured.area);
    row.append(&captured.points);
    let spacer = gtk::Box::new(Orientation::Vertical, 0);
    spacer.set_hexpand(true);
    row.append(&spacer);
    row.append(clock);
    row
}

/// Play: a Game tab for ordinary play and a Tournament tab for tournaments.
///
/// The two are separate so a normal game is never cluttered with tournament
/// controls.
fn build_play_panel(app: &Rc<App>) -> gtk::Box {
    let panel = gtk::Box::new(Orientation::Vertical, 10);
    panel.add_css_class("panel-card");
    panel.set_width_request(300);

    let tabs = gtk::Notebook::new();
    tabs.append_page(&build_game_tab(app), Some(&gtk::Label::new(Some("Game"))));
    tabs.append_page(
        &build_tournament_tab(app),
        Some(&gtk::Label::new(Some("Tournament"))),
    );
    panel.append(&tabs);

    panel
}

/// The Game tab: clocks, variant, and the engine for ordinary play.
fn build_game_tab(app: &Rc<App>) -> gtk::Box {
    let tab = gtk::Box::new(Orientation::Vertical, 14);

    let hint = gtk::Label::new(Some("Choose your side, opponent, and time control."));
    hint.set_xalign(0.0);
    hint.set_wrap(true);
    hint.add_css_class("dim-label");
    tab.append(&hint);

    // Opponent: a human sharing the board, or the configured engine.
    tab.append(&section_label("OPPONENT"));
    let opponent_row = gtk::Box::new(Orientation::Horizontal, 4);
    opponent_row.add_css_class("segmented");
    let human = gtk::ToggleButton::with_label("Human");
    human.add_css_class("segment");
    human.set_hexpand(true);
    let computer = gtk::ToggleButton::with_label("Computer");
    computer.add_css_class("segment");
    computer.set_hexpand(true);
    computer.set_tooltip_text(Some(
        "Uses the opponent default engine from the Engines page when the game starts.",
    ));
    computer.set_group(Some(&human));
    if app.opponent_computer.get() {
        computer.set_active(true);
    } else {
        human.set_active(true);
    }
    opponent_row.append(&human);
    opponent_row.append(&computer);
    tab.append(&opponent_row);

    let opponent_summary = gtk::Label::new(None);
    opponent_summary.set_xalign(0.0);
    opponent_summary.set_wrap(true);
    opponent_summary.add_css_class("dim-label");
    opponent_summary.add_css_class("preset-hint");
    let summary_text = |app: &App| {
        if !app.opponent_computer.get() {
            return "Two humans share this board.".to_owned();
        }
        let presets = app.engine_presets.borrow().clone();
        let defaults = app.engine_defaults.get();
        match defaults.preset(&presets, EngineRole::Opponent) {
            Some(preset) => format!("Engine: {} · depth {}", preset.name, preset.settings.depth),
            None => "No opponent engine yet — add one on the Engines page.".to_owned(),
        }
    };
    opponent_summary.set_text(&summary_text(app));
    tab.append(&opponent_summary);
    {
        let app = app.clone();
        let summary = opponent_summary.clone();
        let text = summary_text;
        human.connect_toggled(move |button| {
            if button.is_active() {
                app.opponent_computer.set(false);
                summary.set_text(&text(&app));
            }
        });
    }
    {
        let app = app.clone();
        let summary = opponent_summary.clone();
        let text = summary_text;
        computer.connect_toggled(move |button| {
            if button.is_active() {
                app.opponent_computer.set(true);
                summary.set_text(&text(&app));
            }
        });
    }

    // Which side the user takes.
    tab.append(&section_label("PLAY AS"));
    let side_row = gtk::Box::new(Orientation::Horizontal, 4);
    side_row.add_css_class("segmented");
    let white = gtk::ToggleButton::with_label("White");
    white.add_css_class("segment");
    white.set_hexpand(true);
    let black = gtk::ToggleButton::with_label("Black");
    black.add_css_class("segment");
    black.set_hexpand(true);
    black.set_group(Some(&white));
    let random = gtk::ToggleButton::with_label("Random");
    random.add_css_class("segment");
    random.set_hexpand(true);
    random.set_group(Some(&white));
    match app.side_choice.get() {
        SideChoice::White => white.set_active(true),
        SideChoice::Black => black.set_active(true),
        SideChoice::Random => random.set_active(true),
    }
    side_row.append(&white);
    side_row.append(&black);
    side_row.append(&random);
    tab.append(&side_row);
    for (button, choice) in [
        (&white, SideChoice::White),
        (&black, SideChoice::Black),
        (&random, SideChoice::Random),
    ] {
        let app = app.clone();
        button.connect_toggled(move |button| {
            if !button.is_active() {
                return;
            }
            app.side_choice.set(choice);
            match choice {
                SideChoice::White => {
                    app.flipped.set(false);
                    app.refresh();
                }
                SideChoice::Black => {
                    app.flipped.set(true);
                    app.refresh();
                }
                SideChoice::Random => {}
            }
        });
    }

    // Time control: the button opens a small preset picker.
    tab.append(&section_label("TIME CONTROL"));
    let time_button = gtk::Button::new();
    time_button.add_css_class("time-control");
    time_button.set_hexpand(true);
    let time_content = gtk::Box::new(Orientation::Horizontal, 8);
    time_content.set_halign(gtk::Align::Center);
    let time_label = gtk::Label::new(Some(&app.time_control.get().label()));
    time_label.add_css_class("title-3");
    let chevron = gtk::Image::from_icon_name("pan-down-symbolic");
    time_content.append(&time_label);
    time_content.append(&chevron);
    time_button.set_child(Some(&time_content));
    tab.append(&time_button);
    let popover = build_time_popover(app, &time_label, &time_button);
    {
        let popover = popover.clone();
        time_button.connect_clicked(move |_| {
            if popover.is_visible() {
                popover.popdown();
            } else {
                popover.popup();
            }
        });
    }

    // Variant. This only selects what Start game will create.
    tab.append(&section_label("VARIANT"));
    let variant_names: Vec<&str> = crate::domain::variants::PROFILES
        .iter()
        .map(|profile| profile.name)
        .collect();
    let variant_dropdown = gtk::DropDown::from_strings(&variant_names);
    variant_dropdown.set_size_request(-1, 42);
    variant_dropdown.set_hexpand(true);
    variant_dropdown.set_selected(app.variant_index.get() as u32);
    tab.append(&variant_dropdown);
    {
        let app = app.clone();
        variant_dropdown.connect_selected_notify(move |dropdown| {
            app.variant_index.set(dropdown.selected() as usize);
        });
    }

    let start = gtk::Button::with_label("Start game");
    start.add_css_class("primary");
    start.set_hexpand(true);
    start.set_margin_top(4);
    tab.append(&start);
    {
        let app = app.clone();
        start.connect_clicked(move |_| app.start_game());
    }

    tab
}

fn section_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("eyebrow");
    label
}

/// A popover with the usual bullet, blitz, rapid and daily presets.
fn build_time_popover(
    app: &Rc<App>,
    time_label: &gtk::Label,
    anchor: &gtk::Button,
) -> gtk::Popover {
    let popover = gtk::Popover::new();
    popover.add_css_class("time-popover");
    popover.set_parent(anchor);
    popover.set_position(gtk::PositionType::Bottom);
    popover.set_has_arrow(true);

    let content = gtk::Box::new(Orientation::Vertical, 12);
    content.set_width_request(280);
    let title = gtk::Label::new(Some("Time control"));
    title.set_xalign(0.0);
    title.add_css_class("title-3");
    content.append(&title);

    let sections: [(&str, Vec<TimeControl>); 4] = [
        (
            "BULLET",
            vec![
                TimeControl::incremental(60, 0),
                TimeControl::incremental(60, 1),
                TimeControl::incremental(120, 1),
            ],
        ),
        (
            "BLITZ",
            vec![
                TimeControl::incremental(180, 0),
                TimeControl::incremental(180, 2),
                TimeControl::incremental(300, 0),
            ],
        ),
        (
            "RAPID",
            vec![
                TimeControl::incremental(600, 0),
                TimeControl::incremental(600, 5),
                TimeControl::incremental(900, 10),
            ],
        ),
        (
            "DAILY",
            vec![
                TimeControl::per_move(86_400),
                TimeControl::per_move(3 * 86_400),
                TimeControl::per_move(7 * 86_400),
            ],
        ),
    ];

    let mut group: Option<gtk::ToggleButton> = None;
    for (heading, presets) in sections {
        let label = section_label(heading);
        content.append(&label);

        let grid = gtk::Grid::builder()
            .column_homogeneous(true)
            .column_spacing(6)
            .row_spacing(6)
            .build();
        for (index, control) in presets.into_iter().enumerate() {
            let button = gtk::ToggleButton::with_label(&control.label());
            button.add_css_class("time-choice");
            button.set_hexpand(true);
            if let Some(first) = &group {
                button.set_group(Some(first));
            } else {
                group = Some(button.clone());
            }
            if app.time_control.get() == control {
                button.set_active(true);
            }
            let app = app.clone();
            let time_label = time_label.clone();
            let popover = popover.clone();
            button.connect_toggled(move |button| {
                if !button.is_active() {
                    return;
                }
                app.time_control.set(control);
                app.save_time_control();
                time_label.set_text(&control.label());
                app.refresh();
                popover.popdown();
            });
            grid.attach(&button, (index % 3) as i32, (index / 3) as i32, 1, 1);
        }
        content.append(&grid);
    }

    popover.set_child(Some(&content));
    popover
}

/// The Tournament tab: create, run, and cancel a tournament.
fn build_tournament_tab(app: &Rc<App>) -> gtk::Box {
    let tab = gtk::Box::new(Orientation::Vertical, 10);

    let hint = gtk::Label::new(Some("Round-robin between engines or against you."));
    hint.set_xalign(0.0);
    hint.set_wrap(true);
    hint.add_css_class("dim-label");
    tab.append(&hint);

    let tournament_entry = gtk::Entry::builder()
        .placeholder_text("Players: A, B, C")
        .build();
    tab.append(&tournament_entry);

    let tournament_row = gtk::Box::new(Orientation::Horizontal, 6);
    let tournament_button = gtk::Button::with_label("Create");
    let run_button = app.run_button.clone();
    let cancel_button = gtk::Button::with_label("Cancel");
    tournament_row.append(&tournament_button);
    tournament_row.append(&run_button);
    tournament_row.append(&cancel_button);
    tab.append(&tournament_row);

    // One switch per participant: human or computer.
    let players_label = gtk::Label::new(Some("PLAYERS"));
    players_label.set_xalign(0.0);
    players_label.add_css_class("eyebrow");
    tab.append(&players_label);

    let players = gtk::Box::new(Orientation::Vertical, 4);
    tab.append(&players);

    let tournament_label = gtk::Label::new(Some(""));
    tournament_label.set_xalign(0.0);
    tournament_label.set_wrap(true);
    tournament_label.set_selectable(true);
    tournament_label.add_css_class("monospace");
    tab.append(&tournament_label);

    // Standings and finished games, kept visible after the tournament ends.
    tab.append(&app.results);

    wire_tournament(
        app,
        TournamentWidgets {
            entry: &tournament_entry,
            create: &tournament_button,
            run_button: &run_button,
            cancel: &cancel_button,
            players: &players,
            label: &tournament_label,
        },
    );

    tab
}

/// Analyze: engine output, import, and export.
fn build_analyze_panel(app: &Rc<App>) -> gtk::Box {
    let panel = gtk::Box::new(Orientation::Vertical, 10);
    panel.add_css_class("panel-card");
    panel.set_width_request(300);

    // Every game played, listed so one can be chosen for review.
    let games_label = gtk::Label::new(Some("GAME HISTORY"));
    games_label.set_xalign(0.0);
    games_label.add_css_class("eyebrow");
    panel.append(&games_label);

    let games_scroll = ScrolledWindow::builder()
        .child(&app.games_list)
        .min_content_height(80)
        .vexpand(true)
        .build();
    panel.append(&games_scroll);

    // The review summary for the selected game: restored from its saved
    // review, or filled in by a new review run.
    let review_view = app.review_view.clone();

    {
        let app = app.clone();
        let games_list = app.games_list.clone();
        let updating = app.updating.clone();
        games_list.connect_row_selected(move |_, row| {
            if updating.get() {
                return;
            }
            // Never let reviewing history clobber a live online game.
            if online::has_active_game(&app) {
                return;
            }
            let Some(row) = row else { return };
            let (index, entry) = {
                let history = app.history.borrow();
                let Some(index) = history.index_newest_first(row.index() as usize) else {
                    return;
                };
                let Some(entry) = history.get(index) else {
                    return;
                };
                (index, entry.clone())
            };
            // Replay the chosen game into the session for review.
            let mut session = app.session.borrow_mut();
            session.new_game();
            if let Some(fen) = &entry.start_fen
                && session.import_fen(fen).is_err()
            {
                return;
            }
            let mut replayed = true;
            for san in &entry.moves {
                if session.play_san_move(san).is_err() {
                    replayed = false;
                    break;
                }
            }
            session.set_recorded_clock(entry.clock.clone());
            drop(session);
            if !replayed {
                // Do not leave a half-played game behind: reviewing it would
                // grade a prefix of the real game.
                app.session.borrow_mut().new_game();
                app.history_index.set(None);
                app.review.borrow_mut().reset();
                app.review_view.clear();
                app.refresh();
                app.status
                    .set_text(&format!("could not replay {}", entry.label()));
                return;
            }
            app.history_index.set(Some(index));
            // Show the saved review at once; only reset when there is none, so
            // a reviewed game does not need the engine run again.
            let saved = entry.review.clone().unwrap_or_default();
            let has_review = !saved.is_empty();
            let white_moves_first = app
                .session
                .borrow()
                .position_at(0)
                .map(|position| position.white_to_move())
                .unwrap_or(true);
            *app.review.borrow_mut() = saved;
            app.refresh();
            if has_review {
                let review = app.review.borrow().clone();
                app.review_view.show(&review, white_moves_first);
                app.status
                    .set_text(&format!("loaded {} with its saved review", entry.label()));
            } else {
                app.review_view.clear();
                app.status.set_text(&format!("loaded {}", entry.label()));
            }
        });
    }

    let analyse_button = gtk::Button::with_label("Analyse position");
    panel.append(&analyse_button);

    // Reviews the whole game: every move is graded after one engine sweep.
    let review_button = gtk::Button::with_label("Review game");
    review_button.add_css_class("primary");
    panel.append(&review_button);
    panel.append(&review_view.container);
    {
        let app = app.clone();
        let review_slot = app.review.clone();
        let moves = app.moves.clone();
        let status = app.status.clone();
        let review_view = review_view.clone();
        review_button.connect_clicked(move |button| {
            let Some(settings) = app.settings_for_role(EngineRole::Analysis) else {
                status.set_text("configure a default analysis engine on the Engines page first");
                return;
            };
            let command = settings.command;
            if command.trim().is_empty() {
                status.set_text("configure an engine command on the Engines page first");
                return;
            }
            let chess960 = app.session.borrow().is_chess960();
            let mut options = settings.options;
            options.set("UCI_Chess960", if chess960 { "true" } else { "false" });
            // A review starts from the beginning of the game, so the whole move
            // list can be marked, not just what is left from the current ply.
            let (history, start_fen) = {
                let session = app.session.borrow();
                (
                    session
                        .history()
                        .iter()
                        .map(|record| record.san.clone())
                        .collect::<Vec<_>>(),
                    session.start_fen(),
                )
            };
            if history.is_empty() {
                status.set_text("play or load a game first");
                return;
            }
            let line =
                match crate::application::reviewer::line_from_san(start_fen.as_deref(), &history) {
                    Ok(line) => line,
                    Err(error) => {
                        status.set_text(&format!("review: {error}"));
                        return;
                    }
                };

            button.set_sensitive(false);
            review_view.set_status("reviewing…");
            status.set_text("reviewing the game…");

            let (sender, receiver) = std::sync::mpsc::channel();
            let depth = settings.depth;
            std::thread::spawn(move || {
                let result = crate::application::reviewer::review_line(
                    &command,
                    depth,
                    options,
                    &line,
                    |progress| {
                        let _ = sender.send(progress);
                    },
                );
                if let Err(error) = result {
                    let _ = sender.send(crate::application::reviewer::Progress::Failed(format!(
                        "{error}"
                    )));
                }
            });

            let review_slot = review_slot.clone();
            let moves = moves.clone();
            let status = status.clone();
            let review_view = review_view.clone();
            let button = button.clone();
            let updating = app.updating.clone();
            let session = app.session.clone();
            let board = app.board.clone();
            let game_history = app.history.clone();
            let game_history_store = app.history_store.clone();
            let history_index = app.history_index.clone();
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(60), move || {
                match receiver.try_recv() {
                    Ok(crate::application::reviewer::Progress::Evaluated { done, total }) => {
                        if total > 0 {
                            review_view
                                .set_status(&format!("evaluated {done} of {total} positions"));
                        }
                        gtk::glib::ControlFlow::Continue
                    }
                    Ok(crate::application::reviewer::Progress::Done(review)) => {
                        button.set_sensitive(true);
                        // Re-mark the move list with the new grades.
                        let (history, inspected, white_moves_first) = {
                            let session = session.borrow();
                            (
                                session
                                    .history()
                                    .iter()
                                    .map(|record| record.san.clone())
                                    .collect::<Vec<_>>(),
                                session.inspected_index(),
                                session
                                    .position_at(0)
                                    .map(|position| position.white_to_move())
                                    .unwrap_or(true),
                            )
                        };
                        *review_slot.borrow_mut() = *review;
                        let review = review_slot.borrow().clone();
                        review_view.show(&review, white_moves_first);
                        updating.set(true);
                        rebuild_move_list(&moves, &history, inspected, &review);
                        updating.set(false);
                        // The board draws the grade of the inspected move.
                        board.queue_draw();
                        // Keep the review with the game, so reopening it from
                        // the history does not need another engine run.
                        let saved = save_review(
                            &game_history_store,
                            &game_history,
                            &session.borrow(),
                            history_index.get(),
                            &review,
                        );
                        if saved {
                            status.set_text("review complete — saved with the game");
                        } else {
                            status.set_text("review complete");
                        }
                        gtk::glib::ControlFlow::Break
                    }
                    Ok(crate::application::reviewer::Progress::Failed(message)) => {
                        button.set_sensitive(true);
                        review_view.set_status(&format!("review failed: {message}"));
                        status.set_text(&format!("review failed: {message}"));
                        gtk::glib::ControlFlow::Break
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        button.set_sensitive(true);
                        review_view.set_status("review stopped");
                        gtk::glib::ControlFlow::Break
                    }
                }
            });
        });
    }

    let output = gtk::Label::new(Some(""));
    output.set_xalign(0.0);
    output.set_wrap(true);
    output.set_selectable(true);
    output.add_css_class("monospace");
    panel.append(&output);

    {
        let app = app.clone();
        let session = app.session.clone();
        let engine = app.engine.clone();
        let status = app.status.clone();
        analyse_button.connect_clicked(move |_| {
            let chess960 = session.borrow().is_chess960();
            if let Err(error) = app.ensure_engine(EngineRole::Analysis, chess960) {
                status.set_text(&format!("engine: {error}"));
                return;
            }
            let position = session.borrow().inspected_position().clone();
            let fen = position.fen();
            {
                let mut slot = engine.borrow_mut();
                let Some(session_engine) = slot.as_mut() else {
                    status.set_text("start an engine first");
                    return;
                };
                if let Err(error) = session_engine.request_analysis(&position, 12) {
                    status.set_text(&format!("analysis: {error}"));
                    return;
                }
            }

            let engine = engine.clone();
            let session = session.clone();
            let output = output.clone();
            let status = status.clone();
            let mut analysis = crate::application::analysis::Analysis::default();
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
                let finished = {
                    let slot = engine.borrow();
                    match slot.as_ref() {
                        Some(engine) => engine.poll_analysis(&mut analysis),
                        None => true,
                    }
                };
                let current = session.borrow().inspected_position().fen();
                if crate::application::analysis::ensure_bound(&fen, &current).is_err() {
                    output.set_text("");
                    return gtk::glib::ControlFlow::Break;
                }
                if let Some(best) = analysis.best() {
                    let score = crate::application::analysis::format_score(best.score);
                    output.set_text(&format!(
                        "depth {}  {score}\n{}",
                        analysis.depth,
                        best.moves.join(" ")
                    ));
                }
                if finished {
                    if analysis.is_empty() {
                        status.set_text("analysis produced no lines");
                    }
                    gtk::glib::ControlFlow::Break
                } else {
                    gtk::glib::ControlFlow::Continue
                }
            });
        });
    }

    // Import and export live here, not on the main surface.
    panel.append(&gtk::Separator::new(Orientation::Horizontal));
    let file_row = gtk::Box::new(Orientation::Horizontal, 6);
    let open_button = gtk::Button::with_label("Open PGN");
    let save_button = gtk::Button::with_label("Save PGN");
    file_row.append(&open_button);
    file_row.append(&save_button);
    panel.append(&file_row);
    wire_files(app, &open_button, &save_button);

    panel
}

/// The Engines screen: a preset list on the left, settings on the right.
#[derive(Clone)]
struct EngineScreen {
    list: gtk::Box,
    detail: gtk::Box,
}

fn build_engines_screen(app: &Rc<App>) -> gtk::Box {
    let root = gtk::Box::new(Orientation::Horizontal, 20);
    root.set_hexpand(true);
    root.set_vexpand(true);
    root.set_margin_top(24);
    root.set_margin_bottom(24);
    root.set_margin_start(24);
    root.set_margin_end(24);

    let left = gtk::Box::new(Orientation::Vertical, 10);
    left.add_css_class("panel-card");
    left.set_width_request(340);
    left.append(&section_label("ENGINE PRESETS"));

    let note = gtk::Label::new(Some(
        "Click a preset to edit it; purpose and defaults are set on the right.",
    ));
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.add_css_class("dim-label");
    left.append(&note);

    let list = gtk::Box::new(Orientation::Vertical, 6);
    let list_scroll = ScrolledWindow::builder()
        .child(&list)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    left.append(&list_scroll);

    let add = gtk::Button::with_label("+ Add engine");
    add.add_css_class("primary");
    left.append(&add);

    let right = gtk::Box::new(Orientation::Vertical, 10);
    right.add_css_class("panel-card");
    right.set_hexpand(true);
    let detail = gtk::Box::new(Orientation::Vertical, 10);
    let detail_scroll = ScrolledWindow::builder()
        .child(&detail)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    right.append(&detail_scroll);

    root.append(&left);
    root.append(&right);

    let screen = Rc::new(EngineScreen { list, detail });
    {
        let app = app.clone();
        let screen = screen.clone();
        add.connect_clicked(move |_| {
            app.add_preset();
            schedule_engine_refresh(&app, &screen);
        });
    }
    rebuild_engine_screen(app, &screen);
    root
}

fn rebuild_engine_screen(app: &Rc<App>, screen: &Rc<EngineScreen>) {
    rebuild_preset_list(app, screen);
    rebuild_preset_detail(app, screen);
}

/// Rebuilds the Engines screen after the current GTK event has finished.
///
/// Preset cards and the delete button destroy themselves when the screen is
/// rebuilt. Doing that inside their own signal handler can tear down a focused
/// widget or its Wayland input state mid-event; deferring to an idle callback
/// keeps the widget hierarchy stable until the event is complete.
fn schedule_engine_refresh(app: &Rc<App>, screen: &Rc<EngineScreen>) {
    let app = app.clone();
    let screen = screen.clone();
    gtk::glib::idle_add_local_once(move || rebuild_engine_screen(&app, &screen));
}

/// Reads the selected engine's advertised options in the background.
///
/// The probe runs off the GTK thread and only rebuilds the options table once
/// the result is ready, so selecting an engine never freezes the window.
fn probe_engine_options(app: &Rc<App>, screen: &Rc<EngineScreen>) {
    let command = app.engine_command.borrow().trim().to_owned();
    if command.is_empty() {
        return;
    }
    let probe_command = command.clone();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| -> Result<crate::application::engine_options::OptionSet, String> {
            let mut parts = probe_command.split_whitespace();
            let binary = parts.next().ok_or("empty command")?;
            let args: Vec<&str> = parts.collect();
            let mut session = EngineSession::launch(binary, &args, Protocol::Uci)
                .map_err(|error| error.to_string())?;
            let available = session.read_options();
            let _ = session.shutdown();
            Ok(available)
        })();
        let _ = sender.send(result);
    });

    let app = app.clone();
    let screen = screen.clone();
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(80), move || match receiver
        .try_recv()
    {
        Ok(Ok(available)) => {
            if app.engine_command.borrow().trim() == command {
                *app.engine_available.borrow_mut() = Some((command.clone(), available));
                schedule_engine_refresh(&app, &screen);
            }
            gtk::glib::ControlFlow::Break
        }
        Ok(Err(error)) => {
            app.status.set_text(&format!("engine options: {error}"));
            gtk::glib::ControlFlow::Break
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            app.status.set_text("engine options: reader stopped");
            gtk::glib::ControlFlow::Break
        }
    });
}

fn rebuild_preset_list(app: &Rc<App>, screen: &Rc<EngineScreen>) {
    while let Some(child) = screen.list.first_child() {
        screen.list.remove(&child);
    }
    let presets = app.engine_presets.borrow().clone();
    let selected = app.selected_preset.get();
    let defaults = app.engine_defaults.get();
    if presets.is_empty() {
        let empty = gtk::Label::new(Some("No engine presets yet. Add one to get started."));
        empty.set_xalign(0.0);
        empty.set_wrap(true);
        empty.add_css_class("dim-label");
        screen.list.append(&empty);
        return;
    }

    for (index, preset) in presets.iter().enumerate() {
        let card = gtk::Button::new();
        card.add_css_class("preset-card");
        if index == selected {
            card.add_css_class("preset-active");
        }
        card.set_tooltip_text(Some("Open this preset in the editor"));

        let content = gtk::Box::new(Orientation::Vertical, 4);
        let name = gtk::Label::new(Some(&preset.name));
        name.set_xalign(0.0);
        name.add_css_class("title-3");

        let command_text = if preset.settings.command.trim().is_empty() {
            "No command configured".to_owned()
        } else {
            preset.settings.command.clone()
        };
        let command = gtk::Label::new(Some(&command_text));
        command.set_xalign(0.0);
        command.set_ellipsize(gtk::pango::EllipsizeMode::End);
        command.set_max_width_chars(40);
        command.add_css_class("monospace");
        command.add_css_class("dim-label");

        let role = gtk::Label::new(Some(&preset.purpose.label().to_uppercase()));
        role.add_css_class("chip");

        let default_for_analysis = defaults.analysis == Some(index);
        let default_for_opponent = defaults.opponent == Some(index);
        let default_covers_role = (default_for_analysis
            && (default_for_opponent || preset.purpose == EnginePurpose::Analysis))
            || (default_for_opponent && preset.purpose == EnginePurpose::Opponent);
        let default_text = if default_covers_role {
            "DEFAULT"
        } else if default_for_analysis {
            "ANALYSIS DEFAULT"
        } else if default_for_opponent {
            "OPPONENT DEFAULT"
        } else {
            "Click to edit"
        };
        let status = gtk::Label::new(Some(default_text));
        status.set_xalign(0.0);
        if default_for_analysis || default_for_opponent {
            status.add_css_class("chip");
            status.add_css_class("chip-accent");
        } else {
            status.add_css_class("dim-label");
            status.add_css_class("preset-hint");
        }
        let depth = gtk::Label::new(Some(&format!("depth {}", preset.settings.depth)));
        depth.add_css_class("monospace");
        depth.add_css_class("dim-label");
        depth.add_css_class("preset-depth");
        let spacer = gtk::Box::new(Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        let footer = gtk::Box::new(Orientation::Horizontal, 6);
        footer.append(&role);
        footer.append(&status);
        footer.append(&spacer);
        footer.append(&depth);

        content.append(&name);
        content.append(&command);
        content.append(&footer);
        card.set_child(Some(&content));

        let app = app.clone();
        let screen_for_click = screen.clone();
        card.connect_clicked(move |_| {
            app.apply_preset(index);
            schedule_engine_refresh(&app, &screen_for_click);
            probe_engine_options(&app, &screen_for_click);
        });
        screen.list.append(&card);
    }
}

fn rebuild_preset_detail(app: &Rc<App>, screen: &Rc<EngineScreen>) {
    while let Some(child) = screen.detail.first_child() {
        screen.detail.remove(&child);
    }
    let presets = app.engine_presets.borrow().clone();
    let index = app.selected_preset.get();
    let Some(preset) = presets.get(index).cloned() else {
        let empty = gtk::Label::new(Some(
            "Add an engine preset, or select one on the left, to configure it here.",
        ));
        empty.set_xalign(0.0);
        empty.set_wrap(true);
        empty.add_css_class("dim-label");
        screen.detail.append(&empty);
        return;
    };

    // Name, default marker, and delete.
    let header = gtk::Box::new(Orientation::Horizontal, 8);
    let name_entry = gtk::Entry::new();
    name_entry.add_css_class("preset-name");
    name_entry.set_text(&preset.name);
    name_entry.set_hexpand(true);
    header.append(&name_entry);
    let delete = gtk::Button::with_label("Delete");
    header.append(&delete);
    screen.detail.append(&header);

    {
        let app = app.clone();
        name_entry.connect_changed(move |entry| {
            let mut presets = app.engine_presets.borrow_mut();
            if let Some(preset) = presets.get_mut(index) {
                preset.name = entry.text().to_string();
            }
            drop(presets);
            app.save_presets();
        });
    }
    {
        let app = app.clone();
        let screen = screen.clone();
        name_entry.connect_activate(move |_| schedule_engine_refresh(&app, &screen));
    }
    {
        let app = app.clone();
        let screen = screen.clone();
        delete.connect_clicked(move |_| {
            app.remove_preset(index);
            schedule_engine_refresh(&app, &screen);
        });
    }

    // Command.
    screen.detail.append(&section_label("COMMAND"));
    let command_entry = gtk::Entry::new();
    command_entry.set_text(&preset.settings.command);
    command_entry.add_css_class("monospace");
    screen.detail.append(&command_entry);
    {
        let app = app.clone();
        command_entry.connect_changed(move |entry| {
            *app.engine_command.borrow_mut() = entry.text().to_string();
            app.save_engine_settings();
        });
    }
    {
        let app = app.clone();
        let screen = screen.clone();
        command_entry.connect_activate(move |_| {
            schedule_engine_refresh(&app, &screen);
            probe_engine_options(&app, &screen);
        });
    }

    // Purpose.
    screen.detail.append(&section_label("PURPOSE"));
    let purpose_row = gtk::Box::new(Orientation::Horizontal, 6);
    purpose_row.add_css_class("segmented");
    let purpose_analysis = gtk::ToggleButton::with_label("Analysis");
    let purpose_opponent = gtk::ToggleButton::with_label("Opponent");
    let purpose_both = gtk::ToggleButton::with_label("Both");
    for button in [&purpose_analysis, &purpose_opponent, &purpose_both] {
        button.add_css_class("segment");
        button.set_hexpand(true);
    }
    purpose_analysis.set_group(Some(&purpose_both));
    purpose_opponent.set_group(Some(&purpose_both));
    purpose_analysis.set_active(preset.purpose == EnginePurpose::Analysis);
    purpose_opponent.set_active(preset.purpose == EnginePurpose::Opponent);
    purpose_both.set_active(preset.purpose == EnginePurpose::Both);
    for (button, purpose) in [
        (purpose_analysis, EnginePurpose::Analysis),
        (purpose_opponent, EnginePurpose::Opponent),
        (purpose_both, EnginePurpose::Both),
    ] {
        purpose_row.append(&button);
        let app = app.clone();
        let screen = screen.clone();
        button.connect_toggled(move |button| {
            if !button.is_active() {
                return;
            }
            app.set_preset_purpose(index, purpose);
            schedule_engine_refresh(&app, &screen);
        });
    }
    screen.detail.append(&purpose_row);

    // Defaults for each role.
    screen.detail.append(&section_label("DEFAULTS"));
    let defaults = app.engine_defaults.get();
    let defaults_row = gtk::Box::new(Orientation::Horizontal, 6);
    let analysis_default = gtk::Button::with_label(if defaults.analysis == Some(index) {
        "Analysis default ✓"
    } else {
        "Set analysis default"
    });
    analysis_default.set_sensitive(
        preset.purpose.includes(EngineRole::Analysis) && defaults.analysis != Some(index),
    );
    if !preset.purpose.includes(EngineRole::Analysis) {
        analysis_default.set_tooltip_text(Some("Enable the Analysis purpose first"));
    }
    let opponent_default = gtk::Button::with_label(if defaults.opponent == Some(index) {
        "Opponent default ✓"
    } else {
        "Set opponent default"
    });
    opponent_default.set_sensitive(
        preset.purpose.includes(EngineRole::Opponent) && defaults.opponent != Some(index),
    );
    if !preset.purpose.includes(EngineRole::Opponent) {
        opponent_default.set_tooltip_text(Some("Enable the Opponent purpose first"));
    }
    defaults_row.append(&analysis_default);
    defaults_row.append(&opponent_default);
    screen.detail.append(&defaults_row);
    for (button, role) in [
        (analysis_default, EngineRole::Analysis),
        (opponent_default, EngineRole::Opponent),
    ] {
        let app = app.clone();
        let screen = screen.clone();
        button.connect_clicked(move |_| {
            app.set_default_for(role);
            schedule_engine_refresh(&app, &screen);
        });
    }
    let default_name = |index: Option<usize>| {
        index
            .and_then(|index| presets.get(index))
            .map(|preset| preset.name.clone())
            .unwrap_or_else(|| "not set".to_owned())
    };
    let defaults_summary = gtk::Label::new(Some(&format!(
        "Analysis: {}   ·   Opponent: {}",
        default_name(defaults.analysis),
        default_name(defaults.opponent)
    )));
    defaults_summary.set_xalign(0.0);
    defaults_summary.set_wrap(true);
    defaults_summary.add_css_class("dim-label");
    screen.detail.append(&defaults_summary);

    // Engine verification.
    let test_row = gtk::Box::new(Orientation::Horizontal, 8);
    let test = gtk::Button::with_label("Test handshake");
    let test_status = gtk::Label::new(None);
    test_status.set_xalign(0.0);
    test_status.set_hexpand(true);
    test_status.set_wrap(true);
    test_status.add_css_class("dim-label");
    test_row.append(&test);
    test_row.append(&test_status);
    screen.detail.append(&test_row);
    {
        let command_entry = command_entry.clone();
        let test_button = test.clone();
        let test_status = test_status.clone();
        test.connect_clicked(move |_| {
            let text = command_entry.text().to_string();
            let command = text.trim().to_owned();
            if command.is_empty() {
                test_status.set_text("Enter an engine command first.");
                return;
            }

            test_button.set_sensitive(false);
            test_status.remove_css_class("engine-test-ok");
            test_status.remove_css_class("engine-test-error");
            test_status.set_text("Testing handshake…");

            let (sender, receiver) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let result = (|| -> Result<Handshake, String> {
                    let mut parts = command.split_whitespace();
                    let binary = parts.next().ok_or("empty command")?;
                    let args: Vec<&str> = parts.collect();
                    let mut session = EngineSession::launch(binary, &args, Protocol::Uci)
                        .map_err(|error| error.to_string())?;
                    let handshake = session.handshake();
                    let _ = session.shutdown();
                    Ok(handshake)
                })();
                let _ = sender.send(result);
            });

            let test_button = test_button.clone();
            let test_status = test_status.clone();
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(80), move || {
                match receiver.try_recv() {
                    Ok(Ok(handshake)) => {
                        test_button.set_sensitive(true);
                        if handshake.complete {
                            test_status.add_css_class("engine-test-ok");
                            let name = handshake.name.as_deref().unwrap_or("engine");
                            test_status.set_text(&format!(
                                "OK — {name} ({} options)",
                                handshake.options.options().len()
                            ));
                        } else {
                            test_status.add_css_class("engine-test-error");
                            let name = handshake.name.as_deref().unwrap_or("the engine");
                            test_status.set_text(&format!("{name} did not send uciok"));
                        }
                        gtk::glib::ControlFlow::Break
                    }
                    Ok(Err(error)) => {
                        test_button.set_sensitive(true);
                        test_status.add_css_class("engine-test-error");
                        test_status.set_text(&format!("Failed: {error}"));
                        gtk::glib::ControlFlow::Break
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => gtk::glib::ControlFlow::Continue,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        test_button.set_sensitive(true);
                        test_status.add_css_class("engine-test-error");
                        test_status.set_text("Test stopped unexpectedly.");
                        gtk::glib::ControlFlow::Break
                    }
                }
            });
        });
    }

    // Search depth.
    let depth_row = gtk::Box::new(Orientation::Horizontal, 8);
    depth_row.append(&section_label("DEPTH"));
    let depth_spin = gtk::SpinButton::with_range(1.0, 40.0, 1.0);
    depth_spin.set_value(preset.settings.depth as f64);
    depth_spin.set_hexpand(false);
    depth_row.append(&depth_spin);
    screen.detail.append(&depth_row);
    {
        let app = app.clone();
        depth_spin.connect_value_changed(move |spin| {
            let value = spin.value() as u32;
            app.depth.set(value);
            if let Some(engine) = app.engine.borrow_mut().as_mut() {
                engine.set_depth(value);
            }
            app.save_engine_settings();
        });
    }

    // Options are discovered in the background when the preset is selected.
    screen.detail.append(&section_label("OPTIONS"));
    let options_box = gtk::Box::new(Orientation::Vertical, 4);
    screen.detail.append(&options_box);
    let options_hint = gtk::Label::new(Some(
        "Select this engine to read its advertised UCI options.",
    ));
    options_hint.set_xalign(0.0);
    options_hint.set_wrap(true);
    options_hint.add_css_class("dim-label");

    let available = app.engine_available.borrow().clone();
    let command = app.engine_command.borrow().clone();
    if let Some((cached_command, set)) = available
        && cached_command == command
    {
        build_option_rows(app, &options_box, &set);
    } else {
        screen.detail.append(&options_hint);
    }

    let note = gtk::Label::new(Some(
        "Games use the opponent default; analysis uses the analysis default. Both start automatically when needed.",
    ));
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.add_css_class("dim-label");
    screen.detail.append(&note);
}

/// The move strip: navigation and the move list, always in the same place.
fn build_move_strip(app: &Rc<App>) -> gtk::Box {
    let strip = gtk::Box::new(Orientation::Vertical, 6);
    strip.add_css_class("move-strip");
    strip.set_margin_start(20);
    strip.set_margin_end(20);
    strip.set_margin_bottom(16);
    strip.set_valign(gtk::Align::Start);

    let nav = gtk::Box::new(Orientation::Horizontal, 4);
    for (icon, tooltip, action) in [
        ("go-first-symbolic", "First move", 0u8),
        ("go-previous-symbolic", "Previous move", 1),
        ("go-next-symbolic", "Next move", 2),
        ("go-last-symbolic", "Last move", 3),
    ] {
        let button = gtk::Button::from_icon_name(icon);
        button.add_css_class("nav-control");
        button.set_tooltip_text(Some(tooltip));
        let session = app.session.clone();
        let board = app.board.clone();
        let moves = app.moves.clone();
        let updating = app.updating.clone();
        let review_view = app.review.clone();
        let clock_display = app.clock_display.clone();
        let flipped = app.flipped.clone();
        let time_control = app.time_control.clone();
        button.connect_clicked(move |_| {
            let result = {
                let mut session = session.borrow_mut();
                match action {
                    0 => session.to_start(),
                    1 => session.step_back(),
                    2 => session.step_forward(),
                    _ => session.to_end(),
                }
            };
            if result.is_ok() {
                let (history, inspected) = {
                    let session = session.borrow();
                    (
                        session
                            .history()
                            .iter()
                            .map(|record| record.san.clone())
                            .collect::<Vec<_>>(),
                        session.inspected_index(),
                    )
                };
                let review = review_view.borrow().clone();
                updating.set(true);
                rebuild_move_list(&moves, &history, inspected, &review);
                updating.set(false);
                clock_display.update(&session.borrow(), flipped.get(), time_control.get());
                board.queue_draw();
            }
        });
        nav.append(&button);
    }

    let revert = gtk::Button::with_label("Revert");
    {
        let session = app.session.clone();
        let status = app.status.clone();
        let board = app.board.clone();
        revert.connect_clicked(move |_| match session.borrow_mut().revert_variation() {
            Ok(()) => board.queue_draw(),
            Err(error) => status.set_text(&format!("{error}")),
        });
    }
    nav.append(&revert);

    let restart = gtk::Button::with_label("Restart");
    {
        let app = app.clone();
        restart.connect_clicked(move |_| {
            let was_tournament = app.run.borrow_mut().take().is_some();
            if was_tournament {
                app.session.borrow_mut().new_game();
            } else {
                app.session.borrow_mut().restart();
            }
            app.history_index.set(None);
            app.review.borrow_mut().reset();
            app.review_view.clear();
            app.refresh();
            if was_tournament {
                app.status.set_text("left the tournament — new game");
            } else {
                app.status.set_text("game restarted");
            }
        });
    }
    nav.append(&restart);

    let new_game = gtk::Button::with_label("New");
    {
        let app = app.clone();
        new_game.connect_clicked(move |_| {
            app.run.borrow_mut().take();
            app.session.borrow_mut().new_game();
            app.history_index.set(None);
            app.review.borrow_mut().reset();
            app.review_view.clear();
            app.refresh();
            app.status.set_text("new game");
        });
    }
    nav.append(&new_game);

    nav.append(&app.edit);

    strip.append(&nav);

    let scroll = ScrolledWindow::builder()
        .child(&app.moves)
        .min_content_height(56)
        .max_content_height(120)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .build();
    strip.append(&scroll);

    strip.append(&app.entry);
    strip.append(&app.status);
    strip
}

/// Rebuilds the move list, guarding against selection re-entry.
///
/// Each row shows the move and, once the game has been reviewed, the grade of
/// that move: `??` for a blunder, `?` for a mistake, `?!` for an inaccuracy, and
/// a star for the engine's choice.
fn rebuild_move_list(
    moves: &ListBox,
    history: &[String],
    inspected: Option<usize>,
    review: &crate::application::review::Review,
) {
    while let Some(child) = moves.first_child() {
        moves.remove(&child);
    }
    let start = gtk::Label::new(Some("Start"));
    start.set_xalign(0.0);
    moves.append(&start);
    for (index, san) in history.iter().enumerate() {
        let number = index / 2 + 1;
        let base = if index % 2 == 0 {
            format!("{number}. {san}")
        } else {
            format!("{number}... {san}")
        };
        // Ply 1 is the first move, so the row index is one behind it.
        let label = match review.quality(index + 1) {
            Some(quality) => format!("{base}  {}", quality.symbol()),
            None => base,
        };
        let row = gtk::Label::new(Some(&label));
        row.set_xalign(0.0);
        if let Some(quality) = review.quality(index + 1) {
            row.set_tooltip_text(Some(quality.name()));
        }
        moves.append(&row);
    }
    let selected = inspected.unwrap_or(history.len());
    if let Some(row) = moves.row_at_index(selected as i32)
        && moves.selected_row().as_ref() != Some(&row)
    {
        moves.select_row(Some(&row));
    }
}

/// Board clicks: select, move, or edit.
fn wire_board(app: &Rc<App>) {
    // The board draws from session state on every redraw.
    {
        let session = app.session.clone();
        let selected = app.selected.clone();
        let review = app.review.clone();
        let flipped = app.flipped.clone();
        app.board.set_draw_func(move |_, cr, width, height| {
            let selected = *selected.borrow();
            let review = review.borrow().clone();
            let session = session.borrow();
            // The grade of the move that led to the shown position sits in the
            // corner of its destination square.
            let badge = crate::application::review::badge_for(&session, &review);
            board::draw_board(cr, width, height, &session, selected, badge, flipped.get());
        });
    }

    let click = gtk::GestureClick::new();
    let handler = app.clone();
    click.connect_pressed(move |_, _, x, y| {
        let app = &handler;
        let width = app.board.width() as f64;
        let height = app.board.height() as f64;
        let size = width.min(height);
        if size <= 0.0 {
            return;
        }
        let cell = size / 8.0;
        let file = (x / cell).floor() as i64;
        let rank = (y / cell).floor() as i64;
        if !(0..8).contains(&file) || !(0..8).contains(&rank) {
            return;
        }
        let index = if app.flipped.get() {
            ((7 - rank) * 8 + (7 - file)) as usize
        } else {
            (rank * 8 + file) as usize
        };

        // Edit mode cycles the square through pieces.
        let editing = app.edit.is_active();
        if editing {
            let current = app.session.borrow().accepted_position().squares()[index];
            let next = cycle_piece(current);
            match app.session.borrow_mut().edit_square(index, next) {
                Ok(()) => app.board.queue_draw(),
                Err(error) => app.status.set_text(&format!("{error}")),
            }
            return;
        }

        let from = {
            let mut selected = app.selected.borrow_mut();
            match *selected {
                None => {
                    *selected = Some(index);
                    drop(selected);
                    app.board.queue_draw();
                    return;
                }
                Some(from) => {
                    *selected = None;
                    from
                }
            }
        };

        let promotion = app.session.borrow().is_promotion(from, index);
        let suffix = if promotion {
            match ask_promotion(&app.window) {
                Some(piece) => piece,
                None => return,
            }
        } else {
            ""
        };

        let text = square_name(from) + &square_name(index) + suffix;
        app.play(&text);
    });
    app.board.add_controller(click);
}

/// Typed moves.
fn wire_entry(app: &Rc<App>) {
    let handler = app.clone();
    app.entry.connect_activate(move |entry| {
        let text = entry.text().to_string();
        handler.play(&text);
    });
}

/// Keyboard navigation.
fn wire_keys(app: &Rc<App>) {
    let keys = gtk::EventControllerKey::new();
    let handler = app.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        let app = &handler;
        let result = {
            let mut session = app.session.borrow_mut();
            match key {
                gtk::gdk::Key::Left => session.step_back(),
                gtk::gdk::Key::Right => session.step_forward(),
                gtk::gdk::Key::Home => session.to_start(),
                gtk::gdk::Key::End => session.to_end(),
                _ => return gtk::glib::Propagation::Proceed,
            }
        };
        if result.is_ok() {
            app.refresh();
        }
        gtk::glib::Propagation::Stop
    });
    app.window.add_controller(keys);
}

/// Clicking a move jumps to that ply.
fn wire_move_list(app: &Rc<App>) {
    let handler = app.clone();
    app.moves.connect_row_selected(move |_, row| {
        let app = &handler;
        if app.updating.get() {
            return;
        }
        let Some(row) = row else { return };
        let ply = row.index() as usize;
        let changed = app.session.borrow_mut().inspect_ply(ply).is_ok();
        if changed {
            app.refresh();
        }
    });
}

/// Tournament controls: create, run, cancel.
/// The widgets the tournament tab wires together.
struct TournamentWidgets<'a> {
    entry: &'a gtk::Entry,
    create: &'a gtk::Button,
    run_button: &'a gtk::Button,
    cancel: &'a gtk::Button,
    players: &'a gtk::Box,
    label: &'a gtk::Label,
}

fn wire_tournament(app: &Rc<App>, widgets: TournamentWidgets<'_>) {
    let TournamentWidgets {
        entry,
        create,
        run_button,
        cancel,
        players,
        label,
    } = widgets;
    // Creating a tournament builds one human/computer switch per participant.
    {
        let app = app.clone();
        let entry = entry.clone();
        let label = label.clone();
        let run_button = run_button.clone();
        let players = players.clone();
        create.connect_clicked(move |_| {
            let participants: Vec<String> = entry
                .text()
                .split(',')
                .map(|name| name.trim().to_owned())
                .filter(|name| !name.is_empty())
                .collect();
            let tournament = match crate::application::tournament::Tournament::new(
                "Tournament",
                participants,
                crate::application::tournament::Format::RoundRobin,
            ) {
                Ok(tournament) => tournament,
                Err(error) => {
                    app.status.set_text(&format!("{error}"));
                    return;
                }
            };

            let schedule = tournament.schedule();
            let mut lines = vec![format!("{} games scheduled", schedule.len())];
            for pairing in schedule.iter().take(8) {
                lines.push(format!(
                    "{}: {} - {}",
                    pairing.round, pairing.white, pairing.black
                ));
            }
            label.set_text(&lines.join("\n"));

            // The engine is optional: an all-human tournament needs none.
            let engine = app.engine_command.borrow().clone();
            let settings = crate::application::tournament_runner::GameSettings {
                white: engine.clone(),
                black: engine,
                depth: app.depth.get(),
                options: app.engine_options.borrow().clone(),
                ..crate::application::tournament_runner::GameSettings::default()
            };
            let run = crate::application::tournament_run::TournamentRun::new(tournament, settings);

            // Rebuild the participant switches.
            while let Some(child) = players.first_child() {
                players.remove(&child);
            }
            for (name, _) in run.participants() {
                let row = gtk::Box::new(Orientation::Horizontal, 6);
                let name_label = gtk::Label::new(Some(&name));
                name_label.set_xalign(0.0);
                name_label.set_hexpand(true);
                row.append(&name_label);

                let switch = gtk::Switch::new();
                switch.set_active(false);
                switch.set_tooltip_text(Some("Off: computer. On: human."));
                {
                    let app = app.clone();
                    let name = name.clone();
                    switch.connect_state_set(move |_, human| {
                        if let Some(run) = app.run.borrow_mut().as_mut() {
                            run.set_human(&name, human);
                        }
                        gtk::glib::Propagation::Proceed
                    });
                }
                row.append(&switch);

                let kind = gtk::Label::new(Some("computer"));
                kind.add_css_class("dim-label");
                {
                    let kind = kind.clone();
                    switch.connect_state_set(move |_, human| {
                        kind.set_text(if human { "human" } else { "computer" });
                        gtk::glib::Propagation::Proceed
                    });
                }
                row.append(&kind);

                players.append(&row);
            }

            *app.run.borrow_mut() = Some(run);
            app.status
                .set_text("tournament created — set players, then press Run");
            run_button.set_sensitive(true);
        });
    }

    {
        let app = app.clone();
        let label = label.clone();
        let run_button = run_button.clone();
        let players = players.clone();
        cancel.connect_clicked(move |_| {
            app.run.borrow_mut().take();
            label.set_text("");
            while let Some(child) = players.first_child() {
                players.remove(&child);
            }
            run_button.set_sensitive(false);
            app.session.borrow_mut().new_game();
            app.history_index.set(None);
            app.review.borrow_mut().reset();
            app.review_view.clear();
            app.refresh();
            app.status.set_text("tournament cancelled");
        });
    }

    {
        let app = app.clone();
        let run_button = run_button.clone();
        let run_button_for_handler = run_button.clone();
        run_button.connect_clicked(move |_| {
            let run_button = run_button_for_handler.clone();
            let started = {
                let mut slot = app.run.borrow_mut();
                let Some(run) = slot.as_mut() else {
                    app.status.set_text("create a tournament first");
                    return;
                };
                // Depth and options are read now, so changes made on the
                // Engines page after Create still apply.
                let engine = app.engine_command.borrow().clone();
                let mut settings = run.settings().clone();
                settings.white = engine.clone();
                settings.black = engine;
                settings.depth = app.depth.get();
                settings.options = app.engine_options.borrow().clone();
                run.set_settings(settings);
                run.start_next()
            };
            let position = match started {
                Ok(Some(position)) => position,
                Ok(None) => {
                    app.status.set_text("tournament complete");
                    run_button.set_sensitive(false);
                    return;
                }
                Err(error) => {
                    app.status.set_text(&format!("{error}"));
                    return;
                }
            };

            app.session.borrow_mut().start_external_game(position);
            app.board.queue_draw();

            let (name, awaiting) = {
                let slot = app.run.borrow();
                let Some(run) = slot.as_ref() else {
                    return;
                };
                let name = run
                    .current_pairing()
                    .map(|pairing| format!("{} - {}", pairing.white, pairing.black))
                    .unwrap_or_default();
                (name, run.awaiting_human())
            };

            if awaiting {
                app.status.set_text(&format!("{name} — make your move"));
                return;
            }

            app.status.set_text(&format!("playing {name}"));
            run_button.set_sensitive(false);
            advance_run(
                &app.run,
                RunView {
                    session: &app.session,
                    board: &app.board,
                    moves: &app.moves,
                    updating: &app.updating,
                    status: &app.status,
                    run_button: &run_button,
                    results: &app.results,
                    games_list: &app.games_list,
                    history: &app.history,
                    history_store: &app.history_store,
                    history_index: &app.history_index,
                    clock_display: &app.clock_display,
                    flipped: &app.flipped,
                    time_control: &app.time_control,
                },
            );
        });
    }
}

/// Open and save PGN.
fn wire_files(app: &Rc<App>, open: &gtk::Button, save: &gtk::Button) {
    {
        let app = app.clone();
        open.connect_clicked(move |_| {
            let dialog = gtk::FileDialog::builder().title("Open PGN").build();
            let window = app.window.clone();
            let app = app.clone();
            dialog.open(Some(&window), gtk::gio::Cancellable::NONE, move |result| {
                let Ok(file) = result else { return };
                let Some(path) = file.path() else { return };
                match std::fs::read_to_string(&path) {
                    Ok(text) => match crate::adapters::pgn::parse_pgn(&text) {
                        Ok(games) => {
                            let count = games.len();
                            if let Err(error) = app.session.borrow_mut().load_game(&games[0]) {
                                app.status.set_text(&format!("{error}"));
                            } else {
                                app.history_index.set(None);
                                app.review.borrow_mut().reset();
                                app.review_view.clear();
                                app.refresh();
                                if count > 1 {
                                    app.status.set_text(&format!(
                                        "loaded {count} games; showing the first"
                                    ));
                                }
                            }
                        }
                        Err(error) => app.status.set_text(&format!("{error}")),
                    },
                    Err(error) => app.status.set_text(&format!("read failed: {error}")),
                }
            });
        });
    }

    {
        let app = app.clone();
        save.connect_clicked(move |_| {
            let dialog = gtk::FileDialog::builder()
                .title("Save PGN")
                .initial_name("game.pgn")
                .build();
            let window = app.window.clone();
            let app = app.clone();
            dialog.save(Some(&window), gtk::gio::Cancellable::NONE, move |result| {
                let Ok(file) = result else { return };
                let Some(path) = file.path() else { return };
                let text = crate::adapters::pgn::write_pgn(&[app.session.borrow().to_game()]);
                match std::fs::write(&path, text) {
                    Ok(()) => app.status.set_text(&format!("saved {}", path.display())),
                    Err(error) => app.status.set_text(&format!("write failed: {error}")),
                }
            });
        });
    }
}

/// Plays engine moves until a human must move or the game ends.
/// The widgets a running tournament updates.
struct RunView<'a> {
    session: &'a Shared,
    board: &'a DrawingArea,
    moves: &'a ListBox,
    updating: &'a Rc<std::cell::Cell<bool>>,
    status: &'a gtk::Label,
    run_button: &'a gtk::Button,
    results: &'a gtk::Label,
    games_list: &'a ListBox,
    history: &'a Rc<RefCell<crate::application::history::GameHistory>>,
    history_store: &'a Rc<RefCell<crate::adapters::history_store::HistoryStore>>,
    history_index: &'a Rc<std::cell::Cell<Option<usize>>>,
    clock_display: &'a ClockView,
    flipped: &'a Rc<std::cell::Cell<bool>>,
    time_control: &'a Rc<std::cell::Cell<TimeControl>>,
}

fn advance_run(run: &RunSlot, view: RunView<'_>) {
    let RunView {
        session,
        board,
        moves,
        updating,
        status,
        run_button,
        results,
        games_list,
        history,
        history_store,
        history_index,
        clock_display,
        flipped,
        time_control,
    } = view;
    let taken = run.borrow_mut().take();
    let Some(mut current) = taken else {
        return;
    };

    if current.awaiting_human() {
        *run.borrow_mut() = Some(current);
        return;
    }

    // The worker streams every position so the board follows the game live.
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // Report the starting position before the first engine call, so the
        // board is correct even if the engine is slow to answer.
        let _ = sender.send(Streamed::Position(
            Box::new(current.position().cloned()),
            current.history().to_vec(),
        ));
        let outcome = loop {
            match current.play_engine_move() {
                Ok(crate::application::tournament_run::Outcome::AwaitingEngine) => {
                    // Report the position reached before asking for the next
                    // move, so the board is never a move behind.
                    let _ = sender.send(Streamed::Position(
                        Box::new(current.position().cloned()),
                        current.history().to_vec(),
                    ));
                    continue;
                }
                Ok(outcome) => break Ok(outcome),
                Err(error) => break Err(error),
            }
        };
        let _ = sender.send(Streamed::Position(
            Box::new(current.position().cloned()),
            current.history().to_vec(),
        ));
        let _ = sender.send(Streamed::Done(Box::new(current), outcome));
    });

    let run = run.clone();
    let session = session.clone();
    let board = board.clone();
    let moves = moves.clone();
    let updating = updating.clone();
    let status = status.clone();
    let run_button = run_button.clone();
    let results = results.clone();
    let games_list = games_list.clone();
    let history = history.clone();
    let history_store = history_store.clone();
    let history_index = history_index.clone();
    let clock_display = clock_display.clone();
    let flipped = flipped.clone();
    let time_control = time_control.clone();
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(80), move || {
        loop {
            match receiver.try_recv() {
                Ok(Streamed::Position(position, history)) => {
                    if let Some(position) = *position {
                        let mut session = session.borrow_mut();
                        session.show_external_position(position.clone());
                        session.replace_external_history(&history, position);
                    }
                    clock_display.update(&session.borrow(), flipped.get(), time_control.get());
                    // The move list is a widget, so it must be rebuilt here;
                    // redrawing the board alone leaves it empty.
                    let empty = crate::application::review::Review::new();
                    updating.set(true);
                    rebuild_move_list(&moves, &history, None, &empty);
                    updating.set(false);
                    board.queue_draw();
                    // Show progress so a stalled game is visible immediately.
                    status.set_text(&format!("playing — {} move(s)", history.len()));
                }
                Ok(Streamed::Done(current, outcome)) => {
                    let mut current = *current;
                    let remaining = current
                        .tournament()
                        .schedule()
                        .iter()
                        .filter(|pairing| !current.progress().is_completed(pairing))
                        .count();
                    match outcome {
                        Ok(crate::application::tournament_run::Outcome::Finished(result)) => {
                            if remaining == 0 {
                                status.set_text(&format!(
                                    "game over: {result:?} — tournament complete"
                                ));
                                run_button.set_sensitive(false);
                            } else {
                                status.set_text(&format!(
                                    "game over: {result:?} — {remaining} game(s) remaining, press Run"
                                ));
                                run_button.set_sensitive(true);
                            }
                            // Only a game that just finished is new history. A
                            // pause for a human move or an engine failure must
                            // not re-record the previous result.
                            if let Some(game) = current.completed_games().last() {
                                let entry = current.history_entry(game);
                                let mut history = history.borrow_mut();
                                if history.entries().last() != Some(&entry) {
                                    let _ = history.record(entry);
                                    let _ = history_store.borrow_mut().save(&history);
                                }
                                if let Some(index) = history.len().checked_sub(1) {
                                    history_index.set(Some(index));
                                }
                                rebuild_games_list(&games_list, &history, &updating);
                            }
                        }
                        Ok(crate::application::tournament_run::Outcome::AwaitingHuman) => {
                            status.set_text("your move");
                            run_button.set_sensitive(true);
                        }
                        Ok(crate::application::tournament_run::Outcome::AwaitingEngine) => {
                            run_button.set_sensitive(true);
                        }
                        Err(error) => {
                            let moves_played = current.history().len();
                            // Drop the dead game so the pairing stays unplayed
                            // and pressing Run starts it again.
                            current.discard_current();
                            status.set_text(&format!(
                                "game stopped after {moves_played} move(s): {error} — press Run to retry"
                            ));
                            run_button.set_sensitive(true);
                        }
                    }
                    // Show the standings and every finished game, so the
                    // results are visible after the tournament ends.
                    results.set_text(&format_results(&current));
                    *run.borrow_mut() = Some(current);
                    return gtk::glib::ControlFlow::Break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    return gtk::glib::ControlFlow::Continue;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    status.set_text("engine stopped unexpectedly");
                    return gtk::glib::ControlFlow::Break;
                }
            }
        }
    });
}

/// Messages streamed from a tournament game worker.
enum Streamed {
    /// A position reached during play, with the move list so far.
    Position(Box<Option<crate::domain::Position>>, Vec<String>),
    /// The game ended; the run is handed back.
    Done(
        Box<crate::application::tournament_run::TournamentRun>,
        Result<crate::application::tournament_run::Outcome, crate::Error>,
    ),
}

/// Mirrors the run's current game into the session.
fn sync_run(run: &RunSlot, session: &Shared) {
    let slot = run.borrow();
    let Some(run) = slot.as_ref() else {
        return;
    };
    sync_run_state(session, run);
}

/// Mirrors a run's position and move list into the session.
fn sync_run_state(session: &Shared, run: &crate::application::tournament_run::TournamentRun) {
    let Some(position) = run.position().cloned() else {
        return;
    };
    let history = run.history().to_vec();
    let mut session = session.borrow_mut();
    session.show_external_position(position.clone());
    session.replace_external_history(&history, position);
}

/// Builds one row per curated option the engine actually advertises.
///
/// Only options the engine reports are shown, so the page adapts to the engine
/// instead of assuming a particular one.
fn build_option_rows(
    app: &Rc<App>,
    container: &gtk::Box,
    available: &crate::application::engine_options::OptionSet,
) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }

    for (name, description) in crate::application::engine_options::CURATED {
        let Some(option) = available.get(name) else {
            continue;
        };

        let row = gtk::Box::new(Orientation::Horizontal, 6);
        let label = gtk::Label::new(Some(name));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        label.set_tooltip_text(Some(description));
        row.append(&label);

        use crate::application::engine_options::OptionKind;
        match &option.kind {
            OptionKind::Spin { default, min, max } => {
                // A saved value wins over the engine default; a value from a
                // different engine is clamped into this engine's range.
                let value = app
                    .engine_options
                    .borrow()
                    .get(name)
                    .and_then(|value| value.parse::<i64>().ok())
                    .unwrap_or(*default)
                    .clamp(*min, *max);
                let spin = gtk::SpinButton::with_range(*min as f64, *max as f64, 1.0);
                spin.set_value(value as f64);
                // Record the starting value: a control the user never touches
                // still has a value, and it must reach the engine.
                app.engine_options
                    .borrow_mut()
                    .set(name, &value.to_string());
                let app = app.clone();
                let name = name.to_string();
                spin.connect_value_changed(move |spin| {
                    app.engine_options
                        .borrow_mut()
                        .set(&name, &(spin.value() as i64).to_string());
                    app.save_engine_settings();
                });
                row.append(&spin);
            }
            OptionKind::Check { default } => {
                let active = app
                    .engine_options
                    .borrow()
                    .get(name)
                    .map(|value| value == "true")
                    .unwrap_or(*default);
                let switch = gtk::Switch::new();
                switch.set_active(active);
                app.engine_options
                    .borrow_mut()
                    .set(name, if active { "true" } else { "false" });
                let app = app.clone();
                let name = name.to_string();
                switch.connect_state_set(move |_, active| {
                    app.engine_options
                        .borrow_mut()
                        .set(&name, if active { "true" } else { "false" });
                    app.save_engine_settings();
                    gtk::glib::Propagation::Proceed
                });
                row.append(&switch);
            }
            OptionKind::String => {
                let entry = gtk::Entry::new();
                entry.set_placeholder_text(Some(description));
                if let Some(value) = app.engine_options.borrow().get(name) {
                    entry.set_text(value);
                }
                let app = app.clone();
                let name = name.to_string();
                entry.connect_changed(move |entry| {
                    app.engine_options.borrow_mut().set(&name, &entry.text());
                    app.save_engine_settings();
                });
                row.append(&entry);
            }
            OptionKind::Button => {
                let button = gtk::Button::with_label("Apply");
                row.append(&button);
            }
        }

        container.append(&row);
    }

    if container.first_child().is_none() {
        let none = gtk::Label::new(Some("This engine reports no configurable options."));
        none.set_xalign(0.0);
        none.set_wrap(true);
        none.add_css_class("dim-label");
        container.append(&none);
    }
}

/// Formats the standings and every finished game for the results panel.
fn format_results(run: &crate::application::tournament_run::TournamentRun) -> String {
    let mut lines = Vec::new();

    lines.push("Standings".to_owned());
    for standing in run.standings() {
        lines.push(format!(
            "  {}  {:.1}  ({}+{}={})",
            standing.participant, standing.points, standing.wins, standing.draws, standing.losses
        ));
    }

    let games = run.completed_games();
    if !games.is_empty() {
        lines.push(String::new());
        lines.push("Games".to_owned());
        for game in games {
            lines.push(format!(
                "  {} - {}: {} ({} moves)",
                game.pairing.white,
                game.pairing.black,
                describe_result(game.result),
                game.moves.len()
            ));
        }
    }

    lines.join("\n")
}

/// Human-readable tournament result.
fn describe_result(result: crate::application::tournament::GameResult) -> &'static str {
    use crate::application::tournament::GameResult;
    match result {
        GameResult::WhiteWin => "1-0",
        GameResult::BlackWin => "0-1",
        GameResult::Draw => "1/2-1/2",
    }
}

/// Saves a finished review with the game it belongs to.
///
/// Only stored games are updated, and only while the game on screen is still the
/// one the entry describes; a game extended with new moves leaves the entry
/// untouched.
fn save_review(
    store: &Rc<RefCell<crate::adapters::history_store::HistoryStore>>,
    history: &Rc<RefCell<crate::application::history::GameHistory>>,
    session: &Session,
    index: Option<usize>,
    review: &crate::application::review::Review,
) -> bool {
    let Some(index) = index else { return false };
    let moves: Vec<String> = session
        .history()
        .iter()
        .map(|record| record.san.clone())
        .collect();
    let start_fen = session.start_fen();
    let mut history = history.borrow_mut();
    if history.attach_review(index, &moves, start_fen.as_deref(), review.clone()) {
        return store.borrow_mut().save(&history).is_ok();
    }
    false
}

/// Rebuilds the list of finished tournament games.
///
/// Every completed game appears, so any of them can be chosen for review.
fn rebuild_games_list(
    list: &ListBox,
    history: &crate::application::history::GameHistory,
    updating: &std::cell::Cell<bool>,
) {
    // Adding the first row of an empty ListBox selects it, firing
    // `row_selected` and replaying that game into the session. Silence the
    // selection handler while the list is rebuilt.
    let previous = updating.replace(true);
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    // Newest first: the game just played is the one most likely wanted.
    if history.is_empty() {
        let empty = gtk::Label::new(Some(
            "No saved games yet.\nFinished games appear here for review.",
        ));
        empty.set_wrap(true);
        empty.set_xalign(0.0);
        empty.set_margin_top(12);
        empty.set_margin_bottom(12);
        empty.add_css_class("dim-label");
        list.append(&empty);
    }
    for entry in history.newest_first() {
        let row = gtk::Label::new(Some(&entry.label()));
        row.set_xalign(0.0);
        list.append(&row);
    }
    list.unselect_all();
    updating.set(previous);
}

#[cfg(test)]
mod tests {
    use super::{CAPTURE_GROUP_GAP, CAPTURE_ICON, capture_runs, capture_width, save_review};
    use std::cell::RefCell;
    use std::rc::Rc;

    use crate::adapters::history_store::HistoryStore;
    use crate::application::Session;
    use crate::application::history::{GameHistory, HistoryEntry};
    use crate::application::review::Review;

    #[test]
    fn captured_runs_group_identical_pieces() {
        assert!(capture_runs(&[]).is_empty());
        assert_eq!(
            capture_runs(&['p', 'p', 'p', 'q', 'q', 'r']),
            vec![('p', 3), ('q', 2), ('r', 1)]
        );
    }

    #[test]
    fn stacked_groups_save_space() {
        assert_eq!(capture_width(&['p']), CAPTURE_ICON);
        // Five pawns: one full icon plus four half-width steps.
        assert_eq!(capture_width(&['p'; 5]), CAPTURE_ICON * 3);
        // Different pieces start a new group after a gap.
        assert_eq!(
            capture_width(&['p', 'q']),
            CAPTURE_ICON * 2 + CAPTURE_GROUP_GAP.ceil() as i32
        );
    }

    #[test]
    fn a_chess960_review_is_saved_after_fen_normalization() {
        let shredder = "rqnnkbbr/pppppppp/8/8/8/8/PPPPPPPP/RQNNKBBR w HAha - 0 1";
        let mut history = GameHistory::new();
        history
            .record(HistoryEntry {
                source: "Local game".to_owned(),
                white: "White".to_owned(),
                black: "Black".to_owned(),
                result: "*".to_owned(),
                moves: vec!["e4".to_owned()],
                start_fen: Some(shredder.to_owned()),
                clock: None,
                review: None,
            })
            .expect("record");
        let history = Rc::new(RefCell::new(history));
        let store = Rc::new(RefCell::new(HistoryStore::open_in_memory().expect("store")));

        // Reloading the game normalizes this start FEN to X-FEN, so the saved
        // review must be matched by position rather than by exact string.
        let mut session = Session::default();
        session.import_fen(shredder).expect("import");
        session.play_san_move("e4").expect("replay");
        assert!(save_review(
            &store,
            &history,
            &session,
            Some(0),
            &Review::default()
        ));
        assert!(history.borrow().get(0).expect("game").review.is_some());
        assert!(
            store
                .borrow()
                .load()
                .expect("load")
                .get(0)
                .expect("game")
                .review
                .is_some()
        );
    }
}
