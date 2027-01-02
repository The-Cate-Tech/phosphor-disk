// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Settings, what was cleaned, and the small print.

use crate::theme::LOOKS;
use crate::update_check;
use crate::window::{text, Window};
use crate::work;
use adw::prelude::*;
use drive_health::size;
use gtk::glib;
use phosphor_disk::text::when;
use phosphor_disk::{runner, APP_ID, BYLINE, HOME_PAGE, VERSION};
use std::cell::Cell;
use std::rc::Rc;

/// A dialog with a header bar; returns the box to fill.
fn sheet(title: &str, width: i32) -> (adw::Dialog, gtk::Box) {
    let inside = gtk::Box::new(gtk::Orientation::Vertical, 14);
    for f in [gtk::Box::set_margin_start, gtk::Box::set_margin_end, gtk::Box::set_margin_bottom] {
        f(&inside, 20);
    }
    let v = adw::ToolbarView::new();
    v.add_top_bar(&adw::HeaderBar::new());
    v.set_content(Some(
        &gtk::ScrolledWindow::builder().child(&inside).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).build(),
    ));
    (adw::Dialog::builder().title(title).child(&v).content_width(width).build(), inside)
}

fn rows() -> gtk::ListBox {
    let l = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
    l.add_css_class("boxed-list");
    l
}

fn row(title: &str, sub: &str) -> adw::ActionRow {
    adw::ActionRow::builder().title(glib::markup_escape_text(title)).subtitle(glib::markup_escape_text(sub)).build()
}

pub fn cleaned(w: &Rc<Window>) {
    let (d, b) = sheet("What was cleaned", 560);
    let all = runner::cleaned();
    if all.is_empty() {
        b.append(&text("Nothing yet. Every cleanup you agree to is written down here.", "dim-label"));
    } else {
        let l = rows();
        for r in all.iter().take(200) {
            let how = if r.worked { format!("{} freed", size(r.freed)) } else { "reported an error".into() };
            l.append(&row(r.job.title(), &format!("{how}, {}", when(r.time))));
        }
        b.append(&l);
        b.append(&text("Kept only on this PC.", "caption dim-label"));
    }
    d.present(Some(&w.win));
}

pub fn settings(w: &Rc<Window>) {
    let (d, b) = sheet("Settings", 540);
    let l = rows();
    let names: Vec<&str> = LOOKS.iter().map(|l| l.1).collect();
    let look = adw::ComboRow::builder().title("Look").model(&gtk::StringList::new(&names)).build();
    look.set_selected(LOOKS.iter().position(|l| l.0 == w.settings.borrow().look).unwrap_or(0) as u32);
    let w1 = w.clone();
    look.connect_selected_notify(move |r| {
        let id = LOOKS[(r.selected() as usize).min(3)].0;
        w1.settings.borrow_mut().look = id.into();
        w1.settings.borrow().save();
        w1.themer.apply(id);
    });
    l.append(&look);

    let log = adw::SwitchRow::builder()
        .title("Note drive health once a day")
        .subtitle("Also when Disk isn't open. It's how Disk sees that something is getting worse. The numbers stay on this PC. Changing this needs an administrator's password.")
        .build();
    let state = runner::logging();
    log.set_active(state == Some(true));
    log.set_sensitive(state.is_some());
    let (w1, quiet) = (w.clone(), Rc::new(Cell::new(false)));
    log.connect_active_notify(move |r| {
        if quiet.get() {
            return;
        }
        let on = r.is_active();
        r.set_sensitive(false);
        let (r, w2, quiet) = (r.clone(), w1.clone(), quiet.clone());
        work(
            move || runner::set_logging(on, false),
            move |done| {
                r.set_sensitive(true);
                if let Err(e) = done {
                    quiet.set(true);
                    r.set_active(!on);
                    quiet.set(false);
                    w2.say(&e);
                }
            },
        );
    });
    l.append(&log);

    let link = adw::SwitchRow::builder()
        .title("Phosphor Link")
        .subtitle("Lets Phosphor Local AI read the drive list and the cleanup list, without serial numbers or your account name. It can't clean up or change anything.")
        .active(w.settings.borrow().link)
        .build();
    let w1 = w.clone();
    link.connect_active_notify(move |r| {
        w1.settings.borrow_mut().link = r.is_active();
        w1.settings.borrow().save();
    });
    l.append(&link);
    b.append(&l);
    b.append(&text("No telemetry, no account, no crash reports.", "caption dim-label"));
    d.present(Some(&w.win));
}

pub fn keys(w: &Rc<Window>) {
    let (d, b) = sheet("Keyboard shortcuts", 420);
    let l = rows();
    for (k, t) in [
        ("Alt+1, 2, 3", "Drives, Space, Cleanup"),
        ("Ctrl+R", "Look again"),
        ("Ctrl+O", "Measure another folder"),
        ("Alt+Up", "Up one folder in Space"),
        ("Ctrl+H", "What was cleaned"),
        ("Ctrl+,", "Settings"),
        ("Ctrl+Q", "Close"),
    ] {
        let r = row(t, "");
        r.add_suffix(&text(k, "dim-label code"));
        l.append(&r);
    }
    b.append(&l);
    d.present(Some(&w.win));
}

pub fn about(w: &Rc<Window>) {
    adw::AboutDialog::builder()
        .application_name("Phosphor Disk")
        .application_icon(APP_ID)
        .developer_name(BYLINE)
        .version(VERSION)
        .comments("Drive health in plain English, a map of what's using space, and cleanup that asks first. No telemetry, no account.")
        .website(HOME_PAGE)
        .issue_url(format!("{HOME_PAGE}/issues"))
        .copyright("\u{a9} 2026 Dennis Walter Godowsky")
        .license_type(gtk::License::Gpl30)
        .build()
        .present(Some(&w.win));
}

/// The suite's rule: the button agrees with GNOME Software, because both ask the Phosphor
/// repository. It installs nothing and needs no password.
pub fn update_button(b: &gtk::Button) {
    let ready = Rc::new(Cell::new(false));
    b.connect_clicked(move |b| {
        if ready.get() {
            if !update_check::open_software() {
                b.set_label("In a terminal: sudo dnf upgrade phosphor-disk");
            }
            return;
        }
        b.set_sensitive(false);
        b.set_label("Asking the Phosphor repository\u{2026}");
        let (b, ready) = (b.clone(), ready.clone());
        work(check_updates, move |r| {
            b.set_sensitive(true);
            match r {
                Ok(None) => b.set_label(&format!("Phosphor Disk {VERSION}: the newest")),
                Ok(Some(v)) => {
                    b.set_label(&format!("{v} is ready. Open Software"));
                    ready.set(true);
                }
                Err(e) => b.set_label(&format!("Phosphor Disk {VERSION}: {e}")),
            }
        });
    });
}

fn check_updates() -> Result<Option<String>, String> {
    update_check::check("phosphor-disk")
}
