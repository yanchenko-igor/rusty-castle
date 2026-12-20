//! The Messages screen: chat history with peers and sending new lines.

use std::{cell::Cell, rc::Rc};

use gtk::prelude::*;
use gtk::{Orientation, ScrolledWindow};
use gtk4 as gtk;

use crate::adapters::online_store::ChatMessage;

use super::{App, online, section_label};

pub struct MessagesUi {
    updating: Cell<bool>,
    conversations_list: gtk::ListBox,
    messages_list: gtk::ListBox,
    messages_scroll: ScrolledWindow,
    empty_state: gtk::Label,
    empty_label: gtk::Label,
    peer_title: gtk::Label,
    peer_address: gtk::Label,
    peer_status: gtk::Label,
    composer: gtk::Entry,
    send: gtk::Button,
    clear: gtk::Button,
    composer_row: gtk::Box,
}

fn format_time(unix_seconds: u64) -> String {
    gtk::glib::DateTime::from_unix_local(unix_seconds as i64)
        .ok()
        .and_then(|time| time.format("%H:%M").ok())
        .map(|text| text.to_string())
        .unwrap_or_default()
}

pub(super) fn build_messages_screen(app: &Rc<App>) -> (gtk::Box, Rc<MessagesUi>) {
    let root = gtk::Box::new(Orientation::Horizontal, 20);
    root.set_hexpand(true);
    root.set_vexpand(true);
    root.set_margin_top(24);
    root.set_margin_bottom(24);
    root.set_margin_start(24);
    root.set_margin_end(24);

    let left = gtk::Box::new(Orientation::Vertical, 10);
    left.add_css_class("panel-card");
    left.set_width_request(300);
    left.set_vexpand(true);
    left.append(&section_label("CONVERSATIONS"));
    let conversations_list = gtk::ListBox::new();
    conversations_list.set_selection_mode(gtk::SelectionMode::Single);
    let conversations_scroll = ScrolledWindow::builder()
        .child(&conversations_list)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    left.append(&conversations_scroll);

    let right = gtk::Box::new(Orientation::Vertical, 10);
    right.add_css_class("panel-card");
    right.set_hexpand(true);
    right.set_vexpand(true);
    let peer_title = gtk::Label::new(Some("Select a conversation"));
    peer_title.set_xalign(0.0);
    peer_title.add_css_class("title-2");
    right.append(&peer_title);
    let peer_address = gtk::Label::new(None);
    peer_address.set_xalign(0.0);
    peer_address.add_css_class("monospace");
    peer_address.add_css_class("dim-label");
    right.append(&peer_address);
    let peer_status = gtk::Label::new(None);
    peer_status.set_xalign(0.0);
    peer_status.set_wrap(true);
    peer_status.add_css_class("dim-label");
    right.append(&peer_status);

    let messages_list = gtk::ListBox::new();
    messages_list.set_selection_mode(gtk::SelectionMode::None);
    let messages_scroll = ScrolledWindow::builder()
        .child(&messages_list)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .min_content_height(200)
        .build();
    right.append(&messages_scroll);
    let empty_state = gtk::Label::new(Some(
        "Select a conversation to start chatting with your opponent.",
    ));
    empty_state.set_halign(gtk::Align::Center);
    empty_state.set_valign(gtk::Align::Center);
    empty_state.set_vexpand(true);
    empty_state.set_wrap(true);
    empty_state.add_css_class("dim-label");
    empty_state.add_css_class("messages-empty");
    right.append(&empty_state);

    let empty_label = gtk::Label::new(Some("No messages yet."));
    empty_label.set_halign(gtk::Align::Center);
    empty_label.set_valign(gtk::Align::Center);
    empty_label.set_vexpand(true);
    empty_label.add_css_class("dim-label");
    empty_label.add_css_class("messages-empty");
    right.append(&empty_label);

    let composer_row = gtk::Box::new(Orientation::Horizontal, 8);
    let composer = gtk::Entry::builder()
        .placeholder_text("Write a message")
        .hexpand(true)
        .build();
    let send = gtk::Button::with_label("Send");
    send.add_css_class("primary");
    composer_row.append(&composer);
    composer_row.append(&send);
    right.append(&composer_row);
    let clear = gtk::Button::with_label("Clear conversation");
    clear.add_css_class("destructive-flat");
    right.append(&clear);

    root.append(&left);
    root.append(&right);

    let ui = Rc::new(MessagesUi {
        updating: Cell::new(false),
        conversations_list,
        messages_list,
        messages_scroll,
        empty_state,
        empty_label,
        peer_title,
        peer_address,
        peer_status,
        composer,
        send,
        clear,
        composer_row,
    });

    {
        let app = app.clone();
        let ui_for_signal = ui.clone();
        ui.conversations_list.connect_row_selected(move |_, row| {
            if ui_for_signal.updating.get() {
                return;
            }
            let Some(row) = row else { return };
            let peers = online::chat_peer_addresses(&app);
            let address = peers.get(row.index() as usize).cloned();
            if address.is_some() {
                online::select_chat_address(&app, address);
                refresh_messages_ui(&app);
            }
        });
    }
    {
        let app = app.clone();
        ui.send.connect_clicked(move |_| send_message(&app));
    }
    {
        let app = app.clone();
        ui.composer.connect_activate(move |_| send_message(&app));
    }
    {
        let app = app.clone();
        ui.clear.connect_clicked(move |_| clear_conversation(&app));
    }

    refresh_messages_ui_with(app, &ui);
    (root, ui)
}

pub(super) fn refresh_messages_ui(app: &Rc<App>) {
    let Some(ui) = app.messages_ui.borrow().clone() else {
        return;
    };
    refresh_messages_ui_with(app, &ui);
}

