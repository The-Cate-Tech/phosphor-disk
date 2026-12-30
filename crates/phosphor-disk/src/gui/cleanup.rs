// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The cleanup list. Nothing here is ticked beforehand and there is no "clean all":
//! each one is its own question, with the exact command in it.

use crate::window::{clear, dot, page, text, Window};
use crate::{drives, work};
use adw::prelude::*;
use disk_core::cleanup::{trashes, Item, Job, Risk};
use drive_health::{size, Real};
use phosphor_disk::runner;
use phosphor_disk::text::tame;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct Cleanup {
    pub page: gtk::ScrolledWindow,
    inside: gtk::Box,
    busy: Cell<bool>,
    done: Cell<bool>,
    items: RefCell<Vec<Item>>,
    /// What the last cleanup did, shown until the next one.
    last: RefCell<Option<(Job, String, bool)>>,
}

impl Cleanup {
    pub fn new() -> Rc<Cleanup> {
        let inside = gtk::Box::new(gtk::Orientation::Vertical, 14);
        Rc::new(Cleanup {
            page: page(&inside),
            inside,
            busy: Cell::new(false),
            done: Cell::new(false),
            items: RefCell::default(),
            last: RefCell::default(),
        })
    }

    pub fn first(self: &Rc<Self>, w: &Rc<Window>) {
        if !self.done.get() {
            self.measure(w);
        }
    }

    pub fn unstick(&self) {
        self.busy.set(false);
        self.done.set(false);
        clear(&self.inside);
    }

    pub fn measure(self: &Rc<Self>, w: &Rc<Window>) {
        if self.busy.replace(true) {
            return;
        }
        if !self.done.get() {
            clear(&self.inside);
            self.inside.append(
                &adw::StatusPage::builder()
                    .title("Measuring\u{2026}")
                    .description("Looking at what could go. Nothing is deleted.")
                    .vexpand(true)
                    .build(),
            );
        }
        let (me, w) = (self.clone(), w.clone());
        work(runner::measure, move |v| {
            me.busy.set(false);
            me.done.set(true);
            *me.items.borrow_mut() = v;
            me.fill(&w);
        });
    }

    fn fill(self: &Rc<Self>, w: &Rc<Window>) {
        clear(&self.inside);
        let items = self.items.borrow().clone();
        // Your own files aren't "waste", so they don't count towards the promise.
        let sum: u64 = items.iter().filter(|i| i.job.risk() != Risk::Yours).filter_map(|i| i.frees.as_ref().ok()).sum();
        let head = if sum > 0 { format!("About {} can go", size(sum)) } else { "Nothing that needs cleaning".into() };
        self.inside.append(&text(&head, "title-2"));
        self.inside.append(&text("Each one is asked separately, and nothing is deleted until you say yes.", "dim-label"));
        for i in &items {
            self.inside.append(&self.one(w, i));
        }
    }

    fn one(self: &Rc<Self>, w: &Rc<Window>, i: &Item) -> gtk::Box {
        let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
        b.add_css_class("sheet");
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let t = text(i.job.title(), "row-title");
        t.set_hexpand(true);
        top.append(&t);
        let (n, class) = match &i.frees {
            Ok(0) => ("Nothing to clean".into(), "dim-label"),
            Ok(n) => (size(*n), "good"),
            Err(_) => ("Can't tell".into(), "dim-label"),
        };
        top.append(&text(&n, class));
        b.append(&top);
        if let Some((_, said, worked)) = self.last.borrow().as_ref().filter(|l| l.0 == i.job) {
            let r = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            r.append(&dot(if *worked { "fine" } else { "problem" }));
            r.append(&text(&tame(said), ""));
            b.append(&r);
        }
        if let Err(e) = &i.frees {
            b.append(&text(&tame(e), "dim-label"));
        }
        if !i.something() {
            return b;
        }
        b.append(&text(i.job.what(), ""));
        if !i.names.is_empty() {
            b.append(&text(&tame(&i.names.join(", ")), "caption dim-label"));
        }
        b.append(&text(i.job.lasting(), "dim-label"));
        b.append(&text(&i.line, "code block command"));
        let bar = gtk::Box::builder().spacing(8).halign(gtk::Align::End).build();
        let copy = gtk::Button::builder().icon_name("edit-copy-symbolic").tooltip_text("Copy the command").build();
        let (w1, line) = (w.clone(), i.line.clone());
        copy.connect_clicked(move |_| w1.copy(&line));
        bar.append(&copy);
        if i.job == Job::EmptyTrash {
            let look = gtk::Button::with_label("Look through it");
            let w1 = w.clone();
            look.connect_clicked(move |_| match trashes(&Real).into_iter().next() {
                Some(t) => drives::files(&w1, &t.join("files")),
                None => w1.say("The Trash couldn't be found."),
            });
            bar.append(&look);
        }
        let go = gtk::Button::with_label(if i.job.risk() == Risk::Yours { "Empty\u{2026}" } else { "Clean\u{2026}" });
        go.set_sensitive(!w.changing.get());
        let (me, w1, i) = (self.clone(), w.clone(), i.clone());
        go.connect_clicked(move |_| me.ask(&w1, &i));
        bar.append(&go);
        b.append(&bar);
        b
    }

    fn ask(self: &Rc<Self>, w: &Rc<Window>, i: &Item) {
        let mine = i.job.risk() == Risk::Yours;
        let title = if mine {
            "Delete everything in the Trash?".to_string()
        } else {
            format!("Clean up {}?", i.job.title().to_lowercase().replace("flatpak", "Flatpak"))
        };
        let d = adw::AlertDialog::new(
            Some(&title),
            Some(&format!("{} Frees about {}. This runs:", i.job.lasting(), size(*i.frees.as_ref().unwrap_or(&0)))),
        );
        d.set_extra_child(Some(&text(&i.line, "code block command")));
        d.add_response("no", "Cancel");
        d.add_response("go", if mine { "Delete for good" } else { "Clean up" });
        d.set_response_appearance("go", if mine { adw::ResponseAppearance::Destructive } else { adw::ResponseAppearance::Suggested });
        d.set_default_response(Some("no"));
        d.set_close_response("no");
        let (me, w1, job) = (self.clone(), w.clone(), i.job);
        d.connect_response(Some("go"), move |_, _| me.run(&w1, job));
        d.present(Some(&w.win));
    }

    fn run(self: &Rc<Self>, w: &Rc<Window>, job: Job) {
        if w.changing.replace(true) {
            return;
        }
        *self.last.borrow_mut() = Some((job, "Working\u{2026} This can take a few minutes. Don't switch the PC off.".into(), true));
        self.fill(w);
        let (me, w) = (self.clone(), w.clone());
        work(
            move || runner::clean(job, false),
            move |r| {
                w.changing.set(false);
                let (said, worked) = match r {
                    Ok(d) if d.worked => (format!("Done. {} freed.", size(d.freed)), true),
                    Ok(d) => (format!("It reported an error: {}", d.output.trim().lines().last().unwrap_or("")), false),
                    Err(e) => (e, false),
                };
                *me.last.borrow_mut() = Some((job, said, worked));
                me.fill(&w);
                me.measure(&w);
                // How full the drives are has changed too.
                if worked {
                    w.look();
                }
            },
        );
    }
}
