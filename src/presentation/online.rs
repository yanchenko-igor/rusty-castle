//! Identities, tailcat transport, challenges, and online games.

use std::{
    cell::Cell,
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    process::{Child, ChildStdin},
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use gtk::prelude::*;
use gtk::{Orientation, ScrolledWindow};
use gtk4 as gtk;

use crate::{
    adapters::{
        online_store::{Contact, LocalIdentity, OnlineStore},
        tailcat,
    },
    application::{
        clock::TimeControl,
        online::{MAX_LINE_BYTES, OnlineMessage, OnlineVariant, PROTOCOL_VERSION},
    },
    domain::Position,
};

use super::{App, chess960_index, section_label};

/// Online diagnostics are opt-in. Set `RUSTY_CASTLE_ONLINE_DEBUG=1` to get
/// `[online]` lines on stderr; normal runs stay silent.
pub(super) fn online_debug_enabled() -> bool {
    use std::sync::OnceLock;
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("RUSTY_CASTLE_ONLINE_DEBUG").is_some())
}

macro_rules! olog {
    ($($arg:tt)*) => {
        if $crate::presentation::online::online_debug_enabled() {
            eprintln!("[online] {}", format_args!($($arg)*));
        }
    };
}

#[derive(Clone)]
enum PeerCommand {
    Send(OnlineMessage),
    Close,
}

#[derive(Clone)]
pub struct Peer {
    commands: mpsc::Sender<PeerCommand>,
}

impl Peer {
    pub fn send(&self, message: OnlineMessage) {
        olog!("send {}", describe_message(&message));
        let _ = self.commands.send(PeerCommand::Send(message));
    }

    pub fn close(&self) {
        olog!("close peer");
        let _ = self.commands.send(PeerCommand::Close);
    }
}

fn describe_message(message: &OnlineMessage) -> String {
    match message {
        OnlineMessage::Hello { nickname, .. } => format!("hello({nickname})"),
        OnlineMessage::Challenge { id, variant, .. } => format!("challenge({id}, {variant})"),
        OnlineMessage::Accept { id } => format!("accept({id})"),
        OnlineMessage::Decline { id, .. } => format!("decline({id})"),
        OnlineMessage::Start { id, variant, .. } => format!("start({id}, {variant})"),
        OnlineMessage::MoveIntent { id, uci, .. } => format!("move_intent({id}, {uci})"),
        OnlineMessage::MoveApplied { id, uci, .. } => format!("move_applied({id}, {uci})"),
        OnlineMessage::MoveRejected { id, .. } => format!("move_rejected({id})"),
        OnlineMessage::ClockSync { id, .. } => format!("clock_sync({id})"),
        OnlineMessage::Chat { text, .. } => format!("chat({} chars)", text.len()),
        OnlineMessage::Resign { id } => format!("resign({id})"),
        OnlineMessage::GameOver { id, result, reason } => {
            format!("game_over({id}, {result}, {reason})")
        }
    }
}

fn session_summary(app: &App) -> String {
    let session = app.session.borrow();
    format!(
        "history={} over={} outcome={:?} inspected={:?} fen={}",
        session.history().len(),
        session.is_game_over(),
        session.outcome(),
        session.inspected_index(),
        session.accepted_position().fen()
    )
}

fn active_summary(app: &App) -> String {
    match app.online.borrow().active.as_ref() {
        Some(active) => format!(
            "active(conn={}, id={}, host={}, white={})",
            active.conn_id, active.id, active.is_host, active.local_is_white
        ),
        None => "active=none".to_owned(),
    }
}

enum PeerOutput {
    Tcp(TcpStream),
    Stdio {
        stdin: ChildStdin,
        child: Arc<Mutex<Option<Child>>>,
    },
}

pub enum OnlineEvent {
    ServerReady,
    ServerFailed(String),
    IncomingOpened { id: u64, peer: Peer },
    PeerMessage { id: u64, message: OnlineMessage },
    PeerDisconnected { id: u64, reason: String },
    IdentityGenerated(Result<LocalIdentity, String>),
}

#[derive(Clone)]
struct PendingOutgoing {
    contact_nickname: String,
}

#[derive(Clone)]
struct Connection {
    peer: Peer,
    remote_version: Option<u32>,
    remote_nickname: Option<String>,
    remote_address: Option<String>,
    challenge_id: Option<String>,
    pending_outgoing: Option<PendingOutgoing>,
}

#[derive(Clone)]
struct ChallengeEntry {
    conn_id: u64,
    id: String,
    nickname: String,
    contact: Option<String>,
    variant: OnlineVariant,
    time_control: TimeControl,
    color: String,
}

#[derive(Clone)]
struct ActiveGame {
    conn_id: u64,
    id: String,
    peer: Peer,
    remote_address: Option<String>,
    is_host: bool,
    local_is_white: bool,
    white: String,
    black: String,
    variant: OnlineVariant,
    time_control: TimeControl,
}

pub struct OnlineState {
    store: Option<OnlineStore>,
    store_error: Option<String>,
    tailcat_version: Option<String>,
    online: bool,
    starting: bool,
    generating: bool,
    status: String,
    contact_message: String,
    challenges: Vec<ChallengeEntry>,
    active: Option<ActiveGame>,
    selected_contact: Option<usize>,
    selected_conversation: Option<String>,
    chat_status: String,
    connections: HashMap<u64, Connection>,
    next_id: Arc<AtomicU64>,
    event_tx: mpsc::Sender<OnlineEvent>,
    event_rx: mpsc::Receiver<OnlineEvent>,
    server_stop: Option<Arc<AtomicBool>>,
    dirty: bool,
}

impl OnlineState {
    pub(super) fn load() -> Self {
        let (store, store_error) = match OnlineStore::open_default() {
            Ok(store) => (Some(store), None),
            Err(error) => (None, Some(error.to_string())),
        };
        let (event_tx, event_rx) = mpsc::channel();
        Self {
            store,
            store_error,
            tailcat_version: tailcat::version(),
            online: false,
            starting: false,
            generating: false,
            status: String::new(),
            contact_message: String::new(),
            challenges: Vec::new(),
            active: None,
            selected_contact: None,
            selected_conversation: None,
            chat_status: String::new(),
            connections: HashMap::new(),
            next_id: Arc::new(AtomicU64::new(1)),
            event_tx,
            event_rx,
            server_stop: None,
            dirty: false,
        }
    }
}

pub struct OnlineUi {
    updating: Cell<bool>,
    identity_nickname: gtk::Entry,
    identity_address: gtk::Label,
    identity_copy: gtk::Button,
    identity_generate: gtk::Button,
    online_switch: gtk::Switch,
    online_status: gtk::Label,
    tailcat_status: gtk::Label,
    contact_nickname: gtk::Entry,
    contact_address: gtk::Entry,
    contact_add: gtk::Button,
    contact_error: gtk::Label,
    contacts_list: gtk::ListBox,
    challenges_box: gtk::Box,
    contact_title: gtk::Entry,
    contact_address_label: gtk::Label,
    contact_copy: gtk::Button,
    challenge_button: gtk::Button,
    delete_contact: gtk::Button,
    settings_label: gtk::Label,
    contact_detail: gtk::Box,
    contact_empty: gtk::Label,
}

pub struct OnlinePanel {
    opponent: gtk::Label,
    side: gtk::Label,
    details: gtk::Label,
    status: gtk::Label,
    resign: gtk::Button,
}

pub struct OnlineView {
    pub panel_stack: gtk::Stack,
    pub content_stack: gtk::Stack,
    pub move_strip: gtk::Box,
    pub mode_title: gtk::Label,
    pub mode_hint: gtk::Label,
    pub nav_play: gtk::ToggleButton,
}

fn spawn_peer(
    id: u64,
    input: Box<dyn Read + Send>,
    output: PeerOutput,
    child: Option<Arc<Mutex<Option<Child>>>>,
    event_tx: mpsc::Sender<OnlineEvent>,
    announce_incoming: bool,
) -> Peer {
    let (command_tx, command_rx) = mpsc::channel();
    let peer = Peer {
        commands: command_tx,
    };
    if announce_incoming {
        olog!("incoming connection conn={id}");
        let _ = event_tx.send(OnlineEvent::IncomingOpened {
            id,
            peer: peer.clone(),
        });
    }

    thread::spawn(move || {
        let mut output = output;
        while let Ok(command) = command_rx.recv() {
            match command {
                PeerCommand::Send(message) => {
                    let Ok(line) = message.encode() else { continue };
                    let ok = match &mut output {
                        PeerOutput::Tcp(stream) => stream
                            .write_all(line.as_bytes())
                            .and_then(|()| stream.write_all(b"\n"))
                            .and_then(|()| stream.flush())
                            .is_ok(),
                        PeerOutput::Stdio { stdin, .. } => stdin
                            .write_all(line.as_bytes())
                            .and_then(|()| stdin.write_all(b"\n"))
                            .and_then(|()| stdin.flush())
                            .is_ok(),
                    };
                    if !ok {
                        break;
                    }
                }
                PeerCommand::Close => break,
            }
        }
        match output {
            PeerOutput::Tcp(stream) => {
                let _ = stream.shutdown(Shutdown::Both);
            }
            PeerOutput::Stdio { stdin, child } => {
                drop(stdin);
                if let Some(mut child) = child.lock().ok().and_then(|mut child| child.take()) {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        }
    });

    let reader_child = child.clone();
    let reason_child = child;
    thread::spawn(move || {
        let mut reader = BufReader::new(input);
        let mut reason = "connection closed".to_owned();
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) if line.len() > MAX_LINE_BYTES => {
                    reason = "online message is too large".to_owned();
                    break;
                }
                Ok(_) => {
                    let line = line.trim_end();
                    if line.is_empty() {
                        continue;
                    }
                    match OnlineMessage::decode(line) {
                        Ok(message) => {
                            olog!("recv conn={id} {}", describe_message(&message));
                            if event_tx
                                .send(OnlineEvent::PeerMessage { id, message })
                                .is_err()
                            {
                                return;
                            }
                        }
                        Err(error) => {
                            reason = error;
                            break;
                        }
                    }
                }
                Err(error) => {
                    reason = error.to_string();
                    break;
                }
            }
        }
        if let Some(child) = reason_child
            && let Some(mut child) = child.lock().ok().and_then(|mut child| child.take())
        {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = reader_child; // keeps the shared child alive while reading
        olog!("peer disconnected conn={id} reason={reason}");
        let _ = event_tx.send(OnlineEvent::PeerDisconnected { id, reason });
    });

    peer
}

