// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The map: every folder as a rectangle as large as what's in it. The list beside it
//! says the same thing for a keyboard or a screen reader.

use crate::theme::modern;
use crate::window::{text, Window};
use crate::{drives, work};
use adw::prelude::*;
use disk_core::space::{drive, scan, Node, Progress, Space, What};
use disk_core::treemap::{layout, Rect};
use drive_health::{count, size};
use gtk::{cairo, gdk, gio, glib};
use phosphor_disk::demo;
use phosphor_disk::text::tame;
use phosphor_disk::view::Card;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

pub struct Map {
    pub root: gtk::Box,
    pub split: gtk::Box,
    pages: gtk::Stack,
    choose: gtk::DropDown,
    places: RefCell<Vec<PathBuf>>,
    /// The list of places is being filled, which isn't someone choosing.
    quiet: Cell<bool>,
    crumbs: gtk::Box,
    up: gtk::Button,
    canvas: gtk::DrawingArea,
    list: gtk::ListBox,
    note: gtk::Label,
    counting: gtk::Label,
    wrong: adw::StatusPage,
    space: RefCell<Rc<Space>>,
    way: RefCell<Vec<usize>>,
    hot: Cell<Option<usize>>,
    running: RefCell<Option<Arc<Progress>>>,
    at: RefCell<Option<PathBuf>>,
    me: Weak<Map>,
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.is_absolute()).unwrap_or("/".into())
}

impl Map {
    pub fn new() -> Rc<Map> {
        Rc::new_cyclic(|me| {
            let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
            for f in [gtk::Box::set_margin_start, gtk::Box::set_margin_end, gtk::Box::set_margin_top, gtk::Box::set_margin_bottom] {
                f(&root, 14);
            }
            let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let choose = gtk::DropDown::from_strings(&[]);
            choose.set_tooltip_text(Some("Which drive or folder to look at"));
            bar.append(&choose);
            bar.append(
                &gtk::Button::builder()
                    .icon_name("folder-open-symbolic")
                    .tooltip_text("Choose another folder (Ctrl+O)")
                    .action_name("win.pick")
                    .build(),
            );
            bar.append(
                &gtk::Button::builder().icon_name("view-refresh-symbolic").tooltip_text("Measure again (Ctrl+R)").action_name("win.again").build(),
            );
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let up = gtk::Button::builder()
                .icon_name("go-up-symbolic")
                .tooltip_text("Up one folder (Alt+Up)")
                .action_name("win.up")
                .sensitive(false)
                .build();
            up.add_css_class("flat");
            line.append(&up);
            let crumbs = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            line.append(
                &gtk::ScrolledWindow::builder()
                    .child(&crumbs)
                    .vscrollbar_policy(gtk::PolicyType::Never)
                    .hscrollbar_policy(gtk::PolicyType::External)
                    .hexpand(true)
                    .build(),
            );

            let canvas = gtk::DrawingArea::builder()
                .hexpand(true)
                .vexpand(true)
                .content_width(280)
                .content_height(240)
                .has_tooltip(true)
                .overflow(gtk::Overflow::Hidden)
                .build();
            canvas.add_css_class("map");
            canvas.set_accessible_role(gtk::AccessibleRole::Img);
            canvas.update_property(&[gtk::accessible::Property::Label("Map of folder sizes. The list next to it has the same folders.")]);
            let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
            list.add_css_class("boxed-list");
            list.set_margin_start(2);
            list.set_margin_end(10);
            list.set_margin_top(2);
            list.set_margin_bottom(2);
            list.set_valign(gtk::Align::Start);
            let split = gtk::Box::builder().spacing(14).vexpand(true).build();
            split.append(&canvas);
            split.append(
                &gtk::ScrolledWindow::builder()
                    .child(&list)
                    .hscrollbar_policy(gtk::PolicyType::Never)
                    .width_request(300)
                    .min_content_height(150)
                    .build(),
            );
            let note = text("", "caption dim-label");
            let shown = gtk::Box::new(gtk::Orientation::Vertical, 10);
            shown.append(&line);
            shown.append(&split);
            shown.append(&note);

            let counting = text("", "dim-label");
            counting.set_halign(gtk::Align::Center);
            let stop = gtk::Button::builder().label("Stop").halign(gtk::Align::Center).action_name("win.stop").build();
            let b = gtk::Box::new(gtk::Orientation::Vertical, 14);
            b.append(&counting);
            b.append(&stop);
            let busy = adw::StatusPage::builder().title("Measuring\u{2026}").child(&b).vexpand(true).build();
            let wrong = adw::StatusPage::builder().title("Nothing to show").vexpand(true).build();
            let pages = gtk::Stack::new();
            pages.add_named(&wrong, Some("wrong"));
            pages.add_named(&busy, Some("busy"));
            pages.add_named(&shown, Some("shown"));
            root.append(&bar);
            root.append(&pages);
            Map {
                root,
                split,
                pages,
                choose,
                places: RefCell::default(),
                quiet: Cell::new(false),
                crumbs,
                up,
                canvas,
                list,
                note,
                counting,
                wrong,
                space: RefCell::default(),
                way: RefCell::default(),
                hot: Cell::new(None),
                running: RefCell::default(),
                at: RefCell::default(),
                me: me.clone(),
            }
        })
    }

