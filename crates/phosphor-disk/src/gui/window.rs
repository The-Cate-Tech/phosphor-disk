// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
use crate::cleanup::Cleanup;
use crate::space::Map;
use crate::theme::Themer;
use crate::{dialogs, drives, work};
use adw::prelude::*;
use gtk::{gio, glib};
use phosphor_disk::settings::Settings;
use phosphor_disk::view::{headline, Card};
use phosphor_disk::{runner, BYLINE, VERSION};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct Window {
    pub app: adw::Application,
    pub win: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    pub nav: adw::NavigationView,
    pub stack: adw::ViewStack,
    pub settings: RefCell<Settings>,
    pub themer: Themer,
    pub cards: RefCell<Vec<Card>>,
    looking: Cell<bool>,
    /// Something is being deleted right now, so the window has to stay.
    pub changing: Cell<bool>,
    drives: gtk::Box,
    pub map: Rc<Map>,
    pub cleanup: Rc<Cleanup>,
}

pub fn text(s: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(s).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).build();
    class.split(' ').filter(|c| !c.is_empty()).for_each(|c| l.add_css_class(c));
    l
}

pub fn dot(class: &str) -> gtk::Box {
    let d = gtk::Box::builder().valign(gtk::Align::Center).halign(gtk::Align::Center).build();
    d.add_css_class("dot");
    d.add_css_class(class);
    d
}

/// A scrolling page whose content doesn't get wider than reads well.
pub fn page(inside: &gtk::Box) -> gtk::ScrolledWindow {
    inside.set_margin_top(20);
    inside.set_margin_bottom(24);
    inside.set_margin_start(18);
    inside.set_margin_end(18);
    let c = adw::Clamp::builder().maximum_size(1080).tightening_threshold(900).child(inside).build();
    gtk::ScrolledWindow::builder().child(&c).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build()
}