fn spawn_tcp_peer(
    id: u64,
    stream: TcpStream,
    event_tx: mpsc::Sender<OnlineEvent>,
    hello: OnlineMessage,
) {
    let read = match stream.try_clone() {
        Ok(stream) => stream,
        Err(_) => return,
    };
    let peer = spawn_peer(
        id,
        Box::new(read),
        PeerOutput::Tcp(stream),
        None,
        event_tx,
        true,
    );
    peer.send(hello);
}

fn spawn_child_peer(
    id: u64,
    child: Child,
    event_tx: mpsc::Sender<OnlineEvent>,
) -> Result<Peer, String> {
    let mut child = child;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "tailcat stdin unavailable".to_owned())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "tailcat stdout unavailable".to_owned())?;
    let stderr = child.stderr.take();
    let child_handle = Arc::new(Mutex::new(Some(child)));
    if let Some(stderr) = stderr {
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                if line.is_err() {
                    break;
                }
            }
        });
    }
    Ok(spawn_peer(
        id,
        Box::new(stdout),
        PeerOutput::Stdio {
            stdin,
            child: child_handle,
        },
        None,
        event_tx,
        false,
    ))
}

fn bind_online_listener() -> Result<TcpListener, String> {
    let requested = match std::env::var("RUSTY_CASTLE_ONLINE_LOCAL_PORT") {
        Ok(value) => Some(
            value
                .parse::<u16>()
                .map_err(|_| "RUSTY_CASTLE_ONLINE_LOCAL_PORT is not a port".to_owned())?,
        ),
        Err(_) => None,
    };
    let address = ("127.0.0.1", requested.unwrap_or(0));
    TcpListener::bind(address).map_err(|error| format!("online listener {}: {error}", address.0))
}

fn start_online(app: &Rc<App>) {
    olog!("start_online requested");
    let (identity, server_key, stop) = {
        let mut online = app.online.borrow_mut();
        let prepared = match online.store.as_ref() {
            None => Err("identity storage is unavailable".to_owned()),
            Some(store) => match store.identity().cloned() {
                None => Err("generate an identity first".to_owned()),
                Some(_) if !store.has_keys() => Err("identity key files are missing".to_owned()),
                Some(identity) => Ok((identity, store.server_key_path())),
            },
        };
        let (identity, server_key) = match prepared {
            Ok(prepared) => prepared,
            Err(status) => {
                online.status = status;
                online.dirty = true;
                drop(online);
                refresh_online_ui(app);
                return;
            }
        };
        let stop = Arc::new(AtomicBool::new(false));
        online.online = true;
        online.starting = true;
        online.status = "starting tailcat…".to_owned();
        online.server_stop = Some(stop.clone());
        (identity, server_key, stop)
    };
    app.online.borrow_mut().dirty = true;
    refresh_online_ui(app);

    let event_tx = app.online.borrow().event_tx.clone();
    let next_id = app.online.borrow().next_id.clone();
    let hello = OnlineMessage::Hello {
        version: PROTOCOL_VERSION,
        nickname: identity.nickname.clone(),
        address: identity.address.clone(),
    };
    thread::spawn(move || {
        let listener = match bind_online_listener() {
            Ok(listener) => listener,
            Err(error) => {
                let _ = event_tx.send(OnlineEvent::ServerFailed(error));
                return;
            }
        };
        if listener.set_nonblocking(true).is_err() {
            let _ = event_tx.send(OnlineEvent::ServerFailed(
                "online listener is not non-blocking".to_owned(),
            ));
            return;
        }
        let local_port = match listener.local_addr() {
            Ok(address) => address.port(),
            Err(error) => {
                let _ = event_tx.send(OnlineEvent::ServerFailed(format!(
                    "online listener address: {error}"
                )));
                return;
            }
        };
        let server = match tailcat::TailcatServer::start(&server_key, local_port) {
            Ok(server) => server,
            Err(error) => {
                let _ = event_tx.send(OnlineEvent::ServerFailed(error));
                return;
            }
        };
        let _ = event_tx.send(OnlineEvent::ServerReady);
        while !stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let id = next_id.fetch_add(1, Ordering::Relaxed);
                    spawn_tcp_peer(id, stream, event_tx.clone(), hello.clone());
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(50));
                }
                Err(_) => break,
            }
        }
        drop(server);
    });
}

fn stop_online(app: &Rc<App>) {
    olog!("stop_online requested {}", active_summary(app));
    let (stop, peers, active) = {
        let mut online = app.online.borrow_mut();
        online.online = false;
        online.starting = false;
        online.status = "offline".to_owned();
        online.challenges.clear();
        let mut peers: Vec<Peer> = online
            .connections
            .drain()
            .map(|(_, connection)| connection.peer)
            .collect();
        let active = online.active.take();
        if let Some(active) = &active {
            peers.push(active.peer.clone());
        }
        online.dirty = true;
        (online.server_stop.take(), peers, active)
    };
    if let Some(stop) = stop {
        stop.store(true, Ordering::Relaxed);
    }
    for peer in peers {
        peer.close();
    }
    if let Some(active) = active {
        app.session.borrow_mut().finish_with("*");
        record_online_game(app, &active);
        app.refresh();
        app.status
            .set_text("online game abandoned — you went offline");
    }
    refresh_online_ui(app);
}

pub(super) fn has_active_game(app: &App) -> bool {
    app.online.borrow().active.is_some()
}

fn show_online_game_view(app: &Rc<App>) {
    olog!("show_online_game_view {}", active_summary(app));
    if let Some(view) = app.online_view.borrow().as_ref() {
        view.nav_play.set_active(true);
        view.panel_stack.set_visible_child_name("online");
        view.content_stack.set_visible_child_name("board");
        view.move_strip.set_visible(true);
        view.mode_title.set_text("Online");
        view.mode_hint.set_text("Online game over tailcat");
    }
    // The board was hidden while the challenge was accepted. Queue a redraw
    // after the board page is mapped so it does not keep the previous game's
    // frame.
    let app = app.clone();
    gtk::glib::idle_add_local_once(move || app.board.queue_draw());
}

fn set_contact_row_name(ui: &OnlineUi, index: usize, name: &str) {
    if let Some(row) = ui.contacts_list.row_at_index(index as i32)
        && let Some(content) = row.child()
        && let Some(child) = content.first_child()
        && let Some(label) = child.downcast_ref::<gtk::Label>()
    {
        label.set_text(name);
    }
}

pub(super) fn middle_address(address: &str) -> String {
    if address.len() <= 28 {
        address.to_owned()
    } else {
        format!("{}...{}", &address[..12], &address[address.len() - 8..])
    }
}

fn copy_to_clipboard(text: &str) {
    if let Some(display) = gtk::gdk::Display::default() {
        display.clipboard().set_text(text);
    }
}

fn online_variant_for_app(app: &App) -> Option<OnlineVariant> {
    let profile = crate::domain::variants::PROFILES.get(app.variant_index.get())?;
    if profile.chess960 {
        Some(OnlineVariant::Chess960)
    } else if profile.variant == shakmaty::variant::Variant::Chess {
        Some(OnlineVariant::Standard)
    } else {
        None
    }
}

fn side_label(white: bool) -> &'static str {
    if white { "White" } else { "Black" }
}