    pub fn wire(&self, w: &Rc<Window>) {
        let (me, wk) = (self.me.clone(), Rc::downgrade(w));
        self.canvas.set_draw_func({
            let me = me.clone();
            move |_, c, x, y| {
                if let Some(m) = me.upgrade() {
                    let _ = m.draw(c, x as f64, y as f64);
                }
            }
        });
        let on = |name: &str, keys: &[&str], f: fn(&Rc<Map>, &Rc<Window>)| {
            let a = gio::SimpleAction::new(name, None);
            let (me, wk) = (me.clone(), wk.clone());
            a.connect_activate(move |_, _| {
                if let (Some(m), Some(w)) = (me.upgrade(), wk.upgrade()) {
                    f(&m, &w);
                }
            });
            w.win.add_action(&a);
            w.app.set_accels_for_action(&format!("win.{name}"), keys);
        };
        on("stop", &[], |m, _| m.stop());
        on("pick", &["<Ctrl>o"], |m, w| {
            let d = gtk::FileDialog::builder().title("Which folder?").build();
            let (m, w1) = (m.clone(), w.clone());
            d.select_folder(Some(&w.win), gio::Cancellable::NONE, move |r| {
                if let Some(p) = r.ok().and_then(|f| f.path()) {
                    w1.stack.set_visible_child_name("space");
                    m.show(&w1, &p);
                }
            });
        });
        let click = gtk::GestureClick::new();
        let m1 = me.clone();
        click.connect_released(move |_, _, x, y| {
            if let Some(m) = m1.upgrade() {
                if let Some(i) = m.under(x, y) {
                    m.enter(i);
                }
            }
        });
        self.canvas.add_controller(click);
        let motion = gtk::EventControllerMotion::new();
        let m1 = me.clone();
        motion.connect_motion(move |_, x, y| {
            if let Some(m) = m1.upgrade() {
                m.heat(m.under(x, y));
            }
        });
        let m1 = me.clone();
        motion.connect_leave(move |_| {
            if let Some(m) = m1.upgrade() {
                m.heat(None);
            }
        });
        self.canvas.add_controller(motion);
        let m1 = me.clone();
        self.canvas.connect_query_tooltip(move |_, x, y, _, tip| {
            let Some(m) = m1.upgrade() else { return false };
            let (Some(i), s) = (m.under(x as f64, y as f64), m.space.borrow().clone()) else { return false };
            let Some(n) = s.tree.down(&m.way.borrow()).and_then(|n| n.children.get(i)) else { return false };
            tip.set_text(Some(&format!("{}\n{}", tame(&n.name), size(n.size))));
            true
        });
        let m1 = me.clone();
        self.list.connect_row_activated(move |_, r| {
            if let Some(m) = m1.upgrade() {
                m.enter(r.index().max(0) as usize);
            }
        });
        self.choose.connect_selected_notify(move |d| {
            let (Some(m), Some(w)) = (me.upgrade(), wk.upgrade()) else { return };
            let p = m.places.borrow().get(d.selected() as usize).cloned();
            if let Some(p) = p.filter(|_| !m.quiet.get()) {
                m.show(&w, &p);
            }
        });
    }

