//! GTK4 presentation: widgets project application state and submit intent.

pub mod pieces;

use std::cell::RefCell;
use std::rc::Rc;

use gtk4 as gtk;

use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, DrawingArea, ListBox, Orientation, ScrolledWindow};

use crate::adapters::engines::Protocol;
use crate::application::Session;
use crate::application::engine_session::EngineSession;
use crate::domain::Position;

const APP_ID: &str = "local.forgejo.igor.RsBoard";

type Shared = Rc<RefCell<Session>>;
type EngineSlot = Rc<RefCell<Option<EngineSession>>>;

/// Messages streamed from a tournament game worker.
enum Streamed {
    Position(Position),
    Finished(
        crate::application::tournament::Pairing,
        Result<crate::application::tournament::GameResult, crate::Error>,
    ),
}

pub fn run() -> gtk::glib::ExitCode {
    // A unique application id lets GTK route a second launch to the running
    // instance instead of starting another process.
    let app = Application::builder()
        .application_id(APP_ID)
        .flags(gtk::gio::ApplicationFlags::empty())
        .build();
    app.connect_activate(build_ui);
    app.run()
}

fn build_ui(app: &Application) {
    let session: Shared = Rc::new(RefCell::new(Session::default()));

    let board = DrawingArea::builder()
        .content_width(480)
        .content_height(480)
        .hexpand(true)
        .vexpand(true)
        .build();

    let status = gtk::Label::new(Some(&session.borrow().status_text()));
    status.set_xalign(0.0);
    status.set_selectable(true);

    let clock_label = gtk::Label::new(Some(""));
    clock_label.set_xalign(0.0);
    clock_label.add_css_class("monospace");

    let moves = ListBox::new();
    moves.set_selection_mode(gtk::SelectionMode::Single);

    let entry = gtk::Entry::builder()
        .placeholder_text("Move (e2e4 or Nf3)")
        .build();

    let engine_slot: EngineSlot = Rc::new(RefCell::new(None));

    // Guards against re-entrancy: rebuilding the move list selects a row,
    // which emits `row-selected`, which would refresh and rebuild again.
    let updating = Rc::new(std::cell::Cell::new(false));

    let refresh = {
        let session = session.clone();
        let board = board.clone();
        let status = status.clone();
        let moves = moves.clone();
        let updating = updating.clone();
        Rc::new(move || {
            // Snapshot state, then release the borrow before touching widgets.
            let (status_text, history, inspected) = {
                let session = session.borrow();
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
            status.set_text(&status_text);
            updating.set(true);
            rebuild_move_list(&moves, &history, inspected);
            updating.set(false);
            board.queue_draw();
        })
    };

    // After a human move, ask the engine to reply.
    let ask_engine = {
        let session = session.clone();
        let engine_slot = engine_slot.clone();
        let refresh = refresh.clone();
        let status = status.clone();
        Rc::new(move || {
            let mut slot = engine_slot.borrow_mut();
            let Some(engine) = slot.as_mut() else {
                return;
            };
            let position = session.borrow().accepted_position().clone();
            if let Err(error) = engine.request_move(&position) {
                status.set_text(&format!("engine: {error}"));
                return;
            }
            let engine_slot = engine_slot.clone();
            let session = session.clone();
            let refresh = refresh.clone();
            let status = status.clone();
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
                let result = {
                    let slot = engine_slot.borrow();
                    slot.as_ref().and_then(|engine| engine.poll_move())
                };
                match result {
                    Some(Ok(mv)) => {
                        // The engine's move is applied only if it is legal.
                        // A rejected move leaves the accepted game untouched.
                        let applied = session.borrow_mut().play_coordinate_move(&mv);
                        match applied {
                            Ok(()) => refresh(),
                            Err(error) => {
                                status.set_text(&format!("engine move {mv} rejected: {error}"))
                            }
                        }
                        gtk::glib::ControlFlow::Break
                    }
                    Some(Err(error)) => {
                        // A failed or rejecting engine is no longer active.
                        engine_slot.borrow_mut().take();
                        status.set_text(&format!("engine stopped: {error}"));
                        gtk::glib::ControlFlow::Break
                    }
                    None => gtk::glib::ControlFlow::Continue,
                }
            });
        })
    };

    // Interactive tournament game: set when a human is playing a round.
    let interactive: Rc<RefCell<Option<crate::application::tournament_runner::InteractiveGame>>> =
        Rc::new(RefCell::new(None));

    {
        let session = session.clone();
        let refresh = refresh.clone();
        let status = status.clone();
        let ask_engine = ask_engine.clone();
        let interactive = interactive.clone();
        entry.connect_activate(move |entry| {
            let text = entry.text().to_string();

            // A human tournament move goes to the tournament game, not the
            // session's own game.
            if interactive.borrow().is_some() {
                let result = {
                    let mut game = interactive.borrow_mut();
                    let game = game.as_mut().expect("checked");
                    game.play_human_move(&text)
                };
                match result {
                    Ok(()) => {
                        entry.set_text("");
                        let (position, history) = {
                            let game = interactive.borrow();
                            let game = game.as_ref().expect("game");
                            (game.position().clone(), game.history().to_vec())
                        };
                        sync_external_game(&session, position, &history);
                        refresh();
                        status.set_text("your move played — engine thinking");
                        play_engine_reply(&interactive, &session, &refresh, &status);
                    }
                    Err(error) => status.set_text(&format!("{error}")),
                }
                return;
            }

            let result = {
                let mut session = session.borrow_mut();
                // While inspecting history, a move starts a variation.
                if session.variant().is_some() {
                    session.play_variant_move(&text)
                } else if session.inspected_index().is_some() {
                    session.play_variation_move(&text)
                } else {
                    session
                        .play_coordinate_move(&text)
                        .or_else(|_| session.play_san_move(&text))
                }
            };
            match result {
                Ok(()) => {
                    entry.set_text("");
                    refresh();
                    ask_engine();
                }
                Err(error) => status.set_text(&format!("{error}")),
            }
        });
    }

    {
        let session = session.clone();
        let refresh = refresh.clone();
        let updating = updating.clone();
        moves.connect_row_selected(move |_, row| {
            // Ignore selections made by our own list rebuild.
            if updating.get() {
                return;
            }
            let Some(row) = row else { return };
            let ply = row.index() as usize;
            // Release the borrow before refreshing: refresh rebuilds the list
            // and re-selects a row, which re-enters this handler.
            let changed = session.borrow_mut().inspect_ply(ply).is_ok();
            if changed {
                refresh();
            }
        });
    }

    // Shared selection state: the click handler sets it, the draw func reads it.
    let selected: Rc<RefCell<Option<usize>>> = Rc::new(RefCell::new(None));

    {
        let session = session.clone();
        let selected = selected.clone();
        board.set_draw_func(move |_, cr, width, height| {
            let selected = *selected.borrow();
            draw_board(cr, width, height, &session.borrow(), selected);
        });
    }

    // Variant selector: only variants with complete rules are listed.
    let variant_names: Vec<&str> = crate::domain::variants::PROFILES
        .iter()
        .map(|profile| profile.name)
        .collect();
    let variant_dropdown = gtk::DropDown::from_strings(&variant_names);
    variant_dropdown.set_selected(0);

    let nav = gtk::Box::new(Orientation::Horizontal, 4);
    for (label, action) in [("|<", 0u8), ("<", 1), (">", 2), (">|", 3)] {
        let button = gtk::Button::with_label(label);
        let session = session.clone();
        let refresh = refresh.clone();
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
                refresh();
            }
        });
        nav.append(&button);
    }

    let revert_button = gtk::Button::with_label("Revert");
    {
        let session = session.clone();
        let refresh = refresh.clone();
        let status = status.clone();
        revert_button.connect_clicked(move |_| {
            let result = session.borrow_mut().revert_variation();
            match result {
                Ok(()) => refresh(),
                Err(error) => status.set_text(&format!("{error}")),
            }
        });
    }
    nav.append(&revert_button);

    let restart_button = gtk::Button::with_label("Restart");
    {
        let session = session.clone();
        let refresh = refresh.clone();
        let status = status.clone();
        let variant_dropdown = variant_dropdown.clone();
        let interactive = interactive.clone();
        restart_button.connect_clicked(move |_| {
            // Leaving a tournament game: drop it and return to a normal game.
            // Restarting into the tournament's start position would strand the
            // board on a game that no longer exists.
            let was_tournament = match interactive.borrow_mut().take() {
                Some(mut game) => {
                    game.shutdown();
                    true
                }
                None => false,
            };
            if was_tournament {
                session.borrow_mut().new_game();
                status.set_text("left the tournament — new game");
            } else {
                session.borrow_mut().restart();
                status.set_text("game restarted");
            }
            sync_variant_dropdown(&variant_dropdown, &session.borrow());
            refresh();
        });
    }
    nav.append(&restart_button);

    let new_button = gtk::Button::with_label("New");
    {
        let session = session.clone();
        let refresh = refresh.clone();
        let status = status.clone();
        let variant_dropdown = variant_dropdown.clone();
        let interactive = interactive.clone();
        new_button.connect_clicked(move |_| {
            // Leaving a tournament game: drop it so normal play resumes.
            if let Some(mut game) = interactive.borrow_mut().take() {
                game.shutdown();
            }
            session.borrow_mut().new_game();
            sync_variant_dropdown(&variant_dropdown, &session.borrow());
            refresh();
            status.set_text("new game");
        });
    }
    nav.append(&new_button);

    let move_scroll = ScrolledWindow::builder()
        .child(&moves)
        .vexpand(true)
        .min_content_height(120)
        .build();

    let file_bar = gtk::Box::new(Orientation::Horizontal, 4);
    let open_button = gtk::Button::with_label("Open PGN");
    let save_button = gtk::Button::with_label("Save PGN");
    let edit_button = gtk::ToggleButton::with_label("Edit");
    file_bar.append(&open_button);
    file_bar.append(&save_button);
    file_bar.append(&edit_button);

    let engine_bar = gtk::Box::new(Orientation::Horizontal, 4);
    let engine_entry = gtk::Entry::builder()
        .placeholder_text("Engine command")
        .hexpand(true)
        .build();
    let engine_button = gtk::Button::with_label("Start UCI");
    engine_bar.append(&engine_entry);
    engine_bar.append(&engine_button);

    {
        let engine_slot = engine_slot.clone();
        let status = status.clone();
        let engine_entry = engine_entry.clone();
        engine_button.connect_clicked(move |_| {
            let program = engine_entry.text().to_string();
            if program.trim().is_empty() {
                status.set_text("enter an engine command");
                return;
            }
            let mut parts = program.split_whitespace();
            let Some(binary) = parts.next() else { return };
            let args: Vec<&str> = parts.collect();
            match EngineSession::launch(binary, &args, Protocol::Uci) {
                Ok(engine) => {
                    *engine_slot.borrow_mut() = Some(engine);
                    status.set_text(&format!("engine started: {binary}"));
                }
                Err(error) => status.set_text(&format!("engine: {error}")),
            }
        });
    }

    let clock_bar = gtk::Box::new(Orientation::Horizontal, 4);
    let clock_button = gtk::Button::with_label("Start 5+0");
    clock_bar.append(&clock_button);

    // Analysis panel: score, depth, and the principal variation.
    let analysis_label = gtk::Label::new(Some(""));
    analysis_label.set_xalign(0.0);
    analysis_label.set_wrap(true);
    analysis_label.set_selectable(true);
    analysis_label.add_css_class("monospace");

    let analysis_bar = gtk::Box::new(Orientation::Horizontal, 4);
    let analyse_button = gtk::Button::with_label("Analyse");
    analysis_bar.append(&analyse_button);

    // Annotation controls for the inspected ply.
    let annotation_bar = gtk::Box::new(Orientation::Horizontal, 4);
    let comment_entry = gtk::Entry::builder()
        .placeholder_text("Comment")
        .hexpand(true)
        .build();
    let comment_button = gtk::Button::with_label("Set");
    annotation_bar.append(&comment_entry);
    annotation_bar.append(&comment_button);

    // Game selector for multi-game collections.
    let games_dropdown = gtk::DropDown::from_strings(&["(no collection)"]);
    games_dropdown.set_sensitive(false);

    // Tournament panel: create a round-robin from comma-separated names.
    let active_tournament: Rc<RefCell<Option<crate::application::tournament::Tournament>>> =
        Rc::new(RefCell::new(None));
    let tournament_progress: Rc<RefCell<crate::application::tournament::Progress>> =
        Rc::new(RefCell::new(crate::application::tournament::Progress::new()));
    let tournament_bar = gtk::Box::new(Orientation::Horizontal, 4);
    let tournament_entry = gtk::Entry::builder()
        .placeholder_text("Players: A, B, C")
        .hexpand(true)
        .build();
    let tournament_button = gtk::Button::with_label("Tournament");
    let run_tournament_button = gtk::Button::with_label("Run");
    run_tournament_button.set_sensitive(false);
    let human_toggle = gtk::ToggleButton::with_label("I play");
    human_toggle.set_tooltip_text(Some("Play one side yourself instead of engine vs engine"));
    let cancel_tournament_button = gtk::Button::with_label("Cancel");
    cancel_tournament_button
        .set_tooltip_text(Some("Leave the tournament and return to normal play"));
    tournament_bar.append(&tournament_entry);
    tournament_bar.append(&tournament_button);
    tournament_bar.append(&run_tournament_button);
    tournament_bar.append(&human_toggle);
    tournament_bar.append(&cancel_tournament_button);

    let tournament_label = gtk::Label::new(Some(""));
    tournament_label.set_xalign(0.0);
    tournament_label.set_wrap(true);
    tournament_label.set_selectable(true);
    tournament_label.add_css_class("monospace");

    let side = gtk::Box::new(Orientation::Vertical, 6);
    side.set_width_request(220);
    side.append(&file_bar);
    side.append(&engine_bar);
    side.append(&clock_bar);
    side.append(&analysis_bar);
    side.append(&analysis_label);
    side.append(&annotation_bar);
    side.append(&variant_dropdown);
    side.append(&games_dropdown);
    side.append(&tournament_bar);
    side.append(&tournament_label);
    side.append(&nav);
    side.append(&move_scroll);

    let main_row = gtk::Box::new(Orientation::Horizontal, 12);
    main_row.append(&board);
    main_row.append(&side);

    let content = gtk::Box::new(Orientation::Vertical, 8);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    content.append(&main_row);
    content.append(&status);
    content.append(&clock_label);
    content.append(&entry);

    let prefs_path = crate::adapters::preferences::default_path();
    let prefs = crate::adapters::preferences::Preferences::load(&prefs_path).unwrap_or_default();
    let width = prefs
        .get("window.width")
        .and_then(|value| value.parse::<i32>().ok())
        .unwrap_or(820);
    let height = prefs
        .get("window.height")
        .and_then(|value| value.parse::<i32>().ok())
        .unwrap_or(680);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("rs-board")
        .default_width(width)
        .default_height(height)
        .child(&content)
        .build();

    // Persist the window size when it closes.
    {
        let prefs_path = prefs_path.clone();
        window.connect_close_request(move |window| {
            let mut prefs =
                crate::adapters::preferences::Preferences::load(&prefs_path).unwrap_or_default();
            prefs.set("window.width", &window.default_width().to_string());
            prefs.set("window.height", &window.default_height().to_string());
            let _ = prefs.save(&prefs_path);
            gtk::glib::Propagation::Proceed
        });
    }

    // Shared collection state for multi-game PGN files.
    let collection: Rc<RefCell<Option<crate::application::collection::Collection>>> =
        Rc::new(RefCell::new(None));

    // Creating a tournament schedules it and shows the standings table.
    {
        let tournament_entry = tournament_entry.clone();
        let tournament_label = tournament_label.clone();
        let status = status.clone();
        let active_tournament = active_tournament.clone();
        let tournament_progress = tournament_progress.clone();
        let run_tournament_button = run_tournament_button.clone();
        tournament_button.connect_clicked(move |_| {
            let text = tournament_entry.text().to_string();
            let participants: Vec<String> = text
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
                    status.set_text(&format!("{error}"));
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
            if schedule.len() > 8 {
                lines.push(format!("... and {} more", schedule.len() - 8));
            }
            tournament_label.set_text(&lines.join("\n"));
            status.set_text("tournament created — press Run to play the first game");
            *active_tournament.borrow_mut() = Some(tournament);
            // A new tournament starts with no results.
            *tournament_progress.borrow_mut() = crate::application::tournament::Progress::new();
            run_tournament_button.set_sensitive(true);
        });
    }

    // Cancelling a tournament returns to normal play.
    {
        let interactive = interactive.clone();
        let active_tournament = active_tournament.clone();
        let tournament_progress = tournament_progress.clone();
        let tournament_label = tournament_label.clone();
        let status = status.clone();
        let session = session.clone();
        let refresh = refresh.clone();
        let variant_dropdown = variant_dropdown.clone();
        let run_tournament_button = run_tournament_button.clone();
        cancel_tournament_button.connect_clicked(move |_| {
            // Stop any game in progress and release its engines.
            if let Some(mut game) = interactive.borrow_mut().take() {
                game.shutdown();
            }
            *active_tournament.borrow_mut() = None;
            *tournament_progress.borrow_mut() = crate::application::tournament::Progress::new();
            tournament_label.set_text("");
            run_tournament_button.set_sensitive(false);

            // Return the board to a normal game.
            session.borrow_mut().new_game();
            sync_variant_dropdown(&variant_dropdown, &session.borrow());
            refresh();
            status.set_text("tournament cancelled");
        });
    }

    // Running the tournament plays the next unplayed game, one at a time.
    //
    // Progress is kept between clicks, so each press advances the tournament
    // by one game instead of restarting it.
    {
        let active_tournament = active_tournament.clone();
        let tournament_progress = tournament_progress.clone();
        let tournament_label = tournament_label.clone();
        let status = status.clone();
        let engine_entry = engine_entry.clone();
        let run_button = run_tournament_button.clone();
        let run_button_for_handler = run_button.clone();
        let session_for_run = session.clone();
        let refresh_for_run = refresh.clone();
        let interactive = interactive.clone();
        let human_toggle = human_toggle.clone();
        run_button.connect_clicked(move |_| {
            let run_button = run_button_for_handler.clone();
            let Some(tournament) = active_tournament.borrow().clone() else {
                status.set_text("create a tournament first");
                return;
            };
            let engine = engine_entry.text().to_string();
            if engine.trim().is_empty() {
                status.set_text("enter an engine command first");
                return;
            }

            let schedule = tournament.schedule();
            let next = {
                let progress = tournament_progress.borrow();
                schedule
                    .iter()
                    .find(|pairing| !progress.is_completed(pairing))
                    .cloned()
            };
            let Some(pairing) = next else {
                status.set_text("tournament complete");
                run_button.set_sensitive(false);
                return;
            };

            // Each round starts from a different opening, so a deterministic
            // engine does not replay the same game every time. The index mixes
            // the game number with the pairing, so two tournaments do not
            // produce identical games in the same order.
            let game_index = tournament_progress.borrow().completed().len();
            let pairing_seed = pairing
                .white
                .bytes()
                .chain(pairing.black.bytes())
                .fold(0usize, |acc, byte| {
                    acc.wrapping_mul(31).wrapping_add(byte as usize)
                });
            let opening =
                crate::application::tournament_runner::opening_for(game_index + pairing_seed);

            // Human participation: the human takes white, the engine black.
            if human_toggle.is_active() {
                let settings = crate::application::tournament_runner::GameSettings {
                    white: engine.clone(),
                    black: engine.clone(),
                    protocol: Protocol::Uci,
                    depth: 4,
                    max_moves: 300,
                    // No opening for a human game: the human must make the
                    // first move, not watch the engine play it.
                    opening: Vec::new(),
                };
                let game = match crate::application::tournament_runner::InteractiveGame::new(
                    settings,
                    crate::application::tournament_runner::Player::Human,
                    crate::application::tournament_runner::Player::Engine(engine),
                ) {
                    Ok(game) => game,
                    Err(error) => {
                        status.set_text(&format!("{error}"));
                        return;
                    }
                };
                let position = game.position().clone();
                session_for_run.borrow_mut().start_external_game(position);
                refresh_for_run();
                *interactive.borrow_mut() = Some(game);
                status.set_text(&format!("your game vs {} — make your move", pairing.black));
                return;
            }

            let settings = crate::application::tournament_runner::GameSettings {
                white: engine.clone(),
                black: engine,
                protocol: Protocol::Uci,
                depth: 4,
                max_moves: 300,
                opening,
            };

            // Play one game on a worker thread so the window stays responsive.
            // Each position is streamed back so the board shows the game live.
            let (sender, receiver) = std::sync::mpsc::channel();
            let pairing_for_worker = pairing.clone();
            std::thread::spawn(move || {
                let result =
                    crate::application::tournament_runner::play_game_with(&settings, |position| {
                        let _ = sender.send(Streamed::Position(position.clone()));
                    });
                let _ = sender.send(Streamed::Finished(pairing_for_worker, result));
            });

            let tournament_label = tournament_label.clone();
            let status_for_timer = status.clone();
            let run_button_for_timer = run_button.clone();
            let tournament_progress = tournament_progress.clone();
            let tournament_for_timer = tournament.clone();
            let session_for_timer = session_for_run.clone();
            let refresh_for_timer = refresh_for_run.clone();
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
                // Show every position the game reached.
                loop {
                    match receiver.try_recv() {
                        Ok(Streamed::Position(position)) => {
                            session_for_timer
                                .borrow_mut()
                                .show_external_position(position);
                            refresh_for_timer();
                        }
                        Ok(Streamed::Finished(pairing, result)) => {
                            let mut progress = tournament_progress.borrow_mut();
                            let line = match result {
                                Ok(game_result) => {
                                    let _ = progress.record(pairing.clone(), game_result);
                                    format!(
                                        "{} - {}: {}",
                                        pairing.white,
                                        pairing.black,
                                        describe_result(game_result)
                                    )
                                }
                                Err(error) => format!(
                                    "{} - {}: failed ({error})",
                                    pairing.white, pairing.black
                                ),
                            };

                            let schedule = tournament_for_timer.schedule();
                            let remaining = schedule
                                .iter()
                                .filter(|pairing| !progress.is_completed(pairing))
                                .count();
                            let standings = progress.standings(&tournament_for_timer.participants);

                            let mut lines = vec![line];
                            lines.push(String::new());
                            lines.push("Standings:".to_owned());
                            for standing in &standings {
                                lines.push(format!(
                                    "  {}  {:.1}  ({}+{}={})",
                                    standing.participant,
                                    standing.points,
                                    standing.wins,
                                    standing.draws,
                                    standing.losses
                                ));
                            }
                            lines.push(String::new());
                            if remaining == 0 {
                                lines.push("Tournament complete.".to_owned());
                                run_button_for_timer.set_sensitive(false);
                                status_for_timer.set_text("tournament complete");
                            } else {
                                lines.push(format!(
                                    "{remaining} game(s) remaining. Press Run for the next."
                                ));
                                run_button_for_timer.set_sensitive(true);
                                status_for_timer.set_text("game finished");
                            }
                            tournament_label.set_text(&lines.join("\n"));
                            return gtk::glib::ControlFlow::Break;
                        }
                        Err(std::sync::mpsc::TryRecvError::Empty) => {
                            return gtk::glib::ControlFlow::Continue;
                        }
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                            run_button_for_timer.set_sensitive(true);
                            status_for_timer.set_text("game ended unexpectedly");
                            return gtk::glib::ControlFlow::Break;
                        }
                    }
                }
            });
            run_button.set_sensitive(false);
            status.set_text(&format!("playing {} - {}", pairing.white, pairing.black));
        });
    }

    // Selecting a variant starts a fresh game in it.
    {
        let session = session.clone();
        let refresh = refresh.clone();
        let status = status.clone();
        variant_dropdown.connect_selected_notify(move |dropdown| {
            let index = dropdown.selected() as usize;
            let Some(profile) = crate::domain::variants::PROFILES.get(index) else {
                return;
            };
            session.borrow_mut().new_variant_game(profile.variant);
            refresh();
            status.set_text(&format!("new {} game", profile.name));
        });
    }

    // Switching games in the dropdown loads that game into the session.
    {
        let session = session.clone();
        let refresh = refresh.clone();
        let status = status.clone();
        let collection = collection.clone();
        games_dropdown.connect_selected_notify(move |dropdown| {
            let index = dropdown.selected() as usize;
            let games = collection.borrow();
            let Some(collection) = games.as_ref() else {
                return;
            };
            let Some(game) = collection.get(index) else {
                return;
            };
            let mut session = session.borrow_mut();
            match session.load_game(game) {
                Ok(()) => {
                    drop(session);
                    refresh();
                    status.set_text(&format!("game {} of {}", index + 1, collection.len()));
                }
                Err(error) => status.set_text(&format!("{error}")),
            }
        });
    }

    // The click handler needs the window for the promotion dialog, so it is
    // wired after the window exists.
    {
        let session = session.clone();
        let refresh = refresh.clone();
        let status = status.clone();
        let board_for_click = board.clone();
        let ask_engine = ask_engine.clone();
        let window_for_click = window.clone();
        let selected = selected.clone();
        let edit_button = edit_button.clone();
        let interactive = interactive.clone();
        let click = gtk::GestureClick::new();
        click.connect_pressed(move |_, _, x, y| {
            let width = board_for_click.width() as f64;
            let height = board_for_click.height() as f64;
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
            let index = (rank * 8 + file) as usize;

            // In edit mode, clicking cycles the square through pieces.
            if edit_button.is_active() {
                let current = session.borrow().accepted_position().squares()[index];
                let next = cycle_piece(current);
                let result = session.borrow_mut().edit_square(index, next);
                match result {
                    Ok(()) => refresh(),
                    Err(error) => status.set_text(&format!("{error}")),
                }
                return;
            }

            let from = {
                let mut selected = selected.borrow_mut();
                match *selected {
                    None => {
                        *selected = Some(index);
                        drop(selected);
                        board_for_click.queue_draw();
                        return;
                    }
                    Some(from) => {
                        *selected = None;
                        from
                    }
                }
            };

            // A promotion needs a piece choice before the move is played.
            let promotion = session.borrow().is_promotion(from, index);
            let suffix = if promotion {
                match ask_promotion(&window_for_click) {
                    Some(piece) => piece,
                    None => return,
                }
            } else {
                ""
            };

            let text = square_name(from) + &square_name(index) + suffix;

            // A human tournament move goes to the tournament game.
            if interactive.borrow().is_some() {
                let result = {
                    let mut game = interactive.borrow_mut();
                    let game = game.as_mut().expect("checked");
                    game.play_human_move(&text)
                };
                match result {
                    Ok(()) => {
                        let (position, history) = {
                            let game = interactive.borrow();
                            let game = game.as_ref().expect("game");
                            (game.position().clone(), game.history().to_vec())
                        };
                        sync_external_game(&session, position, &history);
                        refresh();
                        status.set_text("your move played — engine thinking");
                        play_engine_reply(&interactive, &session, &refresh, &status);
                    }
                    Err(error) => status.set_text(&format!("{error}")),
                }
                return;
            }

            let result = {
                let mut session = session.borrow_mut();
                if session.variant().is_some() {
                    session.play_variant_move(&text)
                } else if session.inspected_index().is_some() {
                    session.play_variation_move(&text)
                } else {
                    session
                        .play_coordinate_move(&text)
                        .or_else(|_| session.play_san_move(&text))
                }
            };
            match result {
                Ok(()) => {
                    refresh();
                    ask_engine();
                }
                Err(error) => status.set_text(&format!("{error}")),
            }
        });
        board.add_controller(click);
    }

    // Keyboard navigation: arrows step through the game, Home/End jump.
    {
        let session = session.clone();
        let refresh = refresh.clone();
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, _| {
            let result = {
                let mut session = session.borrow_mut();
                match key {
                    gtk::gdk::Key::Left => session.step_back(),
                    gtk::gdk::Key::Right => session.step_forward(),
                    gtk::gdk::Key::Home => session.to_start(),
                    gtk::gdk::Key::End => session.to_end(),
                    _ => return gtk::glib::Propagation::Proceed,
                }
            };
            if result.is_ok() {
                refresh();
            }
            gtk::glib::Propagation::Stop
        });
        window.add_controller(keys);
    }

    // Clock: start a 5+0 game and tick it once per second.
    {
        let session_for_button = session.clone();
        let status_for_button = status.clone();
        clock_button.connect_clicked(move |_| {
            session_for_button.borrow_mut().start_clock(
                crate::application::clock::TimeControl::Incremental {
                    base: std::time::Duration::from_secs(300),
                    increment: std::time::Duration::ZERO,
                },
            );
            if let Some(clock) = session_for_button.borrow_mut().clock_mut() {
                clock.start();
            }
            status_for_button.set_text("clock started");
        });

        let session = session.clone();
        let clock_label = clock_label.clone();
        let status = status.clone();
        gtk::glib::timeout_add_local(std::time::Duration::from_secs(1), move || {
            let mut session = session.borrow_mut();
            if session.clock().is_none() {
                return gtk::glib::ControlFlow::Continue;
            }
            if !session.clock().is_some_and(|clock| clock.is_running()) {
                return gtk::glib::ControlFlow::Continue;
            }
            // A finished game has no side on the move; stop ticking.
            if session.is_game_over() {
                if let Some(clock) = session.clock_mut() {
                    clock.pause();
                }
                let outcome = session.outcome().unwrap_or_else(|| "*".to_owned());
                drop(session);
                status.set_text(&format!("game over: {outcome}"));
                return gtk::glib::ControlFlow::Continue;
            }
            let result = session
                .clock_mut()
                .expect("clock present")
                .tick(std::time::Duration::from_secs(1));
            let clock = session.clock().expect("clock present");
            let white = format_duration(clock.remaining(crate::application::clock::Side::White));
            let black = format_duration(clock.remaining(crate::application::clock::Side::Black));
            let turn = clock.turn();
            drop(session);
            clock_label.set_text(&format!("White {white}   Black {black}   ({turn:?})"));
            if let Err(error) = result {
                status.set_text(&format!("{error}"));
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    // Analysis: ask the engine about the inspected position.
    {
        let session = session.clone();
        let engine_slot = engine_slot.clone();
        let analysis_label = analysis_label.clone();
        let status = status.clone();
        analyse_button.connect_clicked(move |_| {
            let position = session.borrow().inspected_position().clone();
            let fen = position.fen();
            let mut slot = engine_slot.borrow_mut();
            let Some(engine) = slot.as_mut() else {
                status.set_text("start an engine first");
                return;
            };
            if let Err(error) = engine.request_analysis(&position, 12) {
                status.set_text(&format!("analysis: {error}"));
                return;
            }
            drop(slot);

            let engine_slot = engine_slot.clone();
            let analysis_label = analysis_label.clone();
            let status = status.clone();
            let session = session.clone();
            let mut analysis = crate::application::analysis::Analysis::default();
            gtk::glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
                let finished = {
                    let slot = engine_slot.borrow();
                    match slot.as_ref() {
                        Some(engine) => engine.poll_analysis(&mut analysis),
                        None => true,
                    }
                };
                // Analysis is only shown while the inspected position is the
                // one it was requested for.
                let current = session.borrow().inspected_position().fen();
                if crate::application::analysis::ensure_bound(&fen, &current).is_err() {
                    analysis_label.set_text("");
                    return gtk::glib::ControlFlow::Break;
                }
                if let Some(best) = analysis.best() {
                    let score = crate::application::analysis::format_score(best.score);
                    let pv = best.moves.join(" ");
                    analysis_label.set_text(&format!("depth {}  {score}\n{pv}", analysis.depth));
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

    // Annotation: attach a comment to the inspected ply.
    {
        let session = session.clone();
        let annotations: Rc<RefCell<crate::application::annotation::Annotations>> = Rc::new(
            RefCell::new(crate::application::annotation::Annotations::default()),
        );
        let comment_entry = comment_entry.clone();
        let status = status.clone();
        comment_button.connect_clicked(move |_| {
            let text = comment_entry.text().to_string();
            if text.trim().is_empty() {
                return;
            }
            let ply = session.borrow().inspected_index().unwrap_or(0);
            annotations.borrow_mut().set_comment(ply, &text);
            comment_entry.set_text("");
            status.set_text(&format!("comment set on ply {ply}"));
        });
    }

    {
        let session = session.clone();
        let refresh = refresh.clone();
        let status = status.clone();
        let window = window.clone();
        let games_dropdown = games_dropdown.clone();
        let collection = collection.clone();
        open_button.connect_clicked(move |_| {
            let dialog = gtk::FileDialog::builder().title("Open PGN").build();
            let session = session.clone();
            let refresh = refresh.clone();
            let status = status.clone();
            let games_dropdown = games_dropdown.clone();
            let collection = collection.clone();
            dialog.open(Some(&window), gtk::gio::Cancellable::NONE, move |result| {
                let Ok(file) = result else { return };
                let Some(path) = file.path() else { return };
                match std::fs::read_to_string(&path) {
                    Ok(text) => match crate::adapters::pgn::parse_pgn(&text) {
                        Ok(games) => {
                            let count = games.len();
                            let labels: Vec<String> = games
                                .iter()
                                .enumerate()
                                .map(|(index, game)| {
                                    let white = game.tag("White").unwrap_or("?");
                                    let black = game.tag("Black").unwrap_or("?");
                                    format!("{}. {white} - {black}", index + 1)
                                })
                                .collect();
                            let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                            games_dropdown.set_model(Some(&gtk::StringList::new(&label_refs)));
                            games_dropdown.set_sensitive(count > 1);
                            games_dropdown.set_selected(0);
                            *collection.borrow_mut() = Some(
                                crate::application::collection::Collection::new(games.clone()),
                            );

                            let mut session = session.borrow_mut();
                            if let Err(error) = session.load_game(&games[0]) {
                                status.set_text(&format!("{error}"));
                            } else {
                                drop(session);
                                refresh();
                                if count > 1 {
                                    status.set_text(&format!(
                                        "loaded {count} games; showing the first"
                                    ));
                                }
                            }
                        }
                        Err(error) => status.set_text(&format!("{error}")),
                    },
                    Err(error) => status.set_text(&format!("read failed: {error}")),
                }
            });
        });
    }

    {
        let session = session.clone();
        let status = status.clone();
        let window = window.clone();
        save_button.connect_clicked(move |_| {
            let dialog = gtk::FileDialog::builder()
                .title("Save PGN")
                .initial_name("game.pgn")
                .build();
            let session = session.clone();
            let status = status.clone();
            dialog.save(Some(&window), gtk::gio::Cancellable::NONE, move |result| {
                let Ok(file) = result else { return };
                let Some(path) = file.path() else { return };
                let text = crate::adapters::pgn::write_pgn(&[session.borrow().to_game()]);
                match std::fs::write(&path, text) {
                    Ok(()) => status.set_text(&format!("saved {}", path.display())),
                    Err(error) => status.set_text(&format!("write failed: {error}")),
                }
            });
        });
    }

    window.present();
}

fn rebuild_move_list(moves: &ListBox, history: &[String], inspected: Option<usize>) {
    while let Some(child) = moves.first_child() {
        moves.remove(&child);
    }
    let start = gtk::Label::new(Some("Start"));
    start.set_xalign(0.0);
    moves.append(&start);
    for (index, san) in history.iter().enumerate() {
        let number = index / 2 + 1;
        let label = if index % 2 == 0 {
            format!("{number}. {san}")
        } else {
            format!("{number}... {san}")
        };
        let row = gtk::Label::new(Some(&label));
        row.set_xalign(0.0);
        moves.append(&row);
    }
    let selected = inspected.unwrap_or(history.len());
    if let Some(row) = moves.row_at_index(selected as i32) {
        // Selecting a row emits `row-selected`, which refreshes the view and
        // rebuilds this list. Guard against that re-entry so the selection
        // update cannot recurse.
        if moves.selected_row().as_ref() != Some(&row) {
            moves.select_row(Some(&row));
        }
    }
}

fn square_name(index: usize) -> String {
    let file = (b'a' + (index % 8) as u8) as char;
    let rank = (b'8' - (index / 8) as u8) as char;
    format!("{file}{rank}")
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

/// Asks the engine side of an interactive game for its reply.
///
/// Runs on a worker thread so the window stays responsive, then shows the
/// resulting position.
fn play_engine_reply(
    interactive: &Rc<RefCell<Option<crate::application::tournament_runner::InteractiveGame>>>,
    session: &Shared,
    refresh: &Rc<impl Fn() + 'static>,
    status: &gtk::Label,
) {
    // The engine call blocks, so move the game into a worker and back.
    // Taking the game also acts as a lock: a second concurrent call finds
    // nothing and returns, so the engine never plays two moves at once.
    let taken = interactive.borrow_mut().take();
    let Some(mut game) = taken else {
        return;
    };

    // If the engine is not to move, put the game back untouched.
    if game.awaiting_human() {
        *interactive.borrow_mut() = Some(game);
        return;
    }

    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = game.play_engine_move();
        let _ = sender.send((game, result));
    });

    let interactive = interactive.clone();
    let session = session.clone();
    let refresh = refresh.clone();
    let status = status.clone();
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
        let Ok((game, result)) = receiver.try_recv() else {
            return gtk::glib::ControlFlow::Continue;
        };
        let position = game.position().clone();
        let history = game.history().to_vec();
        sync_external_game(&session, position, &history);
        refresh();
        match result {
            Ok(Some(outcome)) => {
                status.set_text(&format!("game over: {outcome:?}"));
                *interactive.borrow_mut() = None;
            }
            Ok(None) => {
                // The engine moved; it is the human's turn again.
                status.set_text("your move");
                *interactive.borrow_mut() = Some(game);
            }
            Err(error) => {
                status.set_text(&format!("engine: {error}"));
                *interactive.borrow_mut() = None;
            }
        }
        gtk::glib::ControlFlow::Break
    });
}

/// Mirrors an external game's position and move list into the session.
///
/// The move list is rebuilt from the game's own history, so the move panel
/// always matches the board.
fn sync_external_game(session: &Shared, position: Position, history: &[String]) {
    let mut session = session.borrow_mut();
    session.show_external_position(position.clone());
    session.replace_external_history(history, position);
}

/// Points the variant dropdown at the session's actual variant.
///
/// The dropdown is a view of session state; it must never disagree with the
/// board after Restart, New, or loading a game.
fn sync_variant_dropdown(dropdown: &gtk::DropDown, session: &Session) {
    let index = match session.variant() {
        Some(variant) => crate::domain::variants::PROFILES
            .iter()
            .position(|profile| profile.variant == variant.variant)
            .unwrap_or(0),
        None => 0,
    };
    if dropdown.selected() != index as u32 {
        dropdown.set_selected(index as u32);
    }
}

fn format_duration(duration: std::time::Duration) -> String {
    let total = duration.as_secs();
    format!("{:02}:{:02}", total / 60, total % 60)
}

/// Cycles a square through empty, white pieces, then black pieces.
fn cycle_piece(current: Option<(char, bool)>) -> Option<(char, bool)> {
    const ORDER: [(char, bool); 12] = [
        ('p', true),
        ('n', true),
        ('b', true),
        ('r', true),
        ('q', true),
        ('k', true),
        ('p', false),
        ('n', false),
        ('b', false),
        ('r', false),
        ('q', false),
        ('k', false),
    ];
    match current {
        None => Some(ORDER[0]),
        Some(piece) => {
            let position = ORDER.iter().position(|candidate| *candidate == piece);
            match position {
                Some(index) if index + 1 < ORDER.len() => Some(ORDER[index + 1]),
                _ => None,
            }
        }
    }
}

/// Asks which piece a pawn promotes to. Returns the UCI suffix, or `None`
/// when the dialog is dismissed.
fn ask_promotion(parent: &ApplicationWindow) -> Option<&'static str> {
    let window = gtk::Window::builder()
        .title("Promote to")
        .transient_for(parent)
        .modal(true)
        .resizable(false)
        .build();

    let row = gtk::Box::new(Orientation::Horizontal, 6);
    row.set_margin_top(12);
    row.set_margin_bottom(12);
    row.set_margin_start(12);
    row.set_margin_end(12);

    let chosen: Rc<RefCell<Option<&'static str>>> = Rc::new(RefCell::new(None));
    let loop_ = gtk::glib::MainLoop::new(None, false);

    for (label, suffix) in [
        ("Queen", "q"),
        ("Rook", "r"),
        ("Bishop", "b"),
        ("Knight", "n"),
    ] {
        let button = gtk::Button::with_label(label);
        let chosen = chosen.clone();
        let loop_ = loop_.clone();
        let window = window.clone();
        button.connect_clicked(move |_| {
            *chosen.borrow_mut() = Some(suffix);
            window.close();
            loop_.quit();
        });
        row.append(&button);
    }

    let cancel = gtk::Button::with_label("Cancel");
    {
        let loop_ = loop_.clone();
        let window = window.clone();
        cancel.connect_clicked(move |_| {
            window.close();
            loop_.quit();
        });
    }
    row.append(&cancel);

    window.set_child(Some(&row));
    window.present();
    loop_.run();

    *chosen.borrow()
}

pub fn draw_board(
    cr: &gtk::cairo::Context,
    width: i32,
    height: i32,
    session: &Session,
    selected: Option<usize>,
) {
    let size = width.min(height) as f64;
    let cell = size / 8.0;
    // A variant game renders its own board; otherwise the standard position.
    let squares = match session.variant() {
        Some(variant) => variant.squares(),
        None => session.inspected_position().squares(),
    };

    for rank in 0..8 {
        for file in 0..8 {
            let light = (rank + file) % 2 == 0;
            let (r, g, b) = if light {
                (0.94, 0.85, 0.71)
            } else {
                (0.46, 0.59, 0.34)
            };
            cr.set_source_rgb(r, g, b);
            cr.rectangle(file as f64 * cell, rank as f64 * cell, cell, cell);
            let _ = cr.fill();
        }
    }

    // Highlight the selected square and its legal destinations.
    if let Some(from) = selected {
        let file = (from % 8) as f64;
        let rank = (from / 8) as f64;
        cr.set_source_rgba(0.2, 0.45, 0.9, 0.45);
        cr.rectangle(file * cell, rank * cell, cell, cell);
        let _ = cr.fill();

        for target in session.legal_targets(from) {
            let file = (target % 8) as f64;
            let rank = (target / 8) as f64;
            cr.set_source_rgba(0.15, 0.35, 0.75, 0.55);
            cr.arc(
                file * cell + cell / 2.0,
                rank * cell + cell / 2.0,
                cell * 0.16,
                0.0,
                std::f64::consts::TAU,
            );
            let _ = cr.fill();
        }
    }

    for (index, piece) in squares.iter().enumerate() {
        let Some((letter, white)) = piece else {
            continue;
        };
        let file = index % 8;
        let rank = index / 8;
        pieces::draw_piece(
            cr,
            *letter,
            *white,
            file as f64 * cell,
            rank as f64 * cell,
            cell,
        );
    }

    draw_coordinates(cr, cell);
}

/// Draws file letters along the bottom and rank numbers along the left edge.
fn draw_coordinates(cr: &gtk::cairo::Context, cell: f64) {
    cr.set_font_size(cell * 0.20);
    cr.select_font_face(
        "Sans",
        gtk::cairo::FontSlant::Normal,
        gtk::cairo::FontWeight::Bold,
    );

    // File letters sit in the top-right corner of each top-rank square, where
    // no piece glyph reaches.
    for file in 0..8 {
        let letter = (b'a' + file as u8) as char;
        let text = letter.to_string();
        let extents = cr.text_extents(&text).expect("text extents");
        let x = file as f64 * cell + cell - extents.width() - cell * 0.06;
        let y = cell * 0.22;
        // Top rank is rank 8; a8 is light.
        if file % 2 == 0 {
            cr.set_source_rgb(0.46, 0.59, 0.34);
        } else {
            cr.set_source_rgb(0.94, 0.85, 0.71);
        }
        cr.move_to(x, y);
        let _ = cr.show_text(&text);
    }

    // Rank numbers sit in the top-left corner of each left-file square.
    for rank in 0..8 {
        let number = (8 - rank) as u8;
        let text = number.to_string();
        let x = cell * 0.06;
        let y = rank as f64 * cell + cell * 0.22;
        // Left file is the a-file; a8 is light, so even ranks are light.
        if rank % 2 == 0 {
            cr.set_source_rgb(0.46, 0.59, 0.34);
        } else {
            cr.set_source_rgb(0.94, 0.85, 0.71);
        }
        cr.move_to(x, y);
        let _ = cr.show_text(&text);
    }
}