pub(super) fn build_identities_screen(app: &Rc<App>) -> (gtk::Box, Rc<OnlineUi>) {
    let root = gtk::Box::new(Orientation::Horizontal, 20);
    root.set_hexpand(true);
    root.set_vexpand(true);
    root.set_margin_top(24);
    root.set_margin_bottom(24);
    root.set_margin_start(24);
    root.set_margin_end(24);

    let left = gtk::Box::new(Orientation::Vertical, 10);
    left.add_css_class("panel-card");
    left.set_width_request(420);
    left.set_vexpand(true);

    left.append(&section_label("YOUR IDENTITY"));
    let intro = gtk::Label::new(Some(
        "Your tailcat address is both your identity and the address others use to reach you. Keep it private.",
    ));
    intro.set_xalign(0.0);
    intro.set_wrap(true);
    intro.add_css_class("dim-label");
    left.append(&intro);

    let nickname = gtk::Entry::builder().placeholder_text("Nickname").build();
    nickname.add_css_class("preset-name");
    left.append(&nickname);
    let address_row = gtk::Box::new(Orientation::Horizontal, 6);
    let address = gtk::Label::new(Some("No identity yet."));
    address.set_xalign(0.0);
    address.set_hexpand(true);
    address.add_css_class("monospace");
    address_row.append(&address);
    let copy = gtk::Button::from_icon_name("edit-copy-symbolic");
    copy.set_tooltip_text(Some("Copy full tailcat address"));
    copy.add_css_class("icon-button");
    address_row.append(&copy);
    left.append(&address_row);
    let identity_row = gtk::Box::new(Orientation::Horizontal, 6);
    let generate = gtk::Button::with_label("Generate identity");
    generate.add_css_class("primary");
    identity_row.append(&generate);
    left.append(&identity_row);

    let online_row = gtk::Box::new(Orientation::Horizontal, 8);
    let online_label = gtk::Label::new(Some("Online"));
    online_label.set_xalign(0.0);
    online_label.set_hexpand(true);
    let online_switch = gtk::Switch::new();
    online_row.append(&online_label);
    online_row.append(&online_switch);
    left.append(&online_row);
    let online_status = gtk::Label::new(None);
    online_status.set_xalign(0.0);
    online_status.set_wrap(true);
    online_status.add_css_class("dim-label");
    left.append(&online_status);
    let tailcat_status = gtk::Label::new(None);
    tailcat_status.set_xalign(0.0);
    tailcat_status.set_wrap(true);
    tailcat_status.add_css_class("dim-label");
    left.append(&tailcat_status);

    left.append(&section_label("CONTACTS"));
    let contact_nickname = gtk::Entry::builder()
        .placeholder_text("Contact nickname")
        .build();
    left.append(&contact_nickname);
    let contact_address = gtk::Entry::builder()
        .placeholder_text("Paste their tailcat address")
        .build();
    left.append(&contact_address);
    let contact_add = gtk::Button::with_label("Add contact");
    left.append(&contact_add);
    let contact_error = gtk::Label::new(None);
    contact_error.set_xalign(0.0);
    contact_error.set_wrap(true);
    contact_error.add_css_class("dim-label");
    left.append(&contact_error);

    let contacts_list = gtk::ListBox::new();
    contacts_list.set_selection_mode(gtk::SelectionMode::Single);
    contacts_list.add_css_class("contact-list");
    let contacts_scroll = ScrolledWindow::builder()
        .child(&contacts_list)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .min_content_height(104)
        .max_content_height(240)
        .build();
    left.append(&contacts_scroll);

    left.append(&section_label("INCOMING CHALLENGES"));
    let challenges_box = gtk::Box::new(Orientation::Vertical, 6);
    let challenges_scroll = ScrolledWindow::builder()
        .child(&challenges_box)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .min_content_height(40)
        .max_content_height(220)
        .build();
    left.append(&challenges_scroll);
    let spacer = gtk::Box::new(Orientation::Vertical, 0);
    spacer.set_vexpand(true);
    left.append(&spacer);

    let right = gtk::Box::new(Orientation::Vertical, 10);
    right.add_css_class("panel-card");
    right.set_hexpand(true);
    let contact_title = gtk::Entry::new();
    contact_title.set_placeholder_text(Some("Select a contact"));
    contact_title.set_tooltip_text(Some("Edit the contact nickname"));
    contact_title.add_css_class("preset-name");
    contact_title.set_sensitive(false);
    right.append(&contact_title);
    let contact_empty = gtk::Label::new(Some(
        "Select a contact to see their address and send a challenge.",
    ));
    contact_empty.set_xalign(0.0);
    contact_empty.set_wrap(true);
    contact_empty.add_css_class("dim-label");
    right.append(&contact_empty);

    let contact_detail = gtk::Box::new(Orientation::Vertical, 10);
    let contact_address_row = gtk::Box::new(Orientation::Horizontal, 6);
    let contact_address_label = gtk::Label::new(None);
    contact_address_label.set_xalign(0.0);
    contact_address_label.set_hexpand(true);
    contact_address_label.set_valign(gtk::Align::Center);
    contact_address_label.add_css_class("monospace");
    contact_address_label.add_css_class("dim-label");
    contact_address_row.append(&contact_address_label);
    let contact_copy = gtk::Button::from_icon_name("edit-copy-symbolic");
    contact_copy.set_tooltip_text(Some("Copy full tailcat address"));
    contact_copy.add_css_class("icon-button");
    contact_address_row.append(&contact_copy);
    contact_detail.append(&contact_address_row);
    let challenge_button = gtk::Button::with_label("Challenge");
    challenge_button.add_css_class("primary");
    contact_detail.append(&challenge_button);
    let settings_label = gtk::Label::new(None);
    settings_label.set_xalign(0.0);
    settings_label.set_wrap(true);
    settings_label.add_css_class("dim-label");
    contact_detail.append(&settings_label);
    let delete_contact = gtk::Button::with_label("Delete contact");
    delete_contact.add_css_class("destructive-flat");
    contact_detail.append(&delete_contact);
    right.append(&contact_detail);
    let right_hint = gtk::Label::new(Some(
        "Online games use the variant, time control, and side selected on the Play tab.",
    ));
    right_hint.set_xalign(0.0);
    right_hint.set_wrap(true);
    right_hint.add_css_class("dim-label");
    right_hint.set_margin_top(6);
    right.append(&right_hint);

    let left_scroll = ScrolledWindow::builder()
        .child(&left)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .vexpand(true)
        .width_request(440)
        .build();
    root.append(&left_scroll);
    root.append(&right);

    let ui = Rc::new(OnlineUi {
        updating: Cell::new(false),
        identity_nickname: nickname,
        identity_address: address,
        identity_copy: copy,
        identity_generate: generate,
        online_switch,
        online_status,
        tailcat_status,
        contact_nickname,
        contact_address,
        contact_add,
        contact_error,
        contacts_list,
        challenges_box,
        contact_title,
        contact_address_label,
        contact_copy,
        challenge_button,
        delete_contact,
        settings_label,
        contact_detail,
        contact_empty,
    });

    {
        let app = app.clone();
        let ui_for_signal = ui.clone();
        ui.identity_generate
            .connect_clicked(move |_| generate_identity(&app, &ui_for_signal));
    }
    {
        let app = app.clone();
        ui.identity_copy.connect_clicked(move |_| {
            let address = app
                .online
                .borrow()
                .store
                .as_ref()
                .and_then(|store| store.identity())
                .map(|identity| identity.address.clone());
            if let Some(address) = address {
                copy_to_clipboard(&address);
            }
        });
    }
    {
        let app = app.clone();
        let ui_for_signal = ui.clone();
        ui.identity_nickname.connect_changed(move |entry| {
            if ui_for_signal.updating.get() {
                return;
            }
            let nickname = entry.text().to_string();
            if let Some(store) = app.online.borrow_mut().store.as_mut() {
                let _ = store.set_nickname(nickname.trim());
            }
        });
    }
    {
        let app = app.clone();
        let ui_for_signal = ui.clone();
        ui.online_switch.connect_active_notify(move |switch| {
            if ui_for_signal.updating.get() {
                return;
            }
            if switch.is_active() {
                start_online(&app);
            } else {
                stop_online(&app);
            }
        });
    }
    {
        let app = app.clone();
        let ui_for_signal = ui.clone();
        ui.contact_add
            .connect_clicked(move |_| add_contact(&app, &ui_for_signal));
    }
    {
        let app = app.clone();
        let ui_for_signal = ui.clone();
        ui.contact_address
            .connect_activate(move |_| add_contact(&app, &ui_for_signal));
    }
    {
        let app = app.clone();
        let ui_for_signal = ui.clone();
        ui.contacts_list.connect_row_selected(move |_, row| {
            if ui_for_signal.updating.get() {
                return;
            }
            let Some(row) = row else { return };
            let index = row.index() as usize;
            let changed = {
                let mut online = app.online.borrow_mut();
                if online.selected_contact == Some(index) {
                    false
                } else {
                    online.selected_contact = Some(index);
                    true
                }
            };
            if changed {
                schedule_online_refresh(&app);
            }
        });
    }
    {
        let app = app.clone();
        ui.contact_copy.connect_clicked(move |_| {
            let address = {
                let online = app.online.borrow();
                online.selected_contact.and_then(|index| {
                    online
                        .store
                        .as_ref()
                        .and_then(|store| store.contact(index))
                        .map(|contact| contact.address.clone())
                })
            };
            if let Some(address) = address {
                copy_to_clipboard(&address);
            }
        });
    }
    {
        let app = app.clone();
        ui.challenge_button.connect_clicked(move |_| {
            let index = app.online.borrow().selected_contact;
            if let Some(index) = index {
                start_challenge(&app, index);
            }
        });
    }
    {
        let app = app.clone();
        let ui_for_signal = ui.clone();
        ui.contact_title.connect_changed(move |entry| {
            if ui_for_signal.updating.get() {
                return;
            }
            let name = entry.text().trim().to_owned();
            if name.is_empty() {
                return;
            }
            let index = app.online.borrow().selected_contact;
            let Some(index) = index else { return };
            if let Some(store) = app.online.borrow_mut().store.as_mut() {
                let _ = store.rename_contact(index, &name);
            }
            set_contact_row_name(&ui_for_signal, index, &name);
        });
    }
    {
        let app = app.clone();
        let ui_for_signal = ui.clone();
        ui.delete_contact.connect_clicked(move |_| {
            let index = app.online.borrow().selected_contact;
            let Some(index) = index else {
                return;
            };
            if let Some(store) = app.online.borrow_mut().store.as_mut() {
                let _ = store.remove_contact(index);
            }
            app.online.borrow_mut().selected_contact = None;
            ui_for_signal.contact_error.set_text("");
            schedule_online_refresh(&app);
        });
    }

    refresh_online_ui_with(app, &ui);
    (root, ui)
}

