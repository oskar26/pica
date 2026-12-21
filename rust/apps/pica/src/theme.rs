//! Pica theme CSS built from the live FinnUI preferences.
//!
//! Visual parity with the Qt app: white editor canvas, translucent canvas
//! rails, blue accent (#007BFF in light), rounded cards and pills.

use finn_ui::{
    gtk::{self, prelude::CssProviderExt},
    preferences,
};
use std::path::PathBuf;
use std::process::Command;

fn css(pref: &preferences::Preferences) -> String {
    let dark = pref.dark;
    let accent = if dark { "#4DA3FF" } else { "#007BFF" };
    let root_bg = if dark { "rgba(11,13,18,0.96)" } else { "rgba(251,251,253,0.97)" };
    let rail_bg = if dark { "rgba(17,21,29,0.62)" } else { "rgba(248,249,251,0.64)" };
    let ink = if dark { "#F5F7FA" } else { "#0F141A" };
    let dim = if dark { "#C3CAD8" } else { "#3D4552" };
    let mute = if dark { "#A7B0BF" } else { "#525C6B" };
    let hair = if dark { "rgba(255,255,255,0.10)" } else { "rgba(0,0,0,0.08)" };
    let hair_soft = if dark { "rgba(255,255,255,0.06)" } else { "rgba(0,0,0,0.05)" };
    let card = if dark { "rgba(255,255,255,0.06)" } else { "rgba(255,255,255,0.78)" };
    let card_hover = if dark { "rgba(255,255,255,0.11)" } else { "rgba(255,255,255,0.95)" };
    let card_sel = if dark { "rgba(77,163,255,0.18)" } else { "rgba(0,123,255,0.14)" };
    let card_sel_border = if dark { "rgba(77,163,255,0.45)" } else { "rgba(0,123,255,0.36)" };
    let pill_bg = if dark { "rgba(255,255,255,0.08)" } else { "rgba(255,255,255,0.72)" };
    let input_bg = if dark { "rgba(255,255,255,0.07)" } else { "rgba(255,255,255,0.62)" };
    let input_bg_dark = if dark { "rgba(20,24,32,0.75)" } else { "rgba(239,241,245,0.92)" };
    let tile_on = if dark { "#1F3A60" } else { "#DCEBFF" };
    let chip_bg = if dark { "rgba(255,255,255,0.07)" } else { "rgba(255,255,255,0.65)" };
    let success = if dark { "#34D399" } else { "#0E6B34" };
    let warning = if dark { "#F59E0B" } else { "#B45309" };
    let danger = if dark { "#E03E42" } else { "#DC2626" };
    let scrim = if dark { "rgba(0,0,0,0.62)" } else { "rgba(15,20,26,0.46)" };
    let editor_bg = if dark { "#0B0D12" } else { "#FFFFFF" };
    let search_bg = if dark { "rgba(255,255,255,0.10)" } else { "rgba(68,45,44,0.78)" };
    let search_fg = if dark { ink } else { "#F2E6E2" };
    format!(
        r#"
button {{ background-image: none; text-shadow: none; }}
button.pica-new-btn label, button.pica-primary label, button.pica-submit label {{ color: #FFFFFF; }}
.pica-root {{ background: {root_bg}; }}
.pica-rail-left {{ background: {rail_bg}; border-right: 1px solid {hair}; }}
.pica-rail-right {{ background: {rail_bg}; border-left: 1px solid {hair}; }}
.pica-editor-pane {{ background: {editor_bg}; background-image: none; }}
.pica-editor-scroll, .pica-editor-scroll viewport {{ background-color: {editor_bg}; background-image: none; }}
.pica-header {{ background: transparent; }}
.pica-logo {{ background: {tile_on}; border: 1px solid {hair}; border-radius: 9px; color: {accent}; font-size: 14px; font-weight: 700; }}
.pica-site-name {{ font-size: 15px; font-weight: 600; color: {ink}; }}
.pica-site-host {{ font-size: 12px; color: {mute}; }}
.pica-new-btn {{ background-color: {accent}; background-image: none; color: #FFFFFF; border: 1px solid transparent; border-radius: 9px; min-height: 32px; padding: 0 12px; font-size: 13px; font-weight: 600; box-shadow: none; }}
.pica-new-btn:hover {{ background-color: shade({accent}, 0.92); }}
.pica-search {{
    background-color: {search_bg}; background-image: none; color: {search_fg}; border: 1px solid {hair}; border-radius: 100px;
    min-height: 30px; padding: 0 10px 0 30px; font-size: 13px; box-shadow: none;
}}
.pica-search-icon {{ font-size: 15px; color: {search_fg}; }}
entry.pica-search.placeholder {{ color: alpha({search_fg}, 0.68); }}
entry.pica-search {{ color: {search_fg}; caret-color: {search_fg}; }}
entry.pica-search.placeholder {{ color: alpha({search_fg}, 0.80); }}
.pica-search-hint {{ font-size: 13px; color: alpha({search_fg}, 0.85); }}
.pica-search:focus {{ border-color: {accent}; }}
.pica-section-label {{ font-size: 11px; font-weight: 500; color: {mute}; }}
.pica-status-btn {{ background: transparent; background-image: none; border: 1px solid transparent; border-radius: 8px; padding: 4px 8px; min-height: 26px; box-shadow: none; color: {dim}; font-size: 13px; }}
.pica-status-btn:hover {{ background: rgba(255,255,255,0.35); }}
.pica-status-btn.active {{ background: rgba(255,255,255,0.34); border-color: {hair_soft}; color: {ink}; font-weight: 600; }}
.pica-status-count {{ font-size: 12px; color: {mute}; }}
.pica-status-btn.active .pica-status-count {{ color: {ink}; }}
.pica-article-list, .pica-article-list row {{ background: transparent; }}
.pica-article-list row {{ border-radius: 12px; margin: 0 0 4px 0; padding: 0; }}
.pica-acard {{ background-color: rgba(255,255,255,0.38); background-image: none; border: 1px solid {hair_soft}; border-radius: 12px; padding: 8px 10px; }}
.pica-article-list row:hover .pica-acard {{ background: {card_hover}; }}
.pica-article-list row:selected .pica-acard {{ background: {tile_on}; border-color: transparent; }}
.pica-article-list row:selected {{ background: transparent; background-image: none; }}
.pica-acard-title {{ font-size: 13px; font-weight: 600; color: {ink}; }}
.pica-acard-meta {{ font-size: 12px; color: {mute}; }}
.pica-acard-note {{ font-size: 10px; color: {mute}; }}
.pica-lock {{ font-size: 9px; color: {mute}; }}
.pica-badge {{ font-size: 10px; font-weight: 600; border-radius: 100px; padding: 2px 8px; background-color: rgba(255,255,255,0.70); border: 1px solid {hair_soft}; color: {dim}; }}
.pica-badge.blue {{ background-color: rgba(0,123,255,0.14); border-color: transparent; color: {accent}; }}
.pica-badge.orange {{ background-color: rgba(180,83,9,0.16); border-color: transparent; color: {warning}; }}
.pica-badge.green {{ background-color: rgba(21,128,61,0.14); border-color: transparent; color: {success}; }}
.pica-badge.red {{ background-color: rgba(220,38,38,0.14); border-color: transparent; color: {danger}; }}
.pica-account {{ background: transparent; }}
.pica-avatar {{ background: {tile_on}; color: {accent}; border-radius: 100px; font-size: 10px; font-weight: 700; min-width: 26px; min-height: 26px; padding: 0; }}
.pica-account-name {{ font-size: 12px; font-weight: 500; color: {ink}; }}
.pica-account-role {{ font-size: 11px; color: {mute}; }}
.pica-link {{ background: transparent; background-image: none; border: none; box-shadow: none; min-width: 0; min-height: 20px; padding: 0 2px; color: {accent}; font-size: 12px; font-weight: 600; }}
.pica-link:hover {{ background: {hair_soft}; border-radius: 6px; }}
.pica-link.muted {{ color: {mute}; font-weight: 500; }}
.pica-save-dot {{ background: {success}; border-radius: 100px; min-width: 8px; min-height: 8px; }}
.pica-save-dot.warn {{ background: {warning}; }}
.pica-save-dot.danger {{ background: {danger}; }}
.pica-save-dot.mute {{ background: {mute}; }}
.pica-save-state {{ font-size: 12px; font-weight: 600; color: {ink}; }}
.pica-save-sub {{ font-size: 11px; color: {mute}; }}
.pica-pill {{
    background-color: transparent; background-image: none; color: {dim}; border: 1px solid transparent; border-radius: 9px;
    min-height: 30px; padding: 0 10px; font-size: 12px; font-weight: 500; box-shadow: none;
}}
.pica-pill:hover {{ background-color: {hair_soft}; color: {ink}; }}
.pica-drop {{
    background-color: {pill_bg}; background-image: none; color: {ink}; border: 1px solid {hair};
    border-radius: 9px; min-height: 32px; padding: 0 12px; font-size: 12px; font-weight: 600; box-shadow: none;
}}
.pica-drop:hover {{ background-color: {card_hover}; }}
.pica-pill arrow {{ min-width: 10px; }}
.pica-primary {{
    background-color: {accent}; background-image: none; color: #FFFFFF; border: 1px solid transparent; border-radius: 9px;
    min-height: 32px; padding: 0 12px; font-size: 12px; font-weight: 600; box-shadow: none;
}}
.pica-primary:hover {{ background-color: shade({accent}, 0.92); }}
.pica-primary:disabled {{ background: {hair}; color: {mute}; }}
.pica-submit {{
    background-color: {accent}; background-image: none; color: #FFFFFF; border: 1px solid transparent; border-radius: 9px;
    min-height: 34px; padding: 0 16px; font-size: 13px; font-weight: 600; box-shadow: none;
}}
.pica-submit:hover {{ background-color: shade({accent}, 0.92); }}
.pica-icon-btn {{
    background-color: {pill_bg}; background-image: none; color: {dim}; border: 1px solid {hair}; border-radius: 8px;
    min-width: 28px; min-height: 28px; padding: 0 6px; font-size: 12px; box-shadow: none;
}}
.pica-icon-btn:hover {{ background: {card_hover}; }}
.pica-title {{
    background: transparent; background-color: transparent; background-image: none; border: none; box-shadow: none; color: {ink};
    font-size: 30px; font-weight: 700; padding: 2px 4px;
}}
.pica-title:focus {{ border: none; box-shadow: none; }}
.pica-byline {{ font-size: 12px; color: {mute}; }}
.pica-block {{ background: transparent; background-image: none; border: 1px solid transparent; border-radius: 10px; padding: 2px 4px; }}
.pica-block.focused {{ border-color: {accent}; background: {hair_soft}; }}
.pica-block-text, .pica-block-text text {{
    background: transparent; color: {ink}; font-size: 14px;
     font-family: "Fixel Display", sans-serif;
}}
.pica-h2, .pica-h2 text {{ font-size: 22px; font-weight: 700; }}
.pica-h3, .pica-h3 text {{ font-size: 18px; font-weight: 700; }}
.pica-quote, .pica-quote text {{ font-style: italic; color: {ink}; font-size: 17px; font-weight: 500; }}
.pica-code, .pica-code text {{ font-family: monospace; font-size: 13px; }}
.pica-locked {{ background: {chip_bg}; border: 1px dashed {hair}; border-radius: 10px; padding: 10px 12px; }}
.pica-locked-label {{ font-size: 11px; color: {mute}; }}
.pica-block-kind {{ font-size: 10px; font-weight: 600; color: {mute}; }}
.pica-imageblock {{ background: transparent; border: none; border-radius: 0; padding: 0; }}
.pica-search entry {{ background-color: {search_bg}; color: {search_fg}; }}
.pica-imageframe {{ background: {card}; background-image: none; border: 1px solid {hair}; border-radius: 10px; min-height: 56px; color: {dim}; font-size: 12px; }}
.pica-warn-text {{ font-size: 11px; color: {danger}; }}
.pica-ok-text {{ font-size: 12px; font-weight: 500; color: {success}; }}
.pica-toolbar {{ background-color: {pill_bg}; background-image: none; border: 1px solid {hair}; border-radius: 10px; padding: 4px; }}
.pica-toolbar-btn {{ background: transparent; background-image: none; border: none; border-radius: 6px; min-height: 22px; min-width: 24px; padding: 0 6px; color: {ink}; font-size: 12px; box-shadow: none; }}
.pica-toolbar-btn:hover {{ background: {hair_soft}; }}
.pica-plus-btn {{ background-color: {pill_bg}; background-image: none; border: 1px solid {hair}; border-radius: 100px; min-width: 28px; min-height: 28px; color: {dim}; font-size: 16px; box-shadow: none; }}
.pica-plus-btn:hover {{ background: {card_hover}; }}
button.pica-plus-btn label {{ color: {dim}; font-weight: 700; }}
.pica-sep {{ font-size: 12px; color: {mute}; }}
.pica-footnotes {{ font-size: 12px; color: {mute}; }}
.pica-tabs {{ background: transparent; }}
.pica-tab {{ background: transparent; background-image: none; border: none; border-radius: 0; box-shadow: none; min-width: 0; padding: 0; min-height: 36px; font-size: 12px; font-weight: 500; color: {mute}; }}
.pica-tab:hover {{ color: {ink}; }}
.pica-tab.active {{ color: {ink}; font-weight: 600; }}
.pica-tab-underline {{ background-color: transparent; border-radius: 1px; min-height: 2px; }}
.pica-tab.active .pica-tab-underline {{ background-color: {accent}; }}
.pica-tab-badge {{ background-color: rgba(255,255,255,0.70); color: {ink}; border: 1px solid {hair}; border-radius: 100px; min-width: 16px; min-height: 16px; padding: 0 4px; font-size: 10px; font-weight: 600; }}
.pica-tab-badge.zero {{ background-color: transparent; color: {mute}; }}
.pica-group-label {{ font-size: 11px; font-weight: 600; color: {mute}; margin-top: 6px; }}
.pica-inserter-row {{ background: transparent; background-image: none; border: none; border-radius: 8px; box-shadow: none; min-height: 32px; padding: 0 10px; }}
.pica-inserter-row:hover {{ background: {card_hover}; }}
.pica-inserter-row:disabled {{ opacity: 0.45; }}
.pica-inserter-icon {{ font-size: 13px; color: {mute}; font-weight: 600; }}
.pica-inserter-label {{ font-size: 13px; color: {ink}; }}
.pica-hairline {{ background: {hair_soft}; min-height: 1px; }}
.pica-picker-row {{ background-color: {chip_bg}; background-image: none; border: 1px solid {hair_soft}; border-radius: 8px; min-height: 34px; padding: 0 10px; color: {ink}; font-size: 13px; box-shadow: none; }}
.pica-picker-row:hover {{ background-color: {card_hover}; }}
.pica-picker-row.selected {{ background-color: {card_sel}; border-color: {accent}; font-weight: 600; }}
.pica-toolbar-sep {{ min-width: 1px; background-color: {hair}; margin: 4px 4px; }}
scrollbar slider {{ background-color: {mute}; border-radius: 100px; min-width: 6px; min-height: 6px; opacity: 0.5; }}
scrollbar trough {{ background: transparent; }}
.pica-tabpane {{ padding: 16px; }}
.pica-scroll-plain, .pica-scroll-plain viewport {{ background: transparent; background-color: transparent; border: none; }}
.pica-scroll-plain undershoot, .pica-scroll-plain overshoot {{ background: transparent; }}
.pica-rail-heading {{ font-size: 12px; font-weight: 600; color: {ink}; }}
.pica-rail-divider {{ background-color: rgba(0,0,0,0.10); min-height: 1px; margin: 3px 0; }}
.pica-author-row {{ background: transparent; padding: 5px 0; }}
.pica-author-name {{ font-size: 13px; font-weight: 600; color: {ink}; }}
.pica-handle-btn {{ background: transparent; background-image: none; border: none; box-shadow: none; min-width: 12px; min-height: 18px; padding: 0; color: {mute}; font-size: 10px; font-weight: 600; }}
.pica-handle-btn:hover {{ color: {ink}; background: transparent; }}
.pica-x-btn {{ background: transparent; background-image: none; border: none; box-shadow: none; min-width: 18px; min-height: 18px; padding: 0; color: {ink}; font-size: 12px; }}
.pica-x-btn:hover {{ background: {hair_soft}; border-radius: 6px; }}
.pica-chip-x {{ background: transparent; background-image: none; border: none; box-shadow: none; min-width: 16px; min-height: 16px; padding: 0; color: {mute}; font-size: 10px; }}
.pica-chip-x:hover {{ color: {ink}; }}
.pica-du {{ font-size: 11px; color: {mute}; }}
.pica-field-label {{ font-size: 11px; font-weight: 600; color: {mute}; }}
.pica-entry {{ background: {input_bg}; color: {ink}; border: 1px solid {hair}; border-radius: 8px; min-height: 30px; padding: 0 10px; font-size: 12px; box-shadow: none; }}
.pica-entry:focus {{ border-color: {accent}; }}
.pica-textarea, .pica-textarea text {{ background: {input_bg}; color: {ink}; font-size: 12px; }}
.pica-textarea {{ border: 1px solid {dim}; border-radius: 8px; background-color: {input_bg}; }}
.pica-textarea text {{ background-color: transparent; }}
.pica-textarea:focus-within {{ border-color: {accent}; }}
.pica-textarea-box {{ border: 1px solid {hair_soft}; border-radius: 8px; background-color: rgba(255,255,255,0.52); }}
.pica-textarea-box:focus-within {{ border-color: {accent}; background-color: rgba(255,255,255,0.72); }}
.pica-textarea-inner, .pica-textarea-inner text {{ background: transparent; background-color: transparent; color: {ink}; font-size: 12px; border: none; }}
.pica-hint {{ font-size: 11px; color: {mute}; }}
.pica-chip {{ background-color: rgba(255,255,255,0.62); border: 1px solid {hair_soft}; border-radius: 8px; color: {ink}; font-size: 12px; font-weight: 500; min-height: 26px; padding: 0 4px 0 8px; box-shadow: none; }}
.pica-chip:hover {{ background-color: {card_hover}; }}
.pica-chip-label {{ font-size: 12px; color: {dim}; }}
.pica-row-box {{ background-color: {chip_bg}; background-image: none; border: 1px solid {hair_soft}; border-radius: 10px; padding: 8px 10px; }}
.pica-status-name {{ font-size: 13px; color: {dim}; }}
.pica-status-btn.active .pica-status-name {{ color: {ink}; font-weight: 600; }}
.pica-media-thumb {{ background-color: {tile_on}; border-radius: 8px; min-width: 64px; min-height: 48px; }}
.pica-note-card {{ background-color: rgba(180,83,9,0.12); border: 1px solid rgba(180,83,9,0.42); border-radius: 8px; padding: 10px 12px; }}
.pica-note-text {{ font-size: 12px; color: {dim}; }}
.pica-hit {{ font-size: 11px; color: {accent}; }}
.pica-check {{ font-size: 12px; color: {ink}; }}
.pica-check.missing {{ color: {danger}; }}
.pica-check.hint {{ color: {warning}; }}
.pica-check.ok {{ color: {success}; }}
.pica-modal-scrim {{ background-color: {scrim}; background-image: none; }}
.pica-modal {{ background-color: {editor_bg}; background-image: none; border: 1px solid {hair}; border-radius: 16px; padding: 20px; box-shadow: 0 12px 40px rgba(0,0,0,0.28); }}
.pica-ghost {{ background-color: {pill_bg}; background-image: none; color: {ink}; border: 1px solid {hair}; border-radius: 9px; min-height: 32px; padding: 0 12px; font-size: 12px; font-weight: 500; box-shadow: none; }}
.pica-ghost:hover {{ background-color: {card_hover}; }}
.pica-modal-close {{ background: transparent; background-image: none; border: none; box-shadow: none; min-width: 26px; min-height: 26px; padding: 0; color: {mute}; font-size: 15px; border-radius: 8px; }}
.pica-modal-close:hover {{ background-color: {hair_soft}; color: {ink}; }}
.pica-listitem {{ background-color: transparent; background-image: none; border: 1px solid transparent; border-radius: 8px; padding: 4px 8px; min-height: 28px; color: {ink}; font-size: 13px; font-weight: 500; box-shadow: none; }}
.pica-listitem:hover {{ background-color: {hair_soft}; border-color: {hair_soft}; }}
.pica-listitem:focus {{ border-color: {accent}; background: {input_bg}; }}
.pica-check-btn {{ padding: 2px 0; }}
.pica-media-title {{ font-size: 13px; font-weight: 600; color: {ink}; }}
.pica-media-alt {{ font-size: 11px; color: {mute}; }}
.pica-selected-note {{ font-size: 12px; font-weight: 600; color: {accent}; }}
.pica-imageframe label {{ font-size: 13px; font-weight: 600; color: {dim}; }}
.pica-modal-title {{ font-size: 17px; font-weight: 600; color: {ink}; }}
.pica-input-dark {{ background: {input_bg_dark}; color: {ink}; border: 1px solid {hair}; border-radius: 100px; min-height: 32px; padding: 0 10px; font-size: 13px; }}
.pica-input-dark:focus {{ border-color: {accent}; }}
.pica-toast {{ background: {ink}; color: {root_bg}; border-radius: 10px; padding: 8px 12px; font-size: 12px; }}
.pica-login-card {{ background-color: {editor_bg}; border: 1px solid {hair}; border-radius: 16px; padding: 24px; box-shadow: 0 10px 30px rgba(0,0,0,0.10); }}
.pica-login-title {{ font-size: 20px; font-weight: 700; color: {ink}; }}
.pica-login-text {{ font-size: 12px; color: {mute}; }}
.pica-error {{ font-size: 12px; color: {danger}; }}
.pica-banner {{ background-color: rgba(180,83,9,0.16); border: 1px solid rgba(180,83,9,0.35); border-radius: 8px; padding: 8px 12px; }}
.pica-banner-text {{ font-size: 12px; color: {ink}; }}
.pica-offline-banner {{ background-color: rgba(180,83,9,0.10); border: 1px solid rgba(180,83,9,0.45); border-radius: 8px; padding: 8px 12px; }}
.pica-offline-banner-text {{ font-size: 12px; color: {ink}; }}
.pica-offline-icon {{ font-size: 14px; font-weight: 700; color: {warning}; }}
.pica-media-tile {{ background: {card}; border: 1px solid {hair_soft}; border-radius: 10px; padding: 10px; }}
.pica-media-tile:hover {{ background: {card_hover}; }}
.pica-media-tile.selected {{ background: {card_sel}; border: 2px solid {accent}; }}
.pica-picker-cell {{ background: {card}; background-image: none; border: 1px solid {hair_soft}; border-radius: 10px; padding: 0; box-shadow: none; min-height: 138px; }}
.pica-picker-cell:hover {{ background: {card_hover}; }}
.pica-picker-cell.selected {{ background: {card_sel}; border: 2px solid {accent}; }}
.pica-picker-thumb {{ background-color: {tile_on}; border-radius: 8px; min-height: 84px; }}
.pica-picker-title {{ font-size: 11px; font-weight: 500; color: {ink}; }}
.pica-preview-caption {{ font-size: 13px; color: {ink}; }}
.pica-preview-credit {{ font-size: 12px; color: {mute}; }}
.pica-imageframe-icon {{ font-size: 26px; color: {mute}; }}
.pica-field-error {{ font-size: 11px; color: {danger}; }}
entry.pica-entry.error {{ border-color: {danger}; }}
.pica-combo {{ background-color: {input_bg}; background-image: none; border: 1px solid {hair}; border-radius: 8px; min-height: 30px; color: {ink}; font-size: 12px; padding: 0 10px; box-shadow: none; }}
.pica-combo button {{ background: transparent; background-image: none; border: none; box-shadow: none; color: {ink}; padding: 0 4px; min-height: 28px; }}
.pica-combo button:hover {{ background: transparent; }}
.pica-combo arrow {{ color: {mute}; }}
.pica-popover {{ background-color: {editor_bg}; background-image: none; border: 1px solid {hair}; border-radius: 10px; box-shadow: 0 8px 24px rgba(0,0,0,0.18); }}
.pica-popover box {{ background: transparent; }}
.pica-danger {{ color: {danger}; }}
.pica-conflict-card {{ background-color: {card}; background-image: none; border: 1px solid {hair}; border-radius: 10px; padding: 10px 12px; }}
.pica-conflict-changed {{ font-size: 13px; color: {ink}; }}
.pica-danger-btn {{ background-color: {danger}; background-image: none; color: #FFFFFF; border: 1px solid transparent; border-radius: 9px; min-height: 32px; padding: 0 12px; font-size: 12px; font-weight: 600; box-shadow: none; }}
.pica-danger-btn label {{ color: #FFFFFF; }}
.pica-revision-row {{ background: transparent; background-image: none; border: 1px solid transparent; border-radius: 8px; padding: 0; box-shadow: none; }}
.pica-revision-row:hover {{ background-color: {card_hover}; }}
.pica-revision-row.selected {{ background-color: {card_sel}; border-color: {accent}; }}
.pica-diff-added-label {{ font-size: 11px; color: {success}; }}
.pica-diff-removed-label {{ font-size: 11px; color: {danger}; }}
.pica-diff-text {{ font-size: 12px; color: {ink}; }}
.pica-diff-box {{ background: transparent; }}
.pica-diff-line {{ border-radius: 6px; padding: 4px 8px; }}
.pica-diff-line.added {{ background-color: rgba(21,128,61,0.12); }}
.pica-diff-line.removed {{ background-color: rgba(220,38,38,0.10); }}
.pica-diff-line.context {{ background-color: {hair_soft}; }}
.pica-diff-line.added .pica-diff-text {{ color: {success}; }}
.pica-diff-line.removed .pica-diff-text {{ color: {danger}; }}
.pica-diff-line.context .pica-diff-text {{ color: {mute}; }}
.pica-imageframe image {{ border-radius: 8px; }}
.pica-logo {{ padding: 0; }}
.pica-export-row {{ background: {chip_bg}; border: 1px solid {hair_soft}; border-radius: 10px; padding: 10px 12px; }}
.pica-warning-row {{ background: rgba(220,38,38,0.08); border: 1px solid rgba(220,38,38,0.25); border-radius: 8px; padding: 8px 12px; }}
.pica-checkmark {{ color: {success}; font-size: 12px; }}
.pica-dotsep {{ color: {mute}; }}
.pica-diff-add {{ color: {success}; }}
.pica-diff-del {{ color: {danger}; }}
.pica-bullet {{ font-size: 16px; font-weight: 700; color: {ink}; }}
.pica-empty {{ font-size: 12px; color: {mute}; }}
.pica-offline-row {{ background: {card}; border: 1px solid {hair_soft}; border-radius: 12px; padding: 12px 16px; }}
"#
    )
}

pub fn install(window: &gtk::Window) {
    let provider = gtk::CssProvider::new();
    let mut initial = preferences::current();
    if std::env::var_os("FINN_PICA_DARK").is_some() {
        initial.dark = true;
    }
    if std::env::var_os("FINN_PICA_LIGHT").is_some() {
        initial.dark = false;
    }
    let _ = provider.load_from_data(css(&initial).as_bytes());
    if let Some(screen) = gtk::gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_USER + 1,
        );
    }
    preferences::subscribe_widget(window, move |_, pref| {
        let _ = provider.load_from_data(css(pref).as_bytes());
    });
}

/// Make the bundled Fixel Display available to fontconfig on machines that
/// do not ship FinnOS fonts. FinnOS itself installs the font system wide.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radii_follow_the_ui_scale() {
        let pref = preferences::Preferences {
            dark: false,
            reduced: false,
            accent: None,
        };
        let text = css(&pref);
        let allowed = ["0", "1px", "6px", "8px", "9px", "10px", "12px", "16px", "100px"];
        let mut seen = 0usize;
        let mut rest = text.as_str();
        while let Some(pos) = rest.find("border-radius:") {
            rest = &rest[pos + "border-radius:".len()..];
            let end = rest.find(';').expect("radius ends with ;");
            let value = rest[..end].trim();
            assert!(allowed.contains(&value), "unexpected border-radius {value}");
            seen += 1;
            rest = &rest[end + 1..];
        }
        assert!(seen >= 40, "expected radius declarations, saw {seen}");
    }

    #[test]
    fn paddings_follow_the_ui_scale() {
        let pref = preferences::Preferences {
            dark: false,
            reduced: false,
            accent: None,
        };
        let text = css(&pref);
        for forbidden in ["padding: 3px;", "padding: 0 5px;", "padding: 8px 14px;", "padding: 26px 28px;"] {
            assert!(!text.contains(forbidden), "off-scale padding {forbidden}");
        }
    }
}