    /// Home, the system, and every attached drive.
    pub fn places(&self, cards: &[Card]) {
        let mut v = vec![home(), PathBuf::from("/")];
        for a in cards.iter().flat_map(|c| &c.drive.volumes).filter_map(|v| v.at.iter().find(|a| a.starts_with('/'))) {
            let p = PathBuf::from(a);
            if !v.contains(&p) && !a.starts_with("/boot") {
                v.push(p);
            }
        }
        if let Some(a) = self.at.borrow().clone().filter(|a| !v.contains(a)) {
            v.push(a);
        }
        self.names(v);
    }

    fn names(&self, v: Vec<PathBuf>) {
        let h = home();
        let names: Vec<String> = v
            .iter()
            .map(|p| {
                if *p == h {
                    "Your home folder".into()
                } else if p == Path::new("/") {
                    "The system drive".into()
                } else {
                    tame(&p.to_string_lossy())
                }
            })
            .collect();
        self.quiet.set(true);
        self.choose.set_model(Some(&gtk::StringList::new(&names.iter().map(String::as_str).collect::<Vec<_>>())));
        let at = self.at.borrow().clone().unwrap_or(h);
        self.choose.set_selected(v.iter().position(|p| *p == at).unwrap_or(0) as u32);
        *self.places.borrow_mut() = v;
        self.quiet.set(false);
    }

    /// The first time this page is opened, start with the home folder.
    pub fn first(&self, w: &Rc<Window>) {
        if self.at.borrow().is_none() {
            self.show(w, &home());
        }
    }

    pub fn again(&self, w: &Rc<Window>) {
        let at = self.at.borrow().clone().unwrap_or_else(home);
        self.show(w, &at);
    }

    pub fn stop(&self) {
        if let Some(p) = self.running.borrow().as_ref() {
            p.stop.store(true, Ordering::Relaxed);
        }
    }

    pub fn unstick(&self) {
        *self.running.borrow_mut() = None;
        self.say("Nothing to show", "Press Ctrl+R to measure it.");
    }

    fn say(&self, title: &str, what: &str) {
        self.wrong.set_title(title);
        self.wrong.set_description(Some(&glib::markup_escape_text(what)));
        self.pages.set_visible_child_name("wrong");
    }

    pub fn show(&self, _w: &Rc<Window>, at: &Path) {
        self.stop();
        let p = Arc::new(Progress::default());
        *self.running.borrow_mut() = Some(p.clone());
        *self.at.borrow_mut() = Some(at.into());
        let mut places = self.places.borrow().clone();
        if !places.iter().any(|x| x == at) {
            places.push(at.into());
        }
        self.names(places);
        self.counting.set_label("");
        self.pages.set_visible_child_name("busy");
        let (me, watch) = (self.me.clone(), p.clone());
        glib::timeout_add_local(Duration::from_millis(150), move || {
            let Some(m) = me.upgrade() else { return glib::ControlFlow::Break };
            if !m.running.borrow().as_ref().is_some_and(|r| Arc::ptr_eq(r, &watch)) {
                return glib::ControlFlow::Break;
            }
            m.counting.set_label(&format!(
                "{} files, {} so far",
                count(watch.files.load(Ordering::Relaxed)),
                size(watch.bytes.load(Ordering::Relaxed))
            ));
            glib::ControlFlow::Continue
        });
        let (me, dir, mine) = (self.me.clone(), at.to_path_buf(), p.clone());
        work(
            move || {
                if demo::on() {
                    return Ok(Some(demo::space(&dir)));
                }
                // Folders can be nested thousands deep; the usual stack is too small for that.
                std::thread::Builder::new()
                    .stack_size(256 << 20)
                    .spawn(move || scan(&dir, &p))
                    .map_err(|e| e.to_string())
                    .and_then(|t| t.join().unwrap_or(Err("Something went wrong inside Disk".into())))
            },
            move |r| {
                let Some(m) = me.upgrade() else { return };
                // Another folder was chosen meanwhile: this answer is no longer wanted.
                if !m.running.borrow().as_ref().is_some_and(|x| Arc::ptr_eq(x, &mine)) {
                    return;
                }
                *m.running.borrow_mut() = None;
                match r {
                    Ok(Some(s)) if s.tree.children.is_empty() => m.say("This folder is empty", ""),
                    Ok(Some(s)) => {
                        *m.space.borrow_mut() = Rc::new(s);
                        m.go(vec![]);
                        m.pages.set_visible_child_name("shown");
                    }
                    Ok(None) => m.say("Stopped", "Press Ctrl+R to start over."),
                    Err(e) => m.say("That couldn't be measured", &e),
                }
            },
        );
    }