pub(super) fn build_online_panel(app: &Rc<App>) -> (gtk::Box, Rc<OnlinePanel>) {
    let panel = gtk::Box::new(Orientation::Vertical, 10);
    panel.add_css_class("panel-card");
    panel.set_width_request(300);
    panel.append(&section_label("ONLINE GAME"));
    let opponent = gtk::Label::new(Some("No online game"));
    opponent.set_xalign(0.0);
    opponent.set_wrap(true);
    opponent.add_css_class("title-2");
    panel.append(&opponent);
    let side = gtk::Label::new(None);
    side.set_xalign(0.0);
    side.set_wrap(true);
    panel.append(&side);
    let details = gtk::Label::new(None);
    details.set_xalign(0.0);
    details.set_wrap(true);
    details.add_css_class("dim-label");
    panel.append(&details);
    let status = gtk::Label::new(Some("Identities are managed from the Identities screen."));
    status.set_xalign(0.0);
    status.set_wrap(true);
    status.add_css_class("dim-label");
    panel.append(&status);
    let resign = gtk::Button::with_label("Resign");
    resign.set_sensitive(false);
    panel.append(&resign);
    let panel_view = Rc::new(OnlinePanel {
        opponent,
        side,
        details,
        status,
        resign,
    });
    {
        let app = app.clone();
        panel_view
            .resign
            .connect_clicked(move |_| resign_online(&app));
    }
    (panel, panel_view)
}

fn refresh_online_ui_with(app: &Rc<App>, ui: &OnlineUi) {
    let (
        identity,
        contacts,
        challenges,
        selected,
        status,
        contact_message,
        tailcat_version,
        store_error,
        generating,
        online,
        starting,
        active,
    ) = {
        let state = app.online.borrow();
        let identity = state
            .store
            .as_ref()
            .and_then(|store| store.identity().cloned());
        let contacts = state
            .store
            .as_ref()
            .map(|store| store.contacts().to_vec())
            .unwrap_or_default();
        (
            identity,
            contacts,
            state.challenges.clone(),
            state.selected_contact,
            state.status.clone(),
            state.contact_message.clone(),
            state.tailcat_version.clone(),
            state.store_error.clone(),
            state.generating,
            state.online,
            state.starting,
            state.active.clone(),
        )
    };

    ui.updating.set(true);
    if let Some(identity) = &identity {
        if ui.identity_nickname.text() != identity.nickname {
            ui.identity_nickname.set_text(&identity.nickname);
        }
        ui.identity_address
            .set_text(&middle_address(&identity.address));
    } else {
        ui.identity_address.set_text("No identity yet.");
    }
    ui.identity_copy.set_sensitive(identity.is_some());
    ui.identity_generate
        .set_sensitive(identity.is_none() && !generating && tailcat_version.is_some());
    ui.identity_generate.set_label(if generating {
        "Generating…"
    } else {
        "Generate identity"
    });
    ui.online_switch.set_active(online);
    ui.online_switch
        .set_sensitive(identity.is_some() && tailcat_version.is_some());
    ui.online_status
        .set_text(if let Some(error) = &store_error {
            error
        } else if status.is_empty() {
            if starting {
                "starting…"
            } else if online {
                "online"
            } else {
                "offline"
            }
        } else {
            &status
        });
    ui.tailcat_status.set_text(&match tailcat_version {
        Some(ref version) => format!("tailcat {version}"),
        None => "tailcat is not installed. Install it from AUR: yay -S tailcat".to_owned(),
    });
    ui.contact_error.set_text(&contact_message);

    while let Some(child) = ui.contacts_list.first_child() {
        ui.contacts_list.remove(&child);
    }
    for contact in &contacts {
        let row = gtk::ListBoxRow::new();
        let content = gtk::Box::new(Orientation::Vertical, 2);
        content.set_margin_top(5);
        content.set_margin_bottom(5);
        content.set_margin_start(6);
        content.set_margin_end(6);
        let name = gtk::Label::new(Some(&contact.nickname));
        name.set_xalign(0.0);
        name.add_css_class("title-3");
        let address = gtk::Label::new(Some(&middle_address(&contact.address)));
        address.set_xalign(0.0);
        address.add_css_class("monospace");
        address.add_css_class("dim-label");
        content.append(&name);
        content.append(&address);
        row.set_child(Some(&content));
        ui.contacts_list.append(&row);
    }
    if contacts.is_empty() {
        let empty = gtk::Label::new(Some(
            "No contacts yet. Add a tailcat address above to challenge someone.",
        ));
        empty.set_wrap(true);
        empty.set_xalign(0.0);
        empty.set_margin_top(10);
        empty.set_margin_bottom(10);
        empty.add_css_class("dim-label");
        ui.contacts_list.append(&empty);
    }
    let selected = selected.filter(|index| *index < contacts.len());
    let current = ui
        .contacts_list
        .selected_row()
        .map(|row| row.index() as usize);
    if let Some(index) = selected {
        if current != Some(index)
            && let Some(row) = ui.contacts_list.row_at_index(index as i32)
        {
            ui.contacts_list.select_row(Some(&row));
        }
    } else if current.is_some() {
        ui.contacts_list.unselect_all();
    }

    if let Some(contact) = selected.and_then(|index| contacts.get(index)) {
        if ui.contact_title.text() != contact.nickname {
            ui.contact_title.set_text(&contact.nickname);
        }
        ui.contact_title.set_sensitive(true);
        ui.contact_address_label
            .set_text(&middle_address(&contact.address));
        ui.contact_copy.set_sensitive(true);
        let variant = online_variant_for_app(app);
        ui.contact_detail.set_visible(true);
        ui.contact_empty.set_visible(false);
        ui.challenge_button.set_sensitive(
            tailcat_version.is_some()
                && identity.is_some()
                && online
                && active.is_none()
                && variant.is_some(),
        );
        ui.delete_contact.set_sensitive(active.is_none());
        if let Some(variant) = variant {
            let color = match app.side_choice.get().resolve() {
                crate::application::clock::Side::White => "White",
                crate::application::clock::Side::Black => "Black",
            };
            ui.settings_label.set_text(&format!(
                "Challenge with: {} · {} · you play {}",
                variant.label(),
                app.time_control.get().label(),
                color
            ));
        } else {
            ui.settings_label
                .set_text("Online play currently supports Standard and Chess960 only.");
        }
    } else {
        if !ui.contact_title.text().is_empty() {
            ui.contact_title.set_text("");
        }
        ui.contact_title.set_sensitive(false);
        ui.contact_address_label.set_text("");
        ui.contact_copy.set_sensitive(false);
        ui.challenge_button.set_sensitive(false);
        ui.delete_contact.set_sensitive(false);
        ui.contact_detail.set_visible(false);
        ui.contact_empty.set_visible(true);
        ui.settings_label.set_text("");
    }

    while let Some(child) = ui.challenges_box.first_child() {
        ui.challenges_box.remove(&child);
    }
    if challenges.is_empty() {
        let empty = gtk::Label::new(Some("No incoming challenges."));
        empty.set_xalign(0.0);
        empty.set_wrap(true);
        empty.add_css_class("dim-label");
        ui.challenges_box.append(&empty);
    } else {
        for challenge in &challenges {
            let card = gtk::Box::new(Orientation::Vertical, 4);
            card.add_css_class("online-row");
            let title = gtk::Label::new(Some(&if let Some(contact) = &challenge.contact {
                format!("{contact} (contact)")
            } else {
                format!("{} (not in contacts)", challenge.nickname)
            }));
            title.set_xalign(0.0);
            title.set_wrap(true);
            title.add_css_class("title-3");
            let detail = gtk::Label::new(Some(&format!(
                "{} · {} · challenger plays {}",
                challenge.variant.label(),
                challenge.time_control.label(),
                if challenge.color == "black" {
                    "Black"
                } else {
                    "White"
                }
            )));
            detail.set_xalign(0.0);
            detail.set_wrap(true);
            detail.add_css_class("dim-label");
            card.append(&title);
            card.append(&detail);
            let actions = gtk::Box::new(Orientation::Horizontal, 6);
            let accept = gtk::Button::with_label("Accept");
            accept.add_css_class("primary");
            let decline = gtk::Button::with_label("Decline");
            accept.set_sensitive(active.is_none());
            actions.append(&accept);
            actions.append(&decline);
            card.append(&actions);
            {
                let app = app.clone();
                let conn_id = challenge.conn_id;
                accept.connect_clicked(move |_| accept_challenge(&app, conn_id));
            }
            {
                let app = app.clone();
                let conn_id = challenge.conn_id;
                decline.connect_clicked(move |_| decline_challenge(&app, conn_id));
            }
            ui.challenges_box.append(&card);
        }
    }
    ui.updating.set(false);

    {
        let mut state = app.online.borrow_mut();
        state.selected_contact = selected;
    }
    if let Some(panel) = app.online_panel.borrow().clone() {
        if let Some(active) = active {
            let opponent = if active.local_is_white {
                &active.black
            } else {
                &active.white
            };
            panel.opponent.set_text(&format!("vs {opponent}"));
            panel.side.set_text(&format!(
                "You play {}{}",
                side_label(active.local_is_white),
                if active.is_host { " · host" } else { "" }
            ));
            panel.details.set_text(&format!(
                "{} · {}",
                active.variant.label(),
                active.time_control.label()
            ));
            panel.status.set_text("Connected over tailcat.");
            panel.resign.set_sensitive(true);
        } else {
            panel.opponent.set_text("No online game");
            panel.side.set_text("");
            panel.details.set_text("");
            panel
                .status
                .set_text("Identities are managed from the Identities screen.");
            panel.resign.set_sensitive(false);
        }
    }
}

