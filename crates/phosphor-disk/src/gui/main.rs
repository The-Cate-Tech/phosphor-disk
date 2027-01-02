// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The window. Everything it shows comes from the same engine as the terminal; it
//! never runs as root, and asks before anything is deleted.

mod cleanup;
mod dialogs;
mod drives;
mod space;
mod theme;
mod update_check;
mod window;

use adw::prelude::*;
use gtk::{gio, glib};
use phosphor_disk::APP_ID;
use std::cell::RefCell;
use std::rc::Rc;

thread_local! {
    static WINDOW: RefCell<Option<Rc<window::Window>>> = const { RefCell::new(None) };
}

/// Slow work off the window's thread, the result back on it.
pub fn work<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) + 'static) {
    glib::spawn_future_local(async move {
        match gio::spawn_blocking(job).await {
            Ok(v) => done(v),
            // A mistake of Disk's own must not leave the window stuck on "working".
            Err(_) => {
                if let Some(w) = WINDOW.with(|w| w.borrow().clone()) {
                    w.unstick();
                    w.say("Something went wrong inside Disk. Please report it, and try again.");
                }
            }
        }
    });
}

fn main() -> glib::ExitCode {
    if unsafe { libc::geteuid() } == 0 {
        eprintln!("Disk's window doesn't run as root, and doesn't need to. Start it as yourself; it asks for permission when a cleanup needs it.\nAs root, use: phosphor-disk drives");
        return glib::ExitCode::from(2);
    }
    // Window class = app ID, so the window, launcher and icon match.
    glib::set_prgname(Some(APP_ID));
    glib::set_application_name("Phosphor Disk");
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| gtk::Window::set_default_icon_name(APP_ID));
    app.connect_activate(|a| {
        let have = WINDOW.with(|w| w.borrow().clone());
        let w = have.unwrap_or_else(|| {
            let w = window::Window::new(a);
            WINDOW.with(|x| *x.borrow_mut() = Some(w.clone()));
            w.look();
            w
        });
        w.win.present();
    });
    app.connect_shutdown(|_| drop(WINDOW.with(|w| w.borrow_mut().take())));
    app.run_with_args::<&str>(&[])
}
