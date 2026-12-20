//! Login view: site address, username and application password.

use super::*;
use finn_ui::glass::GlassCard;

pub fn build_login_view(
    win: &gtk::Window,
) -> (gtk::Box, Entry, Entry, Entry, Label, Button) {
    let outer = Box::new(Orientation::Vertical, 0);
    outer.set_hexpand(true);
    outer.set_vexpand(true);
    style(&outer, "pica-pane");

    let header = Box::new(Orientation::Horizontal, 8);
    header.set_margin_start(16);
    header.set_margin_end(12);
    header.set_margin_top(10);
    header.set_margin_bottom(8);
    let title = Label::new(Some("Pica"));
    style(&title, "pica-header-title");
    header.pack_start(&title, false, false, 0);
    header.pack_start(&Box::new(Orientation::Horizontal, 0), true, true, 0);
    let controls = WindowControlsPill::new(win);
    header.pack_start(controls.widget(), false, false, 0);
    GlassWindow::attach_drag_handle(win, &header);
    outer.pack_start(&header, false, false, 0);

    let card = GlassCard::new();
    card.widget().set_halign(Align::Center);
    card.widget().set_valign(Align::Center);
    card.widget().set_size_request(420, -1);
    card.widget().set_vexpand(true);
    style(card.widget(), "pica-login-card");

    let login_title = Label::new(Some(&tr(
        "Bei WordPress anmelden",
        "Sign in to WordPress",
    )));
    login_title.set_xalign(0.0);
    style(&login_title, "pica-login-title");
    card.add(&login_title);

    let intro = Label::new(Some(&tr(
        "Eigene WordPress-Seite mit HTTPS. Das Anwendungspasswort bleibt nur im Arbeitsspeicher.",
        "Your own WordPress site over HTTPS. The application password stays in memory only.",
    )));
    intro.set_xalign(0.0);
    intro.set_line_wrap(true);
    style(&intro, "pica-login-text");
    card.add(&intro);

    let site_entry = Entry::new();
    site_entry.set_placeholder_text(Some("https://eure-zeitung.de"));
    card.add(&field(&tr("Adresse der Website", "Website address"), &site_entry));

    let user_entry = Entry::new();
    user_entry.set_placeholder_text(Some(&tr("Benutzername", "Username")));
    card.add(&field(&tr("Benutzername", "Username"), &user_entry));

    let pass_entry = Entry::new();
    pass_entry.set_visibility(false);
    pass_entry.set_placeholder_text(Some("xxxx xxxx xxxx xxxx"));
    card.add(&field(
        &tr("Anwendungspasswort", "Application password"),
        &pass_entry,
    ));

    let status = Label::new(Some(""));
    status.set_xalign(0.0);
    status.set_line_wrap(true);
    style(&status, "pica-error");
    card.add(&status);

    let button = Button::with_label(&tr("Anmelden", "Sign in"));
    button.set_focus_on_click(false);
    button.set_halign(Align::Start);
    style(&button, "pica-action-btn");
    style(&button, "primary");
    card.add(&button);

    let footer = Label::new(Some(&format!(
        "Pica {} · By VOX ICARI · FinnOS",
        env!("CARGO_PKG_VERSION")
    )));
    footer.set_xalign(0.0);
    style(&footer, "pica-login-text");
    card.add(&footer);

    outer.pack_start(card.widget(), true, true, 0);
    (outer, site_entry, user_entry, pass_entry, status, button)
}