fn schedule_online_refresh(app: &Rc<App>) {
    let app = app.clone();
    gtk::glib::idle_add_local_once(move || refresh_online_ui(&app));
}

pub(super) fn refresh_online_ui(app: &Rc<App>) {
    if let Some(ui) = app.online_ui.borrow().clone() {
        refresh_online_ui_with(app, &ui);
    }
    super::messages::refresh_messages_ui(app);
}

fn generate_identity(app: &Rc<App>, ui: &Rc<OnlineUi>) {
    let nickname = {
        let text = ui.identity_nickname.text().to_string();
        if text.trim().is_empty() {
            "Player".to_owned()
        } else {
            text.trim().to_owned()
        }
    };
    let (server_key, client_key, event_tx) = {
        let mut state = app.online.borrow_mut();
        if state.generating || state.tailcat_version.is_none() {
            return;
        }
        let (server_key, client_key) = {
            let Some(store) = state.store.as_ref() else {
                state.status = "identity storage is unavailable".to_owned();
                state.dirty = true;
                return;
            };
            if store.identity().is_some() {
                state.status = "an identity already exists".to_owned();
                state.dirty = true;
                return;
            }
            (store.server_key_path(), store.client_key_path())
        };
        state.generating = true;
        state.status = "generating tailcat identity…".to_owned();
        state.dirty = true;
        (server_key, client_key, state.event_tx.clone())
    };
    refresh_online_ui(app);
    thread::spawn(move || {
        let result = tailcat::generate_identity(&nickname, &server_key, &client_key);
        let _ = event_tx.send(OnlineEvent::IdentityGenerated(result));
    });
}

fn add_contact(app: &Rc<App>, ui: &OnlineUi) {
    let nickname = ui.contact_nickname.text().trim().to_owned();
    let address = ui.contact_address.text().trim().to_owned();
    if nickname.is_empty() || address.is_empty() {
        ui.contact_error
            .set_text("Enter a nickname and tailcat address.");
        return;
    }
    if app.online.borrow().tailcat_version.is_some() {
        if let Err(error) = tailcat::validate_address(&address) {
            ui.contact_error.set_text(&error);
            return;
        }
    } else if !address.starts_with("tc") || address.len() < 20 {
        ui.contact_error
            .set_text("That does not look like a tailcat address.");
        return;
    }
    let own_address = app
        .online
        .borrow()
        .store
        .as_ref()
        .and_then(|store| store.identity())
        .map(|identity| identity.address.clone());
    if own_address.as_deref() == Some(address.as_str()) {
        ui.contact_error
            .set_text("That is your own tailcat identity.");
        return;
    }
    let contact = Contact { nickname, address };
    let selected = {
        let mut state = app.online.borrow_mut();
        let contact_count = {
            let Some(store) = state.store.as_mut() else {
                ui.contact_error.set_text("identity storage is unavailable");
                return;
            };
            if let Err(error) = store.add_contact(contact) {
                ui.contact_error.set_text(&error.to_string());
                return;
            }
            store.contacts().len()
        };
        state.contact_message.clear();
        state.selected_contact = contact_count.checked_sub(1);
        state.dirty = true;
        state.selected_contact
    };
    ui.contact_nickname.set_text("");
    ui.contact_address.set_text("");
    ui.contact_error.set_text("");
    let _ = selected;
    schedule_online_refresh(app);
}

fn start_challenge(app: &Rc<App>, contact_index: usize) {
    olog!(
        "start_challenge contact={contact_index} {}",
        active_summary(app)
    );
    let (identity, contact, variant, control, color, event_tx, next_id, client_key) = {
        let state = app.online.borrow();
        let Some(store) = state.store.as_ref() else {
            return;
        };
        let Some(identity) = store.identity().cloned() else {
            app.status.set_text("generate an identity first");
            return;
        };
        let Some(contact) = store.contact(contact_index).cloned() else {
            return;
        };
        let Some(variant) = online_variant_for_app(app) else {
            app.status
                .set_text("online play supports Standard and Chess960 only");
            return;
        };
        if state.active.is_some() {
            app.status.set_text("finish the current online game first");
            return;
        }
        if !state.online {
            app.status.set_text("go online before sending a challenge");
            return;
        }
        let color = match app.side_choice.get().resolve() {
            crate::application::clock::Side::White => "white",
            crate::application::clock::Side::Black => "black",
        };
        (
            identity,
            contact,
            variant,
            app.time_control.get(),
            color,
            state.event_tx.clone(),
            state.next_id.clone(),
            store.client_key_path(),
        )
    };
    if contact.address == identity.address {
        app.status.set_text("cannot challenge your own identity");
        return;
    }

    let child = match tailcat::spawn_client(&client_key, &contact.address) {
        Ok(child) => child,
        Err(error) => {
            app.status.set_text(&format!("challenge: {error}"));
            return;
        }
    };
    let id = next_id.fetch_add(1, Ordering::Relaxed);
    let peer = match spawn_child_peer(id, child, event_tx.clone()) {
        Ok(peer) => peer,
        Err(error) => {
            app.status.set_text(&format!("challenge: {error}"));
            return;
        }
    };
    let game_id = format!("game-{id}");
    {
        let mut state = app.online.borrow_mut();
        state.connections.insert(
            id,
            Connection {
                peer: peer.clone(),
                remote_version: None,
                remote_nickname: None,
                remote_address: None,
                challenge_id: Some(game_id.clone()),
                pending_outgoing: Some(PendingOutgoing {
                    contact_nickname: contact.nickname.clone(),
                }),
            },
        );
        state.status = format!("challenge sent to {}…", contact.nickname);
        state.dirty = true;
    }
    peer.send(OnlineMessage::Hello {
        version: PROTOCOL_VERSION,
        nickname: identity.nickname,
        address: identity.address,
    });
    peer.send(OnlineMessage::Challenge {
        id: game_id,
        variant: variant.key().to_owned(),
        time_control: control.to_key(),
        color: color.to_owned(),
    });
    schedule_online_refresh(app);
}

fn decline_challenge(app: &Rc<App>, conn_id: u64) {
    olog!("decline_challenge conn={conn_id}");
    let (peer, challenge_id) = {
        let mut state = app.online.borrow_mut();
        state
            .challenges
            .retain(|challenge| challenge.conn_id != conn_id);
        let connection = state.connections.remove(&conn_id);
        state.dirty = true;
        match connection {
            Some(connection) => (Some(connection.peer), connection.challenge_id),
            None => (None, None),
        }
    };
    if let Some(peer) = peer {
        if let Some(id) = challenge_id {
            peer.send(OnlineMessage::Decline {
                id,
                reason: Some("declined".to_owned()),
            });
        }
        peer.close();
    }
    app.status.set_text("challenge declined");
    schedule_online_refresh(app);
}

fn accept_challenge(app: &Rc<App>, conn_id: u64) {
    olog!("accept_challenge conn={conn_id} {}", active_summary(app));
    let (challenge, peer, identity, remote_address) = {
        let mut state = app.online.borrow_mut();
        if state.active.is_some() {
            olog!("accept rejected: active game exists");
            app.status.set_text("finish the current online game first");
            return;
        }
        let Some(index) = state
            .challenges
            .iter()
            .position(|challenge| challenge.conn_id == conn_id)
        else {
            olog!("accept rejected: no challenge for conn={conn_id}");
            return;
        };
        let challenge = state.challenges[index].clone();
        let Some(connection) = state.connections.remove(&conn_id) else {
            olog!("accept rejected: no connection for conn={conn_id}");
            return;
        };
        let Some(identity) = state
            .store
            .as_ref()
            .and_then(|store| store.identity().cloned())
        else {
            app.status.set_text("generate an identity first");
            return;
        };
        state.challenges.remove(index);
        state.dirty = true;
        (
            challenge,
            connection.peer,
            identity,
            connection.remote_address,
        )
    };

    let variant = challenge.variant;
    let control = challenge.time_control;
    let host_is_white = challenge.color != "white";
    olog!(
        "accepting challenge conn={conn_id} id={} variant={:?} host_is_white={host_is_white}",
        challenge.id,
        variant
    );
    let (white, black) = if host_is_white {
        (identity.nickname.clone(), challenge.nickname.clone())
    } else {
        (challenge.nickname.clone(), identity.nickname.clone())
    };
    let start_fen = match variant {
        OnlineVariant::Standard => None,
        OnlineVariant::Chess960 => Some(Position::chess960_start(chess960_index()).fen()),
    };
    if let Err(error) =
        setup_online_session(app, variant, control, start_fen.as_deref(), host_is_white)
    {
        app.status.set_text(&format!("online game: {error}"));
        peer.close();
        refresh_online_ui(app);
        return;
    }

    peer.send(OnlineMessage::Accept {
        id: challenge.id.clone(),
    });
    peer.send(OnlineMessage::Start {
        id: challenge.id.clone(),
        variant: variant.key().to_owned(),
        time_control: control.to_key(),
        start_fen,
        white: white.clone(),
        black: black.clone(),
        host_is_white,
    });

    {
        let mut state = app.online.borrow_mut();
        state.active = Some(ActiveGame {
            conn_id,
            id: challenge.id,
            peer,
            remote_address,
            is_host: true,
            local_is_white: host_is_white,
            white,
            black,
            variant,
            time_control: control,
        });
        state.status = "online game started".to_owned();
        state.dirty = true;
    }
    olog!("host game started {}", session_summary(app));
    show_online_game_view(app);
    app.refresh();
    app.status.set_text(&format!(
        "online game started — you play {}",
        side_label(host_is_white)
    ));
    schedule_online_refresh(app);
}

