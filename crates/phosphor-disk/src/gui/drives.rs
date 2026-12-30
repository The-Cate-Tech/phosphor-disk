// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The drives: a card for each, and a page with everything about one.

use crate::window::{dot, page, text, Window};
use adw::prelude::*;
use drive_health::{size, Kind, Level};
use gtk::{gio, glib};
use phosphor_disk::text::tame;
use phosphor_disk::view::{level, trim, Card};
use std::path::Path;
use std::rc::Rc;

fn bar(part: f64) -> gtk::ProgressBar {
    let b = gtk::ProgressBar::builder().fraction(part.clamp(0.0, 1.0)).hexpand(true).valign(gtk::Align::Center).build();
    b.add_css_class("bar");
    if part > 0.9 {
        b.add_css_class("full");
    }
    b
}

fn plain(b: &gtk::Box, s: &str, class: &str) {
    b.append(&text(&tame(s), class));
}

pub fn fill(w: &Rc<Window>, into: &gtk::Box, cards: &[Card]) {
    let flow = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .homogeneous(true)
        .min_children_per_line(1)
        .max_children_per_line(2)
        .column_spacing(14)
        .row_spacing(14)
        .build();
    for c in cards {
        let b = card(w, c);
        flow.append(&b);
        // The button inside is what gets the focus, not the cell around it.
        if let Some(p) = b.parent() {
            p.set_focusable(false);
        }
    }
    into.append(&flow);
}

fn card(w: &Rc<Window>, c: &Card) -> gtk::Button {
    let (class, word) = level(c.verdict.level);
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    top.append(&dot(class));
    let name = text(&tame(&c.drive.title()), "row-title");
    name.set_hexpand(true);
    top.append(&name);
    let l = text(word, &format!("level {class}"));
    l.set_wrap(false);
    top.append(&l);
    b.append(&top);
    plain(&b, &format!("{}. {}. {}", c.about(), c.drive.name, c.drive.role()), "dim-label");
    if c.verdict.level != Level::Good {
        plain(&b, &c.verdict.line, "");
    }
    let facts = c.facts(&w.settings.borrow());
    if !facts.is_empty() {
        let g = gtk::Grid::builder().column_spacing(16).row_spacing(2).build();
        for (i, (k, v)) in facts.iter().enumerate() {
            g.attach(&text(k, "caption dim-label"), 0, i as i32, 1, 1);
            g.attach(&text(v, "caption"), 1, i as i32, 1, 1);
        }
        b.append(&g);
    }
    if let Some((used, room)) = c.drive.space() {
        b.append(&bar(used as f64 / room as f64));
        let shared = c.drive.shared();
        let with = if shared.is_empty() { String::new() } else { format!(", together with {}", shared.join(" and ")) };
        plain(&b, &format!("{} of {} used{with}", size(used), size(room)), "caption");
    }
    if let Some(n) = c.note() {
        plain(&b, &n, "caption dim-label");
    }
    let btn = gtk::Button::builder().child(&b).build();
    btn.add_css_class("card-button");
    btn.add_css_class(class);
    btn.update_property(&[gtk::accessible::Property::Label(&format!("{}, {}. {}", c.drive.title(), word.to_lowercase(), c.verdict.line))]);
    let (w, c) = (w.clone(), c.clone());
    btn.connect_clicked(move |_| open(&w, &c));
    btn
}

fn section(b: &gtk::Box, title: &str) -> gtk::ListBox {
    let t = text(title, "section");
    t.set_margin_top(10);
    b.append(&t);
    let l = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
    l.add_css_class("boxed-list");
    b.append(&l);
    l
}

fn row(title: &str, sub: &str, value: &str) -> adw::ActionRow {
    let r = adw::ActionRow::builder().title(glib::markup_escape_text(&tame(title))).subtitle(glib::markup_escape_text(&tame(sub))).build();
    if !value.is_empty() {
        let v = text(&tame(value), "");
        v.set_wrap(false);
        r.add_suffix(&v);
    }
    r
}

