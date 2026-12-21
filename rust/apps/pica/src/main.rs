//! finn-pica: native FinnOS writing app for WordPress.

mod article;
mod blocks;
mod diff;
mod export;
mod i18n;
mod preview;
mod selftest;
mod store;
mod sync;
mod theme;
mod ui;
mod wp;

use finn_ui::glass::GlassWindow;
use finn_ui::gtk::{self, glib, prelude::*};
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");

struct Args {
    version: bool,
    selftest: Option<(String, String, String)>,
    preview: Option<String>,
    screenshot: Option<String>,
    screenshot_delay_ms: u64,
    lang: Option<String>,
}

fn parse_args() -> Args {
    let mut args = Args {
        version: false,
        selftest: None,
        preview: None,
        screenshot: None,
        screenshot_delay_ms: 1200,
        lang: None,
    };
    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        let (key, inline) = match arg.split_once('=') {
            Some((k, v)) => (k.to_string(), Some(v.to_string())),
            None => (arg.clone(), None),
        };
        let mut take_value = |slot: &mut Option<String>| {
            if let Some(v) = inline.clone() {
                *slot = Some(v);
            } else if let Some(v) = iter.next() {
                *slot = Some(v);
            }
        };
        match key.as_str() {
            "--version" | "-V" => args.version = true,
            "--selftest-live" => {
                let mut base = None;
                take_value(&mut base);
                let user = iter.next().unwrap_or_default();
                let pwfile = iter.next().unwrap_or_default();
                args.selftest = Some((base.unwrap_or_default(), user, pwfile));
            }
            "--preview" => {
                let mut value = None;
                take_value(&mut value);
                args.preview = Some(value.unwrap_or_else(|| "editor".into()));
            }
            "--screenshot" => {
                let mut value = None;
                take_value(&mut value);
                args.screenshot = value;
            }
            "--screenshot-delay" => {
                let mut value = None;
                take_value(&mut value);
                if let Some(ms) = value.and_then(|v| v.parse().ok()) {
                    args.screenshot_delay_ms = ms;
                }
            }
            "--lang" => {
                let mut value = None;
                take_value(&mut value);
                args.lang = value;
            }
            _ => {}
        }
    }
    args
}

fn schedule_screenshot(win: &gtk::Window, path: String, delay_ms: u64) {
    let win = win.clone();
    glib::timeout_add_local(Duration::from_millis(delay_ms), move || {
        if let Some(gdk_window) = win.window() {
            let width = gdk_window.width();
            let height = gdk_window.height();
            if width > 0 && height > 0 {
                if let Some(pixbuf) = gdk_window.pixbuf(0, 0, width, height) {
                    if let Err(err) = pixbuf.savev(&path, "png", &[]) {
                        eprintln!("finn-pica: screenshot failed: {err}");
                    } else {
                        eprintln!("finn-pica: saved screenshot {path} ({width}x{height})");
                    }
                }
            }
        }
        gtk::main_quit();
        glib::ControlFlow::Break
    });
}

fn main() {
    let args = parse_args();
    if args.version {
        println!("finn-pica {VERSION}");
        return;
    }
    if let Some((base, user, pwfile)) = args.selftest {
        let password = std::fs::read_to_string(&pwfile).unwrap_or_default().trim().to_string();
        std::process::exit(selftest::run_live(&base, &user, &password));
    }
    if let Some(lang) = &args.lang {
        i18n::set_lang(i18n::from_lang_name(lang));
    } else {
        let locale = std::env::var("LC_ALL")
            .or_else(|_| std::env::var("LANG"))
            .unwrap_or_default();
        i18n::set_lang(i18n::from_locale(&locale));
    }

    theme::ensure_bundled_font();
    if let Err(err) = gtk::init() {
        eprintln!("finn-pica: GTK initialization failed: {err}");
        std::process::exit(1);
    }
    finn_ui::theme();

    let preview_state = args.preview.as_deref().map(preview::build);
    let glass = GlassWindow::new("Pica", 1600, 1000, 18.0);
    glass.set_tint_alpha(0.20);
    glass.window().set_size_request(980, 620);

    let client = wp::WpClient::new();
    let store = store::DraftStore::default();
    let app = ui::build_app(&glass, preview_state, client, store);

    let win = glass.window().clone();
    win.connect_destroy(|_| gtk::main_quit());
    glass.show_all();
    app.reconcile_visibility();

    if let Some(path) = args.screenshot.clone() {
        schedule_screenshot(&win, path, args.screenshot_delay_ms);
    }
    gtk::main();
}