fn setup_online_session(
    app: &App,
    variant: OnlineVariant,
    control: TimeControl,
    start_fen: Option<&str>,
    local_is_white: bool,
) -> Result<(), String> {
    if variant == OnlineVariant::Chess960 && start_fen.is_none() {
        return Err("Chess960 game has no starting position".to_owned());
    }
    {
        let mut session = app.session.borrow_mut();
        session.new_game();
        if let Some(fen) = start_fen {
            session
                .import_fen(fen)
                .map_err(|error| format!("starting position: {error}"))?;
        }
        session.start_clock(control);
        if let Some(clock) = session.clock_mut() {
            clock.start();
        }
    }
    app.flipped.set(!local_is_white);
    app.history_index.set(None);
    app.review.borrow_mut().reset();
    app.review_view.clear();
    app.entry.set_text("");
    olog!("setup_online_session done {}", session_summary(app));
    Ok(())
}

/// Peer addresses listed on the Messages screen: every contact, then any
/// stored conversation that no longer matches a contact.
pub(super) fn chat_peer_addresses(app: &App) -> Vec<String> {
    let state = app.online.borrow();
    let Some(store) = state.store.as_ref() else {
        return Vec::new();
    };
    let mut peers: Vec<String> = store
        .contacts()
        .iter()
        .map(|contact| contact.address.clone())
        .collect();
    for address in store.conversation_addresses() {
        if !peers.contains(&address) {
            peers.push(address);
        }
    }
    peers
}

/// Display name for a peer address: contact nickname, or a shortened address.
pub(super) fn chat_peer_label(app: &App, address: &str) -> String {
    let state = app.online.borrow();
    state
        .store
        .as_ref()
        .and_then(|store| store.contact_for_address(address))
        .map(|contact| contact.nickname.clone())
        .unwrap_or_else(|| middle_address(address))
}

/// The currently selected conversation address, falling back to the first peer.
pub(super) fn selected_chat_address(app: &App) -> Option<String> {
    let peers = chat_peer_addresses(app);
    let state = app.online.borrow();
    state
        .selected_conversation
        .clone()
        .filter(|address| peers.contains(address))
        .or_else(|| peers.first().cloned())
}

pub(super) fn select_chat_address(app: &App, address: Option<String>) {
    let mut state = app.online.borrow_mut();
    if state.selected_conversation != address {
        state.selected_conversation = address;
        state.chat_status.clear();
    }
}

pub(super) fn chat_messages(
    app: &App,
    address: &str,
) -> Vec<crate::adapters::online_store::ChatMessage> {
    let state = app.online.borrow();
    state
        .store
        .as_ref()
        .map(|store| store.conversation(address).to_vec())
        .unwrap_or_default()
}

pub(super) fn chat_status(app: &App) -> String {
    app.online.borrow().chat_status.clone()
}

/// Whether a message to `address` can be delivered right now: an active game
/// connection or any open connection to that peer.
pub(super) fn chat_connected(app: &App, address: &str) -> bool {
    let state = app.online.borrow();
    if state
        .active
        .as_ref()
        .and_then(|active| active.remote_address.as_deref())
        == Some(address)
    {
        return true;
    }
    state
        .connections
        .values()
        .any(|connection| connection.remote_address.as_deref() == Some(address))
}

/// Whether messaging is possible at all: online with a local identity.
pub(super) fn chat_ready(app: &App) -> bool {
    let state = app.online.borrow();
    state.online
        && state
            .store
            .as_ref()
            .is_some_and(|store| store.identity().is_some())
}

pub(super) fn set_chat_status(app: &App, status: String) {
    app.online.borrow_mut().chat_status = status;
}

pub(super) fn clear_chat_conversation(app: &App, address: &str) {
    let mut state = app.online.borrow_mut();
    if let Some(store) = state.store.as_mut() {
        let _ = store.clear_conversation(address);
    }
    state.chat_status.clear();
}

/// Stores a chat line from `address` and refreshes the Messages screen.
fn record_chat(app: &App, address: &str, from_me: bool, text: &str) {
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let mut state = app.online.borrow_mut();
    if let Some(store) = state.store.as_mut() {
        let _ = store.append_message(address, from_me, at, text);
    }
    state.chat_status.clear();
}

/// Sends a chat line to the peer at `address`.
///
/// Uses the active game connection when there is one, otherwise any open
/// connection to that peer, otherwise dials the contact the same way a
/// challenge does — being online is enough to message someone.
pub(super) fn send_chat(app: &Rc<App>, address: &str, text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() {
        return false;
    }
    let active = app.online.borrow().active.clone();
    if let Some(active) = active
        && active.remote_address.as_deref() == Some(address)
    {
        record_chat(app, address, true, text);
        active.peer.send(OnlineMessage::Chat {
            id: Some(active.id.clone()),
            text: text.to_owned(),
        });
        super::messages::refresh_messages_ui(app);
        return true;
    }
    let existing = {
        let state = app.online.borrow();
        state
            .connections
            .values()
            .find(|connection| connection.remote_address.as_deref() == Some(address))
            .map(|connection| connection.peer.clone())
    };
    let peer = match existing {
        Some(peer) => Some(peer),
        None => match dial_chat_connection(app, address) {
            Ok(peer) => Some(peer),
            Err(error) => {
                app.online.borrow_mut().chat_status = error;
                super::messages::refresh_messages_ui(app);
                return false;
            }
        },
    };
    let Some(peer) = peer else { return false };
    record_chat(app, address, true, text);
    peer.send(OnlineMessage::Chat {
        id: None,
        text: text.to_owned(),
    });
    super::messages::refresh_messages_ui(app);
    true
}

/// Opens a tailcat connection to `address` for chat, without a challenge.
fn dial_chat_connection(app: &Rc<App>, address: &str) -> Result<Peer, String> {
    let (identity, client_key, event_tx, next_id) = {
        let state = app.online.borrow();
        let Some(store) = state.store.as_ref() else {
            return Err("identity storage is unavailable".to_owned());
        };
        let Some(identity) = store.identity().cloned() else {
            return Err("generate an identity first".to_owned());
        };
        if !state.online {
            return Err("go online on the Identities screen to send messages".to_owned());
        }
        (
            identity,
            store.client_key_path(),
            state.event_tx.clone(),
            state.next_id.clone(),
        )
    };
    if address == identity.address {
        return Err("cannot message your own identity".to_owned());
    }
    let child =
        tailcat::spawn_client(&client_key, address).map_err(|error| format!("message: {error}"))?;
    let id = next_id.fetch_add(1, Ordering::Relaxed);
    let peer =
        spawn_child_peer(id, child, event_tx).map_err(|error| format!("message: {error}"))?;
    {
        let mut state = app.online.borrow_mut();
        state.connections.insert(
            id,
            Connection {
                peer: peer.clone(),
                remote_version: None,
                remote_nickname: None,
                remote_address: Some(address.to_owned()),
                challenge_id: None,
                pending_outgoing: None,
            },
        );
        state.dirty = true;
    }
    peer.send(OnlineMessage::Hello {
        version: PROTOCOL_VERSION,
        nickname: identity.nickname,
        address: identity.address,
    });
    Ok(peer)
}

pub(super) fn resign_online(app: &Rc<App>) {
    olog!("resign_online {}", active_summary(app));
    let active = app.online.borrow().active.clone();
    let Some(active) = active else {
        olog!("resign ignored: no active game");
        return;
    };
    if active.is_host {
        let result = if active.local_is_white { "0-1" } else { "1-0" };
        app.session.borrow_mut().finish_with(result);
        finish_host(app, "resignation");
    } else {
        active.peer.send(OnlineMessage::Resign {
            id: active.id.clone(),
        });
        app.status.set_text("resignation sent");
    }
}

fn local_win_result(local_is_white: bool) -> &'static str {
    if local_is_white { "1-0" } else { "0-1" }
}

fn result_message(result: &str) -> &str {
    match result {
        "1-0" => "White wins",
        "0-1" => "Black wins",
        "1/2-1/2" => "Draw",
        _ => "Game over",
    }
}

fn record_online_game(app: &App, active: &ActiveGame) {
    let entry = {
        let session = app.session.borrow();
        if !session.is_game_over() {
            return;
        }
        let Some(mut entry) = session.to_history_entry("Online game") else {
            return;
        };
        entry.white = active.white.clone();
        entry.black = active.black.clone();
        entry
    };
    let mut history = app.history.borrow_mut();
    if history.entries().last() == Some(&entry) {
        if let Some(index) = history.len().checked_sub(1) {
            app.history_index.set(Some(index));
        }
        return;
    }
    let _ = history.record(entry);
    if let Some(index) = history.len().checked_sub(1) {
        app.history_index.set(Some(index));
    }
    let _ = app.history_store.borrow_mut().save(&history);
    super::rebuild_games_list(&app.games_list, &history, &app.updating);
}

fn finish_host(app: &Rc<App>, reason: &str) {
    olog!("finish_host reason={reason} {}", session_summary(app));
    let active = app.online.borrow().active.clone();
    let Some(active) = active else { return };
    let result = app
        .session
        .borrow()
        .outcome()
        .unwrap_or_else(|| "*".to_owned());
    active.peer.send(OnlineMessage::GameOver {
        id: active.id.clone(),
        result: result.clone(),
        reason: reason.to_owned(),
    });
    active.peer.close();
    record_online_game(app, &active);
    {
        let mut state = app.online.borrow_mut();
        state.active = None;
        state.status = format!("online game over: {} — {reason}", result_message(&result));
        state.dirty = true;
    }
    app.refresh();
    app.status.set_text(&format!(
        "online game over: {} — {reason}",
        result_message(&result)
    ));
    refresh_online_ui(app);
}