    pub fn up(&self) {
        let mut w = self.way.borrow().clone();
        if w.pop().is_some() {
            self.go(w);
        }
    }

    fn enter(&self, i: usize) {
        let mut way = self.way.borrow().clone();
        way.push(i);
        let s = self.space.borrow().clone();
        if s.tree.down(&way).is_some_and(|n| !n.children.is_empty()) {
            self.go(way);
        }
    }

    fn heat(&self, i: Option<usize>) {
        if self.hot.replace(i) != i {
            self.canvas.queue_draw();
        }
    }

    /// The folder on disk that a position in the tree stands for.
    fn path(&self, way: &[usize]) -> PathBuf {
        let s = self.space.borrow();
        let mut p = s.root.clone();
        let mut n = &s.tree;
        for i in way {
            let Some(c) = n.children.get(*i) else { break };
            p.push(&c.name);
            n = c;
        }
        p
    }

    fn go(&self, way: Vec<usize>) {
        *self.way.borrow_mut() = way.clone();
        self.hot.set(None);
        let s = self.space.borrow().clone();
        let Some(here) = s.tree.down(&way) else { return };
        self.up.set_sensitive(!way.is_empty());

        crate::window::clear(&self.crumbs);
        for i in 0..=way.len() {
            let Some(n) = s.tree.down(&way[..i]) else { break };
            if i > 0 {
                self.crumbs.append(&text("\u{203a}", "dim-label"));
            }
            let b = gtk::Button::builder().label(tame(&n.name)).build();
            b.add_css_class("flat");
            let (me, to) = (self.me.clone(), way[..i].to_vec());
            b.connect_clicked(move |_| {
                if let Some(m) = me.upgrade() {
                    m.go(to.clone());
                }
            });
            self.crumbs.append(&b);
        }
        self.list.remove_all();
        const MOST: usize = 200;
        for (i, n) in here.children.iter().take(MOST).enumerate() {
            let part = n.size as f64 / here.size.max(1) as f64 * 100.0;
            let share = if part < 1.0 { "under 1%".into() } else { format!("{part:.0}%") };
            let r = adw::ActionRow::builder()
                .title(glib::markup_escape_text(&tame(&n.name)))
                .subtitle(format!("{}, {share}", size(n.size)))
                .title_lines(1)
                .activatable(!n.children.is_empty())
                .build();
            if n.kind == What::Folder {
                let mut to = way.clone();
                to.push(i);
                let o = gtk::Button::builder().icon_name("folder-open-symbolic").tooltip_text("Open in Files").valign(gtk::Align::Center).build();
                o.add_css_class("flat");
                let me = self.me.clone();
                o.connect_clicked(move |b| {
                    let w = crate::WINDOW.with(|w| w.borrow().clone());
                    if let (Some(m), Some(w), true) = (me.upgrade(), w, b.is_sensitive()) {
                        drives::files(&w, &m.path(&to));
                    }
                });
                r.add_suffix(&o);
            }
            self.list.append(&r);
        }
        let mut note = format!("{} in {} files here.", size(here.size), count(here.files));
        if here.children.len() > MOST {
            note.push_str(&format!(" The list shows the {MOST} largest of {}.", count(here.children.len() as u64)));
        }
        if way.is_empty() {
            let used = drive(&s.root).filter(|_| !demo::on());
            let whole = crate::window::mounted(&s.root);
            let closed = if s.closed == 1 { "1 folder".to_string() } else { format!("{} folders", count(s.closed)) };
            match used {
                // Only for a whole drive: then the difference is what couldn't be seen.
                Some((u, _, _)) if whole && s.closed > 0 && u > s.tree.size => {
                    note.push_str(&format!(
                        " The drive says {} is used. The other {} is in {closed} your account can't look into, and in the drive's own bookkeeping.",
                        size(u),
                        size(u - s.tree.size)
                    ));
                }
                _ if s.closed > 0 => note.push_str(&format!(" {closed} can't be looked into with your account, so what's inside isn't counted.")),
                _ => {}
            }
        }
        self.note.set_label(&note);
        self.canvas.queue_draw();
    }

    fn rects(&self, here: &Node) -> Vec<Rect> {
        let area = Rect { x: 0.0, y: 0.0, w: self.canvas.width() as f64, h: self.canvas.height() as f64 };
        layout(&here.children.iter().map(|c| c.size).collect::<Vec<_>>(), area)
    }