fn refresh_messages_ui_with(app: &Rc<App>, ui: &Rc<MessagesUi>) {
    let peers = online::chat_peer_addresses(app);
    let selected = online::selected_chat_address(app);
    let messages = selected
        .as_deref()
        .map(|address| online::chat_messages(app, address))
        .unwrap_or_default();
    let status = online::chat_status(app);

    ui.updating.set(true);
    while let Some(child) = ui.conversations_list.first_child() {
        ui.conversations_list.remove(&child);
    }
    for address in &peers {
        let row = gtk::ListBoxRow::new();
        let content = gtk::Box::new(Orientation::Vertical, 2);
        content.set_margin_top(5);
        content.set_margin_bottom(5);
        content.set_margin_start(6);
        content.set_margin_end(6);
        let label = online::chat_peer_label(app, address);
        let name = gtk::Label::new(Some(&label));
        name.set_xalign(0.0);
        name.add_css_class("title-3");
        content.append(&name);
        row.set_child(Some(&content));
        ui.conversations_list.append(&row);
    }
    if peers.is_empty() {
        let empty = gtk::Label::new(Some("No conversations yet."));
        empty.set_wrap(true);
        empty.set_xalign(0.0);
        empty.set_margin_top(10);
        empty.set_margin_bottom(10);
        empty.add_css_class("dim-label");
        ui.conversations_list.append(&empty);
    }
    let current = ui
        .conversations_list
        .selected_row()
        .map(|row| row.index() as usize);
    if let Some(index) = selected
        .as_ref()
        .and_then(|selected| peers.iter().position(|address| address == selected))
    {
        if current != Some(index)
            && let Some(row) = ui.conversations_list.row_at_index(index as i32)
        {
            ui.conversations_list.select_row(Some(&row));
        }
    } else if current.is_some() {
        ui.conversations_list.unselect_all();
    }

    while let Some(child) = ui.messages_list.first_child() {
        ui.messages_list.remove(&child);
    }
    for message in &messages {
        ui.messages_list.append(&message_row(message));
    }
    if !messages.is_empty() {
        let adjustment = ui.messages_scroll.vadjustment();
        gtk::glib::idle_add_local_once(move || {
            adjustment.set_value(adjustment.upper() - adjustment.page_size());
        });
    }
    ui.empty_label
        .set_visible(messages.is_empty() && selected.is_some());
    ui.messages_scroll.set_visible(selected.is_some());
    ui.empty_state.set_visible(selected.is_none());

    match selected {
        Some(ref address) => {
            ui.peer_title
                .set_text(&online::chat_peer_label(app, address));
            ui.peer_address.set_text(&online::middle_address(address));
            let reachable = online::chat_ready(app);
            let connected = online::chat_connected(app, address);
            ui.peer_status.set_text(if !status.is_empty() {
                &status
            } else if connected {
                "Connected — messages are delivered immediately."
            } else if reachable {
                "Online — sending a message opens a connection to this contact."
            } else {
                "Go online on the Identities screen to chat."
            });
            ui.composer_row.set_visible(true);
            ui.clear.set_visible(true);
            ui.composer.set_sensitive(true);
            ui.send.set_sensitive(true);
            ui.clear.set_sensitive(true);
        }
        None => {
            ui.peer_title.set_text("No conversations");
            ui.peer_address.set_text("");
            ui.peer_status
                .set_text("Go online on the Identities screen, then pick a contact to message.");
            ui.composer_row.set_visible(false);
            ui.clear.set_visible(false);
            ui.composer.set_sensitive(false);
            ui.send.set_sensitive(false);
            ui.clear.set_sensitive(false);
        }
    }
    ui.updating.set(false);

    online::select_chat_address(app, selected);
}

fn message_row(message: &ChatMessage) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    row.set_selectable(false);
    let outer = gtk::Box::new(Orientation::Vertical, 2);
    outer.set_halign(if message.from_me {
        gtk::Align::End
    } else {
        gtk::Align::Start
    });
    outer.set_margin_top(3);
    outer.set_margin_bottom(3);
    outer.set_margin_start(6);
    outer.set_margin_end(6);
    let bubble = gtk::Label::new(Some(&message.text));
    bubble.set_wrap(true);
    bubble.set_xalign(0.0);
    bubble.set_selectable(true);
    bubble.add_css_class(if message.from_me {
        "chat-bubble-me"
    } else {
        "chat-bubble-peer"
    });
    let time = gtk::Label::new(Some(&format_time(message.at)));
    time.set_xalign(if message.from_me { 1.0 } else { 0.0 });
    time.add_css_class("dim-label");
    time.add_css_class("chat-time");
    outer.append(&bubble);
    outer.append(&time);
    row.set_child(Some(&outer));
    row
}

fn send_message(app: &Rc<App>) {
    let Some(ui) = app.messages_ui.borrow().clone() else {
        return;
    };
    let text = ui.composer.text().trim().to_owned();
    if text.is_empty() {
        return;
    }
    let Some(address) = online::selected_chat_address(app) else {
        return;
    };
    if text.len() > crate::application::online::MAX_CHAT_BYTES {
        online::set_chat_status(
            app,
            format!(
                "message is longer than {} characters",
                crate::application::online::MAX_CHAT_BYTES
            ),
        );
        refresh_messages_ui(app);
        return;
    }
    let sent = online::send_chat(app, &address, &text);
    if sent {
        ui.composer.set_text("");
        refresh_messages_ui(app);
    }
}

fn clear_conversation(app: &Rc<App>) {
    let Some(address) = online::selected_chat_address(app) else {
        return;
    };
    online::clear_chat_conversation(app, &address);
    refresh_messages_ui(app);
}