fn finish_guest(app: &Rc<App>, result: &str, reason: &str) {
    olog!("finish_guest result={result} reason={reason}");
    let active = app.online.borrow().active.clone();
    let Some(active) = active else { return };
    app.session.borrow_mut().finish_with(result);
    record_online_game(app, &active);
    active.peer.close();
    {
        let mut state = app.online.borrow_mut();
        state.active = None;
        state.status = format!("online game over: {} — {reason}", result_message(result));
        state.dirty = true;
    }
    app.refresh();
    app.status.set_text(&format!(
        "online game over: {} — {reason}",
        result_message(result)
    ));
    refresh_online_ui(app);
}

fn send_move_applied(app: &App, active: &ActiveGame) {
    let session = app.session.borrow();
    let Some(clock) = session.clock() else { return };
    let snapshot = clock.snapshot();
    active.peer.send(OnlineMessage::MoveApplied {
        id: active.id.clone(),
        ply: session.history().len(),
        uci: session
            .history()
            .last()
            .map(|record| record.uci.clone())
            .unwrap_or_default(),
        white_ms: snapshot.white.as_millis() as u64,
        black_ms: snapshot.black.as_millis() as u64,
        turn: match clock.turn() {
            crate::application::clock::Side::White => "white",
            crate::application::clock::Side::Black => "black",
        }
        .to_owned(),
    });
}

pub(super) fn play_online(app: &Rc<App>, text: &str) {
    olog!("play_online text={text} {}", active_summary(app));
    let active = app.online.borrow().active.clone();
    let Some(active) = active else { return };
    {
        let session = app.session.borrow();
        if session.is_game_over() {
            app.status.set_text("the game is over");
            return;
        }
        let local_to_move = session.accepted_position().white_to_move() == active.local_is_white;
        if !local_to_move {
            app.status.set_text("not your turn");
            return;
        }
        if !active.is_host {
            let position = session.accepted_position().clone();
            let uci = if position.play_uci(text).is_ok() {
                text.to_owned()
            } else if position.play_san(text).is_ok() {
                position.uci_for(text).unwrap_or_else(|| text.to_owned())
            } else {
                app.status.set_text("illegal move");
                return;
            };
            let ply = session.history().len();
            drop(session);
            active.peer.send(OnlineMessage::MoveIntent {
                id: active.id.clone(),
                ply,
                uci,
            });
            app.entry.set_text("");
            app.status.set_text("move sent — waiting for opponent");
            return;
        }
    }

    let result = {
        let mut session = app.session.borrow_mut();
        session
            .play_coordinate_move(text)
            .or_else(|_| session.play_san_move(text))
    };
    match result {
        Ok(()) => {
            app.entry.set_text("");
            app.refresh();
            send_move_applied(app, &active);
            if app.session.borrow().is_game_over() {
                finish_host(app, "game over");
            } else {
                app.status.set_text("move played — waiting for opponent");
            }
        }
        Err(error) => app.status.set_text(&format!("{error}")),
    }
}

fn handle_host_move_intent(app: &Rc<App>, id: &str, uci: &str) {
    olog!("host move intent id={id} uci={uci}");
    let active = app.online.borrow().active.clone();
    let Some(active) = active else { return };
    if !active.is_host || active.id != id {
        return;
    }
    let result = app.session.borrow_mut().play_coordinate_move(uci);
    match result {
        Ok(()) => {
            app.refresh();
            send_move_applied(app, &active);
            if app.session.borrow().is_game_over() {
                finish_host(app, "game over");
            } else {
                app.status.set_text("opponent moved — your move");
            }
        }
        Err(error) => {
            active.peer.send(OnlineMessage::MoveRejected {
                id: active.id.clone(),
                reason: error.to_string(),
            });
            app.status
                .set_text(&format!("opponent move rejected: {error}"));
        }
    }
}

fn handle_move_applied(
    app: &Rc<App>,
    id: &str,
    uci: &str,
    white_ms: u64,
    black_ms: u64,
    turn: &str,
) {
    olog!("move applied id={id} uci={uci} turn={turn}");
    let active = app.online.borrow().active.clone();
    let Some(active) = active else { return };
    if active.is_host || active.id != id {
        return;
    }
    let result = app.session.borrow_mut().play_coordinate_move(uci);
    if let Err(error) = result {
        app.status
            .set_text(&format!("remote move rejected: {error}"));
        return;
    }
    sync_guest_clock(app, white_ms, black_ms, turn, true);
    app.refresh();
    let local_to_move =
        app.session.borrow().accepted_position().white_to_move() == active.local_is_white;
    app.status.set_text(if local_to_move {
        "opponent moved — your move"
    } else {
        "move played — waiting for opponent"
    });
}

fn sync_guest_clock(app: &App, white_ms: u64, black_ms: u64, turn: &str, running: bool) {
    let turn = if turn == "black" {
        crate::application::clock::Side::Black
    } else {
        crate::application::clock::Side::White
    };
    app.session.borrow_mut().sync_clock(
        Duration::from_millis(white_ms),
        Duration::from_millis(black_ms),
        turn,
        running,
    );
    let session = app.session.borrow();
    app.clock_display
        .update(&session, app.flipped.get(), app.time_control.get());
}

pub(super) fn handle_clock_tick(app: &Rc<App>) -> bool {
    let active = app.online.borrow().active.clone();
    let Some(active) = active else { return false };
    if !active.is_host {
        // The guest follows the host's ClockSync messages.
        return true;
    }
    let (side, timed_out, snapshot, turn, running) = {
        let mut session = app.session.borrow_mut();
        if session.clock().is_none() {
            return true;
        }
        if !session.clock().is_some_and(|clock| clock.is_running()) {
            return true;
        }
        let side = session.clock().expect("clock present").turn();
        let result = session
            .clock_mut()
            .expect("clock present")
            .tick(Duration::from_secs(1));
        if result.is_err() {
            session.timeout(side);
        }
        let outcome_expired = result.is_err();
        let snapshot = session.clock().expect("clock present").snapshot();
        let turn = session.clock().expect("clock present").turn();
        let running = session.clock().expect("clock present").is_running();
        app.clock_display
            .update(&session, app.flipped.get(), app.time_control.get());
        (side, outcome_expired, snapshot, turn, running)
    };
    if timed_out {
        finish_host(app, "timeout");
    } else {
        let _ = side;
        active.peer.send(OnlineMessage::ClockSync {
            id: active.id.clone(),
            white_ms: snapshot.white.as_millis() as u64,
            black_ms: snapshot.black.as_millis() as u64,
            turn: if turn == crate::application::clock::Side::White {
                "white"
            } else {
                "black"
            }
            .to_owned(),
            running,
        });
    }
    true
}

fn decline_incoming(app: &Rc<App>, conn_id: u64, id: &str, reason: &str) {
    olog!("decline_incoming conn={conn_id} id={id} reason={reason}");
    let peer = app
        .online
        .borrow_mut()
        .connections
        .remove(&conn_id)
        .map(|connection| connection.peer);
    if let Some(peer) = peer {
        peer.send(OnlineMessage::Decline {
            id: id.to_owned(),
            reason: Some(reason.to_owned()),
        });
        peer.close();
    }
    app.online
        .borrow_mut()
        .challenges
        .retain(|challenge| challenge.conn_id != conn_id);
    app.online.borrow_mut().dirty = true;
}

fn start_guest(app: &Rc<App>, conn_id: u64, message: OnlineMessage) {
    let (peer, remote_address, id, variant, control, start_fen, white, black, host_is_white) =
        match message {
            OnlineMessage::Start {
                id,
                variant,
                time_control,
                start_fen,
                white,
                black,
                host_is_white,
            } => {
                let Some(variant) = OnlineVariant::from_key(&variant) else {
                    app.status.set_text("online game: unknown variant");
                    return;
                };
                let Some(control) = TimeControl::from_key(&time_control) else {
                    app.status.set_text("online game: invalid time control");
                    return;
                };
                let connection = app.online.borrow_mut().connections.remove(&conn_id);
                let Some(connection) = connection else { return };
                (
                    connection.peer,
                    connection.remote_address,
                    id,
                    variant,
                    control,
                    start_fen,
                    white,
                    black,
                    host_is_white,
                )
            }
            _ => return,
        };
    let local_is_white = !host_is_white;
    if let Err(error) =
        setup_online_session(app, variant, control, start_fen.as_deref(), local_is_white)
    {
        app.status.set_text(&format!("online game: {error}"));
        peer.close();
        return;
    }
    {
        let mut state = app.online.borrow_mut();
        state.active = Some(ActiveGame {
            conn_id,
            id: id.clone(),
            peer,
            remote_address,
            is_host: false,
            local_is_white,
            white: white.clone(),
            black: black.clone(),
            variant,
            time_control: control,
        });
        state.status = "online game started".to_owned();
        state.dirty = true;
    }
    olog!("guest game started {}", session_summary(app));
    show_online_game_view(app);
    app.refresh();
    app.status.set_text(&format!(
        "online game started — you play {}, opponent {}",
        side_label(local_is_white),
        if local_is_white { &black } else { &white }
    ));
    refresh_online_ui(app);
}