    fn under(&self, x: f64, y: f64) -> Option<usize> {
        let s = self.space.borrow().clone();
        let here = s.tree.down(&self.way.borrow())?;
        self.rects(here).iter().position(|r| r.has(x, y))
    }

    fn draw(&self, c: &cairo::Context, w: f64, h: f64) -> Result<(), cairo::Error> {
        let color = |s: &str| gdk::RGBA::parse(s).unwrap_or(gdk::RGBA::BLACK);
        let set = |c: &cairo::Context, k: &gdk::RGBA| c.set_source_rgba(k.red().into(), k.green().into(), k.blue().into(), k.alpha().into());
        let dark = adw::StyleManager::default().is_dark();
        // The same tokens as the rest of the window: surfaces for folders, green only for
        // the one being looked at.
        let (gap, folder, inner, file, ink, dim, hot) = if dark {
            (modern::STATUS_BG, modern::PANEL_EDGE, modern::SELECT_BG, modern::BTN, modern::DEFAULT_FG, modern::LABEL, modern::GREEN)
        } else {
            ("#ffffff", "#d9dde5", "#bfc8d8", "#eceef2", "#1b1f27", "#4a5160", "#1f6b3d")
        };
        let (gap, folder, inner, file, ink, dim, hot) = (color(gap), color(folder), color(inner), color(file), color(ink), color(dim), color(hot));
        set(c, &gap);
        c.rectangle(0.0, 0.0, w, h);
        c.fill()?;
        let s = self.space.borrow().clone();
        let Some(here) = s.tree.down(&self.way.borrow()) else { return Ok(()) };
        let put = |c: &cairo::Context, t: &str, r: Rect, k: &gdk::RGBA, px: i32, bold: bool| -> bool {
            if r.w < 34.0 || r.h < px as f64 + 3.0 {
                return false;
            }
            let l = self.canvas.create_pango_layout(Some(&tame(t)));
            let mut f = self.canvas.pango_context().font_description().unwrap_or_default();
            f.set_absolute_size(px as f64 * gtk::pango::SCALE as f64);
            f.set_weight(if bold { gtk::pango::Weight::Bold } else { gtk::pango::Weight::Normal });
            l.set_font_description(Some(&f));
            l.set_width((r.w as i32) * gtk::pango::SCALE);
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            l.set_single_paragraph_mode(true);
            set(c, k);
            c.move_to(r.x, r.y);
            pangocairo(c, &l);
            true
        };
        for (i, (n, r)) in here.children.iter().zip(self.rects(here)).enumerate() {
            let t = r.inset(1.0, 1.0);
            if t.w < 1.0 || t.h < 1.0 {
                continue;
            }
            set(c, if n.kind == What::Folder { &folder } else { &file });
            c.rectangle(t.x, t.y, t.w, t.h);
            c.fill()?;
            let named = put(c, &n.name, t.inset(7.0, 5.0), &ink, 13, true);
            // What's inside, one level deep, when there's room to see it.
            if !n.children.is_empty() && t.w > 70.0 && t.h > 64.0 {
                let area = t.inset(5.0, 26.0);
                for (k, q) in n.children.iter().zip(layout(&n.children.iter().map(|c| c.size).collect::<Vec<_>>(), area)) {
                    let q = q.inset(1.0, 1.0);
                    if q.w < 2.0 || q.h < 2.0 {
                        continue;
                    }
                    set(c, if k.kind == What::Folder { &inner } else { &file });
                    c.rectangle(q.x, q.y, q.w, q.h);
                    c.fill()?;
                    put(c, &k.name, q.inset(6.0, 4.0), &dim, 11, false);
                }
            } else if named {
                put(c, &size(n.size), t.inset(7.0, 23.0), &dim, 11, false);
            }
            if self.hot.get() == Some(i) {
                set(c, &hot);
                c.set_line_width(2.0);
                c.rectangle(t.x + 1.0, t.y + 1.0, (t.w - 2.0).max(0.0), (t.h - 2.0).max(0.0));
                c.stroke()?;
            }
        }
        Ok(())
    }
}

fn pangocairo(c: &cairo::Context, l: &gtk::pango::Layout) {
    pangocairo::functions::show_layout(c, l);
}