fn open(w: &Rc<Window>, c: &Card) {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let (class, word) = level(c.verdict.level);
    plain(&b, &c.drive.title(), "title-2");
    plain(&b, &format!("{}. {}. {}", c.about(), c.drive.path, c.drive.role()), "dim-label");
    let sheet = gtk::Box::new(gtk::Orientation::Vertical, 10);
    sheet.add_css_class("sheet");
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    head.append(&dot(class));
    let l = text(word, &format!("level {class}"));
    l.set_wrap(false);
    head.append(&l);
    sheet.append(&head);
    if c.verdict.notes.is_empty() {
        plain(&sheet, &c.verdict.line, "big");
        plain(
            &sheet,
            match c.verdict.level {
                Level::Good => "It passes its own check, and none of the numbers that usually come before a failure stand out. Drives can still fail without warning, so keep a backup.",
                _ => "That doesn't mean something is wrong. It means Disk can't see how it's doing, so keep a backup.",
            },
            "",
        );
    }
    for n in &c.verdict.notes {
        plain(&sheet, &n.title, "big");
        plain(&sheet, &n.what, "");
    }
    if c.verdict.level <= Level::Watch && Path::new("/usr/bin/phosphor-rewind").exists() {
        let r = gtk::Button::builder().label("Back up with Phosphor Rewind").halign(gtk::Align::Start).build();
        r.add_css_class("suggested-action");
        let w1 = w.clone();
        r.connect_clicked(move |_| {
            if std::process::Command::new("/usr/bin/phosphor-rewind").spawn().is_err() {
                w1.say("Phosphor Rewind didn't start.");
            }
        });
        sheet.append(&r);
    }
    b.append(&sheet);

    let facts = c.facts(&w.settings.borrow());
    if !facts.is_empty() {
        let l = section(&b, "AT A GLANCE");
        facts.iter().for_each(|(k, v)| l.append(&row(k, "", v)));
        if c.reading().is_some_and(|r| r.kind != Kind::Hdd) {
            l.append(&rating(w, c));
        }
    }
    if !c.drive.volumes.is_empty() {
        let l = section(&b, "WHAT'S ON IT");
        for v in &c.drive.volumes {
            let mut sub = vec![if v.at.is_empty() { "not attached".into() } else { v.at.join(", ") }];
            if !v.with.is_empty() {
                sub.push(format!("spread over {} too, so if either fails, all of it is lost unless it's mirrored", v.with.join(" and ")));
            }
            let value = match (v.used, v.room) {
                (Some(u), Some(r)) => format!("{} of {}", size(u), size(r)),
                _ => size(v.size),
            };
            let r = row(if v.label.is_empty() { &v.name } else { &v.label }, &sub.join(". "), &value);
            if let Some(at) = v.at.iter().find(|a| a.starts_with('/')).filter(|a| *a != "/boot" && *a != "/boot/efi") {
                let s = gtk::Button::builder().label("What fills it").valign(gtk::Align::Center).build();
                let (w1, at) = (w.clone(), at.clone());
                s.connect_clicked(move |_| {
                    w1.nav.pop_to_tag("main");
                    w1.map.show(&w1, Path::new(&at));
                    w1.stack.set_visible_child_name("space");
                });
                r.add_suffix(&s);
            }
            l.append(&r);
        }
    }
    let numbers = c.numbers();
    if !numbers.is_empty() {
        let l = section(&b, "THE DRIVE'S OWN NUMBERS");
        numbers.iter().for_each(|(k, v, what)| l.append(&row(k, what, v)));
        if let Some(n) = c.note() {
            plain(&b, &n, "caption dim-label");
        }
    }
    let v = adw::ToolbarView::new();
    v.add_top_bar(&adw::HeaderBar::new());
    v.set_content(Some(&page(&b)));
    w.nav.push(&adw::NavigationPage::builder().title(tame(&c.drive.title())).child(&v).build());
}

/// The maker's rating isn't in the drive, and Disk doesn't guess it.
fn rating(w: &Rc<Window>, c: &Card) -> adw::EntryRow {
    let had = c.rated(&w.settings.borrow()).map(trim).unwrap_or_default();
    let e = adw::EntryRow::builder().title("Rated for, in TB (\u{201c}TBW\u{201d} on the maker's website)").text(had).show_apply_button(true).build();
    e.set_input_purpose(gtk::InputPurpose::Number);
    let (w, key) = (w.clone(), c.key());
    e.connect_apply(move |e| {
        let t = e.text().trim().trim_end_matches("TB").trim().replace(',', ".");
        let mut s = w.settings.borrow_mut();
        match t.parse::<f64>() {
            _ if t.is_empty() => drop(s.rated.remove(&key)),
            Ok(n) if n > 0.0 && n < 1e6 => drop(s.rated.insert(key.clone(), n)),
            _ => {
                w.say("Type a number of terabytes, like 600.");
                return;
            }
        }
        s.save();
        drop(s);
        w.fill(None);
        w.say("Noted.");
    });
    e
}

/// Show a folder in Phosphor Files, or whichever file manager is used here.
pub fn files(w: &Rc<Window>, at: &Path) {
    if Path::new("/usr/bin/phosphor-fi").exists() && std::process::Command::new("/usr/bin/phosphor-fi").arg(at).spawn().is_ok() {
        return;
    }
    let w1 = w.clone();
    gtk::FileLauncher::new(Some(&gio::File::for_path(at))).launch(Some(&w.win), gio::Cancellable::NONE, move |r| {
        if let Err(e) = r {
            w1.say(&format!("That folder didn't open: {e}"));
        }
    });
}