impl Window {
    pub fn new(app: &adw::Application) -> Rc<Window> {
        let settings = Settings::load();
        let themer = Themer::install();
        themer.apply(&settings.look);
        let win = adw::ApplicationWindow::builder()
            .application(app)
            .title("Phosphor Disk")
            .default_width(1060)
            .default_height(740)
            .width_request(360)
            .height_request(420)
            .build();

        let stack = adw::ViewStack::builder().vexpand(true).build();
        let list = gtk::Box::new(gtk::Orientation::Vertical, 14);
        let map = Map::new();
        let cleanup = Cleanup::new();
        stack.add_titled_with_icon(&page(&list), Some("drives"), "Drives", "drive-harddisk-symbolic");
        stack.add_titled_with_icon(&map.root, Some("space"), "Space", "view-grid-symbolic");
        stack.add_titled_with_icon(&cleanup.page, Some("cleanup"), "Cleanup", "user-trash-symbolic");

        let menu = gio::Menu::new();
        for rows in [
            &[("Read the drives again", "win.again"), ("What was cleaned", "win.cleaned")][..],
            &[("Settings", "win.settings"), ("Keyboard shortcuts", "win.keys"), ("About Phosphor Disk", "win.about")],
        ] {
            let m = gio::Menu::new();
            rows.iter().for_each(|(l, a)| m.append(Some(l), Some(a)));
            menu.append_section(None, &m);
        }
        let header = adw::HeaderBar::new();
        let switch = adw::ViewSwitcher::builder().stack(&stack).policy(adw::ViewSwitcherPolicy::Wide).build();
        header.set_title_widget(Some(&switch));
        header.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).primary(true).tooltip_text("Menu").build());
        let low = adw::ViewSwitcherBar::builder().stack(&stack).build();
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&stack));
        view.add_bottom_bar(&low);
        let nav = adw::NavigationView::new();
        nav.add(&adw::NavigationPage::builder().title("Phosphor Disk").tag("main").child(&view).build());

        let foot = gtk::Box::builder().spacing(8).margin_start(8).margin_end(12).margin_top(2).margin_bottom(3).build();
        let version = gtk::Button::builder().label(format!("Phosphor Disk {VERSION}")).tooltip_text("Check for updates").build();
        version.add_css_class("flat");
        version.add_css_class("by-line");
        dialogs::update_button(&version);
        foot.append(&version);
        let by = text(BYLINE, "by-line");
        by.set_hexpand(true);
        by.set_halign(gtk::Align::End);
        by.set_wrap(false);
        by.set_ellipsize(gtk::pango::EllipsizeMode::End);
        foot.append(&by);
        let whole = adw::ToolbarView::new();
        whole.set_content(Some(&nav));
        whole.add_bottom_bar(&foot);
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&whole));
        win.set_content(Some(&toasts));

        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 640sp").unwrap());
        narrow.add_setter(&low, "reveal", Some(&true.to_value()));
        narrow.add_setter(&header, "title-widget", Some(&adw::WindowTitle::new("Phosphor Disk", "").to_value()));
        narrow.add_setter(&map.split, "orientation", Some(&gtk::Orientation::Vertical.to_value()));
        win.add_breakpoint(narrow);

        let w = Rc::new(Window {
            app: app.clone(),
            win,
            toasts,
            nav,
            stack,
            settings: RefCell::new(settings),
            themer,
            cards: RefCell::default(),
            looking: Cell::new(false),
            changing: Cell::new(false),
            drives: list,
            map,
            cleanup,
        });
        w.wire();
        w
    }

    fn wire(self: &Rc<Self>) {
        let act = |name: &str, keys: &[&str], f: fn(&Rc<Window>)| {
            let a = gio::SimpleAction::new(name, None);
            let w = Rc::downgrade(self);
            a.connect_activate(move |_, _| {
                // Shortcuts also fire behind an open dialog; there they'd do things nobody sees.
                if let Some(w) = w.upgrade().filter(|w| w.win.visible_dialog().is_none()) {
                    f(&w);
                }
            });
            self.win.add_action(&a);
            self.app.set_accels_for_action(&format!("win.{name}"), keys);
        };
        fn go(w: &Rc<Window>, page: &str) {
            w.nav.pop_to_tag("main");
            w.stack.set_visible_child_name(page);
        }
        act("drives", &["<Alt>1"], |w| go(w, "drives"));
        act("space", &["<Alt>2"], |w| go(w, "space"));
        act("cleanup", &["<Alt>3"], |w| go(w, "cleanup"));
        act("again", &["<Ctrl>r", "F5"], |w| match w.stack.visible_child_name().as_deref() {
            Some("cleanup") => w.cleanup.measure(w),
            Some("space") => w.map.again(w),
            _ => w.look(),
        });
        act("up", &["<Alt>Up"], |w| w.map.up());
        act("cleaned", &["<Ctrl>h"], dialogs::cleaned);
        act("settings", &["<Ctrl>comma"], dialogs::settings);
        act("keys", &["<Ctrl>question"], dialogs::keys);
        act("about", &["F1"], dialogs::about);
        act("close", &["<Ctrl>w", "<Ctrl>q"], |w| w.win.close());
        self.map.wire(self);
        let w = Rc::downgrade(self);
        self.stack.connect_visible_child_notify(move |s| {
            let Some(w) = w.upgrade() else { return };
            match s.visible_child_name().as_deref() {
                Some("cleanup") => w.cleanup.first(&w),
                Some("space") => w.map.first(&w),
                _ => {}
            }
        });
        let w = Rc::downgrade(self);
        self.win.connect_close_request(move |_| {
            let Some(w) = w.upgrade() else { return glib::Propagation::Proceed };
            if w.changing.get() {
                w.say("A cleanup is still running. Close Disk when it's done.");
                return glib::Propagation::Stop;
            }
            w.map.stop();
            glib::Propagation::Proceed
        });
    }

    pub fn say(&self, t: &str) {
        self.toasts.add_toast(adw::Toast::builder().title(glib::markup_escape_text(t)).timeout(6).build());
    }

    pub fn copy(&self, t: &str) {
        self.win.clipboard().set_text(t);
        self.say("Copied");
    }

    pub fn unstick(self: &Rc<Self>) {
        self.looking.set(false);
        self.changing.set(false);
        self.map.unstick();
        self.cleanup.unstick();
        self.fill(None);
    }

    /// Ask every drive how it is.
    pub fn look(self: &Rc<Self>) {
        if self.looking.replace(true) {
            return;
        }
        if self.cards.borrow().is_empty() {
            clear(&self.drives);
            let s = adw::StatusPage::builder()
                .title("Asking your drives\u{2026}")
                .description("Reading only. Drives that are asleep aren't woken.")
                .vexpand(true)
                .build();
            self.drives.append(&s);
        }
        let w = self.clone();
        work(
            || runner::look(false),
            move |r| {
                w.looking.set(false);
                match r {
                    Ok((c, trouble)) => {
                        *w.cards.borrow_mut() = c;
                        w.fill(trouble.as_deref());
                        w.map.places(&w.cards.borrow());
                    }
                    Err(e) => w.fill(Some(&e)),
                }
            },
        );
    }

    pub fn fill(self: &Rc<Self>, trouble: Option<&str>) {
        clear(&self.drives);
        let cards = self.cards.borrow().clone();
        self.drives.append(&text(&headline(&cards), "title-2"));
        if let Some(t) = trouble {
            let b = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            b.add_css_class("sheet");
            b.append(&dot("unknown"));
            let l = text(t, "");
            l.set_hexpand(true);
            b.append(&l);
            b.append(&gtk::Button::builder().label("Try again").valign(gtk::Align::Center).action_name("win.again").build());
            self.drives.append(&b);
        }
        drives::fill(self, &self.drives, &cards);
    }
}

pub fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

/// Is this where a whole drive is attached?
pub fn mounted(p: &std::path::Path) -> bool {
    disk_core::space::mounts().contains(p)
}
