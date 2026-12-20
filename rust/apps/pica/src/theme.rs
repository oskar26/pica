//! App CSS for Pica, rebuilt from the live FinnUI preferences (dark, light,
//! accent) so the window follows the desktop theme without a restart.

use finn_ui::{
    gtk::{self, prelude::CssProviderExt},
    preferences,
};
use std::path::PathBuf;
use std::process::Command;

fn css(pref: &preferences::Preferences) -> String {
    let accent = pref.accent.as_deref().unwrap_or("#0066DB");
    if pref.dark {
        format!(
            r#"
.pica-site-name {{ font-size: 15px; font-weight: 600; color: #F5F7FA; }}
.pica-site-host {{ font-size: 11px; color: #9BA4B5; }}
.pica-section-title {{ font-size: 11px; font-weight: 600; color: #9BA4B5; }}
.pica-search {{
    background: rgba(255, 255, 255, 0.08);
    color: #F5F7FA;
    border: 1px solid rgba(255, 255, 255, 0.10);
    border-radius: 100px;
    min-height: 30px;
    padding: 0 10px;
    font-size: 13px;
}}
.pica-search:focus {{ border-color: {accent}; }}
.pica-chip {{
    background: rgba(255, 255, 255, 0.06);
    color: #B7C0CE;
    border: 1px solid rgba(255, 255, 255, 0.09);
    border-radius: 100px;
    min-height: 24px;
    padding: 0 10px;
    font-size: 11px;
    font-weight: 500;
    box-shadow: none;
}}
.pica-chip:hover {{ background: rgba(255, 255, 255, 0.12); }}
.pica-chip.active {{
    background: alpha({accent}, 0.28);
    color: #FFFFFF;
    border-color: alpha({accent}, 0.55);
}}
.pica-list, .pica-list row {{ background: transparent; }}
.pica-list row {{ border-radius: 8px; margin: 2px 0; padding: 0; }}
.pica-card {{
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 8px;
    padding: 8px 10px;
}}
.pica-list row:hover .pica-card {{ background: rgba(255, 255, 255, 0.09); }}
.pica-list row:selected .pica-card {{
    background: alpha({accent}, 0.24);
    border-color: alpha({accent}, 0.48);
}}
.pica-card-title {{ font-size: 13px; font-weight: 600; color: #F5F7FA; }}
.pica-card-meta {{ font-size: 11px; color: #9BA4B5; }}
.pica-icon-btn {{
    background: rgba(255, 255, 255, 0.09);
    color: #F5F7FA;
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 8px;
    min-width: 26px;
    min-height: 26px;
    padding: 0 6px;
    font-size: 12px;
    box-shadow: none;
}}
.pica-icon-btn:hover {{ background: rgba(255, 255, 255, 0.16); }}
.pica-action-btn {{
    background: rgba(255, 255, 255, 0.08);
    color: #F5F7FA;
    border: 1px solid rgba(255, 255, 255, 0.11);
    border-radius: 8px;
    min-height: 28px;
    padding: 0 11px;
    font-size: 12px;
    font-weight: 500;
    box-shadow: none;
}}
.pica-action-btn:hover {{ background: rgba(255, 255, 255, 0.14); }}
.pica-action-btn.primary {{ background: {accent}; color: #FFFFFF; border-color: transparent; }}
.pica-action-btn.primary:hover {{ background: shade({accent}, 1.12); }}
.pica-action-btn.danger {{ background: rgba(220, 38, 38, 0.88); color: #FFFFFF; border-color: transparent; }}
.pica-action-btn:disabled {{ background: rgba(255, 255, 255, 0.04); color: #6B7280; }}
.pica-header-title {{ font-size: 15px; font-weight: 600; color: #F5F7FA; }}
.pica-badge {{
    font-size: 11px;
    font-weight: 500;
    border-radius: 100px;
    padding: 2px 9px;
    background: rgba(34, 197, 94, 0.18);
    color: #86EFAC;
}}
.pica-badge.dirty {{ background: rgba(245, 158, 11, 0.22); color: #FCD34D; }}
.pica-badge.error {{ background: rgba(239, 68, 68, 0.22); color: #FCA5A5; }}
.pica-badge.muted {{ background: rgba(255, 255, 255, 0.08); color: #9BA4B5; }}
.pica-pane {{ background: rgba(15, 19, 27, 0.35); }}
.pica-editor-scroll {{ background: transparent; }}
.pica-title-entry {{
    background: transparent;
    color: #F5F7FA;
    border: none;
    box-shadow: none;
    font-size: 24px;
    font-weight: 600;
    font-family: "Fixel Display", sans-serif;
    padding: 4px 2px;
}}
.pica-title-entry:focus {{ border: none; box-shadow: none; }}
.pica-block-card {{
    background: rgba(255, 255, 255, 0.045);
    border: 1px solid rgba(255, 255, 255, 0.07);
    border-radius: 10px;
    padding: 8px 10px;
}}
.pica-block-card.dirty {{ border-color: alpha({accent}, 0.55); }}
.pica-block-card.locked {{ border-style: dashed; }}
.pica-block-kind {{ font-size: 10px; font-weight: 600; color: #9BA4B5; }}
.pica-block-text, .pica-block-text text {{
    background: transparent;
    color: #F5F7FA;
    font-family: "Fixel Display", sans-serif;
    font-size: 14px;
    caret-color: {accent};
}}
.pica-block-source {{ font-size: 12px; color: #8C97A8; }}
.pica-field-label {{ font-size: 11px; font-weight: 600; color: #9BA4B5; }}
.pica-field-entry {{
    background: rgba(255, 255, 255, 0.07);
    color: #F5F7FA;
    border: 1px solid rgba(255, 255, 255, 0.10);
    border-radius: 8px;
    min-height: 28px;
    padding: 0 8px;
    font-size: 12px;
}}
.pica-field-entry:focus {{ border-color: {accent}; }}
.pica-details-pane {{
    background: rgba(15, 19, 27, 0.42);
    border-left: 1px solid rgba(255, 255, 255, 0.07);
}}
.pica-footer {{
    background: rgba(255, 255, 255, 0.05);
    border-top: 1px solid rgba(255, 255, 255, 0.08);
    padding: 5px 14px;
}}
.pica-footer label {{ font-size: 12px; color: #9BA4B5; }}
.pica-conflict-bar {{
    background: rgba(245, 158, 11, 0.18);
    border: 1px solid rgba(245, 158, 11, 0.36);
    border-radius: 8px;
    padding: 6px 10px;
}}
.pica-conflict-bar label {{ color: #FDE68A; font-size: 12px; font-weight: 500; }}
.pica-check-row {{ font-size: 12px; color: #C7CFDC; }}
.pica-check-row.missing {{ color: #FCA5A5; }}
.pica-check-row.hint {{ color: #FCD34D; }}
.pica-login-card {{ padding: 22px 24px; }}
.pica-login-title {{ font-size: 20px; font-weight: 600; color: #F5F7FA; }}
.pica-login-text {{ font-size: 12px; color: #9BA4B5; }}
.pica-error {{ font-size: 12px; color: #FCA5A5; }}
.pica-ok {{ font-size: 12px; color: #86EFAC; }}
"#
        )
    } else {
        format!(
            r#"
.pica-site-name {{ font-size: 15px; font-weight: 600; color: #0F141A; }}
.pica-site-host {{ font-size: 11px; color: #6B7280; }}
.pica-section-title {{ font-size: 11px; font-weight: 600; color: #6B7280; }}
.pica-search {{
    background: rgba(255, 255, 255, 0.78);
    color: #0F141A;
    border: 1px solid rgba(0, 0, 0, 0.09);
    border-radius: 100px;
    min-height: 30px;
    padding: 0 10px;
    font-size: 13px;
}}
.pica-search:focus {{ border-color: {accent}; }}
.pica-chip {{
    background: rgba(255, 255, 255, 0.72);
    color: #3C4657;
    border: 1px solid rgba(0, 0, 0, 0.08);
    border-radius: 100px;
    min-height: 24px;
    padding: 0 10px;
    font-size: 11px;
    font-weight: 500;
    box-shadow: none;
}}
.pica-chip:hover {{ background: rgba(0, 0, 0, 0.05); }}
.pica-chip.active {{
    background: alpha({accent}, 0.16);
    color: #0F141A;
    border-color: alpha({accent}, 0.40);
}}
.pica-list, .pica-list row {{ background: transparent; }}
.pica-list row {{ border-radius: 8px; margin: 2px 0; padding: 0; }}
.pica-card {{
    background: rgba(255, 255, 255, 0.56);
    border: 1px solid rgba(0, 0, 0, 0.05);
    border-radius: 8px;
    padding: 8px 10px;
}}
.pica-list row:hover .pica-card {{ background: rgba(255, 255, 255, 0.82); }}
.pica-list row:selected .pica-card {{
    background: alpha({accent}, 0.14);
    border-color: alpha({accent}, 0.34);
}}
.pica-card-title {{ font-size: 13px; font-weight: 600; color: #0F141A; }}
.pica-card-meta {{ font-size: 11px; color: #5B6472; }}
.pica-icon-btn {{
    background: rgba(255, 255, 255, 0.85);
    color: #0F141A;
    border: 1px solid rgba(0, 0, 0, 0.09);
    border-radius: 8px;
    min-width: 26px;
    min-height: 26px;
    padding: 0 6px;
    font-size: 12px;
    box-shadow: none;
}}
.pica-icon-btn:hover {{ background: rgba(0, 0, 0, 0.07); }}
.pica-action-btn {{
    background: rgba(255, 255, 255, 0.78);
    color: #0F141A;
    border: 1px solid rgba(0, 0, 0, 0.09);
    border-radius: 8px;
    min-height: 28px;
    padding: 0 11px;
    font-size: 12px;
    font-weight: 500;
    box-shadow: none;
}}
.pica-action-btn:hover {{ background: rgba(0, 0, 0, 0.06); }}
.pica-action-btn.primary {{ background: {accent}; color: #FFFFFF; border-color: transparent; }}
.pica-action-btn.primary:hover {{ background: shade({accent}, 1.08); }}
.pica-action-btn.danger {{ background: #DC2626; color: #FFFFFF; border-color: transparent; }}
.pica-action-btn:disabled {{ background: rgba(0, 0, 0, 0.04); color: #9AA3B2; }}
.pica-header-title {{ font-size: 15px; font-weight: 600; color: #0F141A; }}
.pica-badge {{
    font-size: 11px;
    font-weight: 500;
    border-radius: 100px;
    padding: 2px 9px;
    background: rgba(22, 163, 74, 0.14);
    color: #15803D;
}}
.pica-badge.dirty {{ background: rgba(217, 119, 6, 0.16); color: #B45309; }}
.pica-badge.error {{ background: rgba(220, 38, 38, 0.14); color: #B91C1C; }}
.pica-badge.muted {{ background: rgba(0, 0, 0, 0.06); color: #5B6472; }}
.pica-pane {{ background: rgba(255, 255, 255, 0.30); }}
.pica-editor-scroll {{ background: transparent; }}
.pica-title-entry {{
    background: transparent;
    color: #0F141A;
    border: none;
    box-shadow: none;
    font-size: 24px;
    font-weight: 600;
    font-family: "Fixel Display", sans-serif;
    padding: 4px 2px;
}}
.pica-title-entry:focus {{ border: none; box-shadow: none; }}
.pica-block-card {{
    background: rgba(255, 255, 255, 0.62);
    border: 1px solid rgba(0, 0, 0, 0.06);
    border-radius: 10px;
    padding: 8px 10px;
}}
.pica-block-card.dirty {{ border-color: alpha({accent}, 0.48); }}
.pica-block-card.locked {{ border-style: dashed; }}
.pica-block-kind {{ font-size: 10px; font-weight: 600; color: #5B6472; }}
.pica-block-text, .pica-block-text text {{
    background: transparent;
    color: #0F141A;
    font-family: "Fixel Display", sans-serif;
    font-size: 14px;
    caret-color: {accent};
}}
.pica-block-source {{ font-size: 12px; color: #5B6472; }}
.pica-field-label {{ font-size: 11px; font-weight: 600; color: #5B6472; }}
.pica-field-entry {{
    background: rgba(255, 255, 255, 0.78);
    color: #0F141A;
    border: 1px solid rgba(0, 0, 0, 0.09);
    border-radius: 8px;
    min-height: 28px;
    padding: 0 8px;
    font-size: 12px;
}}
.pica-field-entry:focus {{ border-color: {accent}; }}
.pica-details-pane {{
    background: rgba(255, 255, 255, 0.38);
    border-left: 1px solid rgba(0, 0, 0, 0.06);
}}
.pica-footer {{
    background: rgba(255, 255, 255, 0.45);
    border-top: 1px solid rgba(0, 0, 0, 0.06);
    padding: 5px 14px;
}}
.pica-footer label {{ font-size: 12px; color: #5B6472; }}
.pica-conflict-bar {{
    background: rgba(254, 243, 199, 0.90);
    border: 1px solid rgba(217, 119, 6, 0.30);
    border-radius: 8px;
    padding: 6px 10px;
}}
.pica-conflict-bar label {{ color: #92400E; font-size: 12px; font-weight: 500; }}
.pica-check-row {{ font-size: 12px; color: #2B3442; }}
.pica-check-row.missing {{ color: #B91C1C; }}
.pica-check-row.hint {{ color: #92400E; }}
.pica-login-card {{ padding: 22px 24px; }}
.pica-login-title {{ font-size: 20px; font-weight: 600; color: #0F141A; }}
.pica-login-text {{ font-size: 12px; color: #5B6472; }}
.pica-error {{ font-size: 12px; color: #B91C1C; }}
.pica-ok {{ font-size: 12px; color: #15803D; }}
"#
        )
    }
}

pub fn install(window: &gtk::Window) {
    let provider = gtk::CssProvider::new();
    let initial = preferences::current();
    let _ = provider.load_from_data(css(&initial).as_bytes());
    if let Some(screen) = gtk::gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
    }
    preferences::subscribe_widget(window, move |_, pref| {
        let _ = provider.load_from_data(css(pref).as_bytes());
    });
}

/// Make the bundled Fixel Display available to fontconfig. On FinnOS the font
/// is installed system wide, so this only does work on other machines and in
/// the screenshot CI.
pub fn ensure_bundled_font() {
    let candidate = PathBuf::from("assets/fonts/FixelDisplay");
    if !candidate.is_dir() {
        return;
    }
    let target = match std::env::var("XDG_DATA_HOME") {
        Ok(xdg) if !xdg.is_empty() => PathBuf::from(xdg).join("fonts/FixelDisplay"),
        _ => match std::env::var("HOME") {
            Ok(home) if !home.is_empty() => {
                PathBuf::from(home).join(".local/share/fonts/FixelDisplay")
            }
            _ => return,
        },
    };
    let already = target.join("FixelDisplay-Regular.otf").is_file();
    if !already {
        if std::fs::create_dir_all(&target).is_err() {
            return;
        }
        if let Ok(entries) = std::fs::read_dir(&candidate) {
            for entry in entries.flatten() {
                if entry.path().extension().and_then(|e| e.to_str()) == Some("otf") {
                    let _ = std::fs::copy(entry.path(), target.join(entry.file_name()));
                }
            }
        }
    }
    let _ = Command::new("fc-cache").arg("-f").arg(&target).output();
}