fn handle_message(app: &Rc<App>, conn_id: u64, message: OnlineMessage) {
    olog!(
        "handle conn={conn_id} {} {}",
        describe_message(&message),
        active_summary(app)
    );
    let active = app.online.borrow().active.clone();
    if let Some(active) = active
        && active.conn_id == conn_id
    {
        match message {
            OnlineMessage::MoveIntent { id, uci, .. } => {
                if active.is_host && id == active.id {
                    handle_host_move_intent(app, &id, &uci);
                }
            }
            OnlineMessage::MoveApplied {
                id,
                uci,
                white_ms,
                black_ms,
                turn,
                ..
            } => {
                if !active.is_host && id == active.id {
                    handle_move_applied(app, &id, &uci, white_ms, black_ms, &turn);
                }
            }
            OnlineMessage::MoveRejected { reason, .. } => {
                if !active.is_host {
                    app.status.set_text(&format!("move rejected: {reason}"));
                }
            }
            OnlineMessage::ClockSync {
                id,
                white_ms,
                black_ms,
                turn,
                running,
            } => {
                if !active.is_host && id == active.id {
                    sync_guest_clock(app, white_ms, black_ms, &turn, running);
                }
            }
            OnlineMessage::Resign { id } => {
                if id != active.id {
                    return;
                }
                if active.is_host {
                    let result = local_win_result(active.local_is_white);
                    app.session.borrow_mut().finish_with(result);
                    finish_host(app, "resignation");
                } else {
                    let result = local_win_result(active.local_is_white);
                    finish_guest(app, result, "resignation");
                }
            }
            OnlineMessage::GameOver { id, result, reason }
                if !active.is_host && id == active.id =>
            {
                finish_guest(app, &result, &reason);
            }
            OnlineMessage::Chat { text, .. } => {
                if let Some(address) = active.remote_address.clone() {
                    handle_incoming_chat(app, &address, &text);
                }
            }
            _ => {}
        }
        return;
    }

    let connection = app.online.borrow().connections.get(&conn_id).cloned();
    let Some(connection) = connection else { return };

    match message {
        OnlineMessage::Hello {
            version,
            nickname,
            address,
        } => {
            if let Some(connection) = app.online.borrow_mut().connections.get_mut(&conn_id) {
                connection.remote_version = Some(version);
                connection.remote_nickname = Some(nickname);
                connection.remote_address = Some(address);
            }
        }
        OnlineMessage::Challenge {
            id,
            variant,
            time_control,
            color,
        } => {
            if app.online.borrow().active.is_some() {
                decline_incoming(app, conn_id, &id, "busy");
                return;
            }
            let (version, nickname, address) = (
                connection.remote_version,
                connection.remote_nickname.clone().unwrap_or_default(),
                connection.remote_address.clone().unwrap_or_default(),
            );
            if version != Some(PROTOCOL_VERSION) || nickname.is_empty() {
                decline_incoming(app, conn_id, &id, "incompatible client");
                return;
            }
            let Some(variant) = OnlineVariant::from_key(&variant) else {
                decline_incoming(app, conn_id, &id, "unsupported variant");
                return;
            };
            let Some(time_control) = TimeControl::from_key(&time_control) else {
                decline_incoming(app, conn_id, &id, "invalid time control");
                return;
            };
            let contact = app
                .online
                .borrow()
                .store
                .as_ref()
                .and_then(|store| store.contact_for_address(&address))
                .map(|contact| contact.nickname.clone());
            olog!(
                "incoming challenge conn={conn_id} id={id} from={nickname} variant={:?}",
                variant
            );
            let challenge = ChallengeEntry {
                conn_id,
                id: id.clone(),
                nickname: nickname.clone(),
                contact,
                variant,
                time_control,
                color: if color == "black" { "black" } else { "white" }.to_owned(),
            };
            {
                let mut state = app.online.borrow_mut();
                if let Some(connection) = state.connections.get_mut(&conn_id) {
                    connection.challenge_id = Some(id.clone());
                }
                state.challenges.push(challenge);
                state.status = format!("incoming challenge from {nickname}");
                state.dirty = true;
            }
            refresh_online_ui(app);
        }
        OnlineMessage::Accept { id } => {
            let mut state = app.online.borrow_mut();
            if let Some(connection) = state.connections.get_mut(&conn_id)
                && connection.challenge_id.as_deref() == Some(&id)
            {
                let name = connection
                    .pending_outgoing
                    .as_ref()
                    .map(|pending| pending.contact_nickname.clone())
                    .unwrap_or_else(|| "opponent".to_owned());
                state.status = format!("{name} accepted — waiting for game start…");
                state.dirty = true;
            }
        }
        OnlineMessage::Decline { id, reason } => {
            let peer = app
                .online
                .borrow_mut()
                .connections
                .remove(&conn_id)
                .map(|connection| connection.peer);
            let message = reason.unwrap_or_else(|| "declined".to_owned());
            if let Some(peer) = peer {
                peer.close();
            }
            let mut state = app.online.borrow_mut();
            state.status = format!("challenge declined: {message}");
            state.dirty = true;
            let _ = id;
            drop(state);
            refresh_online_ui(app);
        }
        OnlineMessage::Start { .. } => start_guest(app, conn_id, message),
        OnlineMessage::Chat { text, .. } => {
            if let Some(address) = connection.remote_address.clone() {
                handle_incoming_chat(app, &address, &text);
            }
        }
        _ => {}
    }
}

fn handle_incoming_chat(app: &Rc<App>, address: &str, text: &str) {
    let text = text.trim();
    if text.is_empty() || text.len() > crate::application::online::MAX_CHAT_BYTES {
        return;
    }
    olog!(
        "incoming chat from={} len={}",
        super::online::middle_address(address),
        text.len()
    );
    record_chat(app, address, false, text);
    super::messages::refresh_messages_ui(app);
}

fn handle_disconnect(app: &Rc<App>, conn_id: u64, reason: String) {
    olog!(
        "disconnect conn={conn_id} reason={reason} {}",
        active_summary(app)
    );
    let active = app.online.borrow().active.clone();
    if let Some(active) = active
        && active.conn_id == conn_id
    {
        let result = local_win_result(active.local_is_white);
        app.session.borrow_mut().finish_with(result);
        record_online_game(app, &active);
        {
            let mut state = app.online.borrow_mut();
            state.active = None;
            state.status = format!("opponent disconnected: {reason}");
            state.dirty = true;
        }
        app.refresh();
        let message = format!("opponent disconnected: {reason}");
        app.status.set_text(&message);
        refresh_online_ui(app);
        return;
    }
    let connection = app.online.borrow_mut().connections.remove(&conn_id);
    if let Some(connection) = connection {
        let mut state = app.online.borrow_mut();
        state
            .challenges
            .retain(|challenge| challenge.conn_id != conn_id);
        if connection.pending_outgoing.is_some() {
            state.status = format!("challenge failed: {reason}");
        } else {
            state.status = format!("connection closed: {reason}");
        }
        state.dirty = true;
    }
}

pub(super) fn poll_online_events(app: &Rc<App>) {
    let events: Vec<OnlineEvent> = {
        let state = app.online.borrow();
        let mut events = Vec::new();
        while let Ok(event) = state.event_rx.try_recv() {
            events.push(event);
        }
        events
    };
    for event in events {
        match event {
            OnlineEvent::ServerReady => {
                olog!("server ready");
                let mut state = app.online.borrow_mut();
                if state.starting {
                    state.starting = false;
                    state.online = true;
                    let nickname = state
                        .store
                        .as_ref()
                        .and_then(|store| store.identity())
                        .map(|identity| identity.nickname.clone())
                        .unwrap_or_else(|| "you".to_owned());
                    state.status = format!("online as {nickname}");
                    state.dirty = true;
                }
            }
            OnlineEvent::ServerFailed(error) => {
                olog!("server failed: {error}");
                let mut state = app.online.borrow_mut();
                if state.starting || state.online {
                    state.starting = false;
                    state.online = false;
                    state.status = error;
                    state.dirty = true;
                }
            }
            OnlineEvent::IncomingOpened { id, peer } => {
                app.online.borrow_mut().connections.insert(
                    id,
                    Connection {
                        peer,
                        remote_version: None,
                        remote_nickname: None,
                        remote_address: None,
                        challenge_id: None,
                        pending_outgoing: None,
                    },
                );
            }
            OnlineEvent::PeerMessage { id, message } => {
                handle_message(app, id, message);
            }
            OnlineEvent::PeerDisconnected { id, reason } => {
                handle_disconnect(app, id, reason);
            }
            OnlineEvent::IdentityGenerated(result) => {
                let mut state = app.online.borrow_mut();
                state.generating = false;
                match result {
                    Ok(identity) => {
                        if let Some(store) = state.store.as_mut() {
                            let _ = store.set_identity(Some(identity));
                        }
                        state.status = "identity generated".to_owned();
                    }
                    Err(error) => {
                        state.status = format!("identity generation failed: {error}");
                    }
                }
                state.dirty = true;
            }
        }
    }
    let dirty = {
        let mut state = app.online.borrow_mut();
        let dirty = state.dirty;
        state.dirty = false;
        dirty
    };
    if dirty {
        refresh_online_ui(app);
    }
}

pub(super) fn shutdown_online(app: &Rc<App>) {
    let (stop, peers) = {
        let mut state = app.online.borrow_mut();
        state.online = false;
        state.starting = false;
        let mut peers: Vec<Peer> = state
            .connections
            .drain()
            .map(|(_, connection)| connection.peer)
            .collect();
        if let Some(active) = state.active.take() {
            peers.push(active.peer);
        }
        state.challenges.clear();
        (state.server_stop.take(), peers)
    };
    if let Some(stop) = stop {
        stop.store(true, Ordering::Relaxed);
    }
    for peer in peers {
        peer.close();
    }
}
