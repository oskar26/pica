//! Lossless Gutenberg block model.
//!
//! Every block keeps the exact source substring it was parsed from. A block
//! that was not edited, or that the app cannot edit, is written back byte for
//! byte. This is the promise the concept makes for unknown, plugin and
//! container blocks, and it is what makes a round trip through Pica safe.

use serde_json::{Map, Value};

/// Synthetic entry for HTML between real blocks. Not a WordPress block name.
pub const FREE_HTML: &str = "#free";

#[derive(Clone, Debug, Default)]
pub struct Block {
    /// Namespace-qualified name, e.g. `core/paragraph` or `acme/poll`.
    pub name: String,
    pub attrs: Map<String, Value>,
    /// Leaf blocks: the editable inner markup. Containers: exact source.
    pub inner_html: String,
    /// Container blocks: parsed children, including synthetic `#free` entries.
    pub inner_blocks: Vec<Block>,
    /// Exact original substring from the opening comment to the closing one.
    pub raw: String,
    pub locked: bool,
    /// Set when the user changed the block; only then is `raw` replaced.
    pub dirty: bool,
    /// Every note id stored in `metadata.noteId`, in source order.
    pub note_ids: Vec<String>,
}

impl Block {
    pub fn is_free(&self) -> bool {
        self.name == FREE_HTML
    }

    pub fn attr_str(&self, key: &str) -> Option<&str> {
        self.attrs.get(key).and_then(Value::as_str)
    }

    pub fn attr_bool(&self, key: &str) -> Option<bool> {
        self.attrs.get(key).and_then(Value::as_bool)
    }

    pub fn attr_i64(&self, key: &str) -> Option<i64> {
        self.attrs.get(key).and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_f64().map(|f| f as i64))
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
    }

    pub fn short_name(&self) -> &str {
        self.name.strip_prefix("core/").unwrap_or(&self.name)
    }
}

pub fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

struct Delimiter {
    closing: bool,
    self_closing: bool,
    attrs_invalid: bool,
    name: String,
    attrs: Map<String, Value>,
    end: usize,
}

fn is_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b':')
}

fn starts_at(source: &str, pos: usize, pat: &str) -> bool {
    source.as_bytes().get(pos..).is_some_and(|rest| rest.starts_with(pat.as_bytes()))
}

fn skip_space(source: &str, pos: &mut usize) {
    let bytes = source.as_bytes();
    while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
}

fn find_json_end(source: &str, start: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    let mut i = start;
    while i < bytes.len() {
        let ch = bytes[i];
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == b'\\' {
                escaped = true;
            } else if ch == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if ch == b'"' {
            in_string = true;
        } else if ch == b'{' {
            depth += 1;
        } else if ch == b'}' {
            if depth > 0 {
                depth -= 1;
            }
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn note_ids_from_attrs(attrs: &Map<String, Value>) -> Vec<String> {
    fn push_value(value: &Value, ids: &mut Vec<String>) {
        match value {
            Value::String(s) if !s.is_empty() => ids.push(s.clone()),
            Value::Number(n) => ids.push(n.to_string()),
            Value::Array(items) => {
                for item in items {
                    push_value(item, ids);
                }
            }
            _ => {}
        }
    }
    let mut ids = Vec::new();
    if let Some(metadata) = attrs.get("metadata") {
        for key in ["noteId", "note_id", "noteID"] {
            if let Some(value) = metadata.get(key) {
                push_value(value, &mut ids);
                break;
            }
        }
    }
    ids
}

fn parse_delimiter(source: &str, position: usize, error: &mut Option<String>) -> Option<Delimiter> {
    if !starts_at(source, position, "<!--") {
        return None;
    }
    let mut p = position + 4;
    skip_space(source, &mut p);

    let mut closing = false;
    if source.as_bytes().get(p) == Some(&b'/') {
        closing = true;
        p += 1;
        skip_space(source, &mut p);
    }

    if !starts_at(source, p, "wp:") {
        return None;
    }
    p += 3;

    let name_start = p;
    let bytes = source.as_bytes();
    while p < bytes.len() && is_name_byte(bytes[p]) {
        if starts_at(source, p, "-->") {
            break;
        }
        p += 1;
    }
    let mut name = source[name_start..p].to_string();
    if name.is_empty() {
        return None;
    }
    let mut self_closing = false;
    if !closing && name.ends_with('/') && starts_at(source, p, "-->") {
        name.pop();
        self_closing = true;
    }
    if !name.contains('/') {
        name = format!("core/{name}");
    }

    skip_space(source, &mut p);

    let mut attrs = Map::new();
    let mut attrs_invalid = false;
    if !closing && source.as_bytes().get(p) == Some(&b'{') {
        match find_json_end(source, p) {
            None => {
                attrs_invalid = true;
                if error.is_none() {
                    *error = Some(format!("unterminated JSON attributes in block {name}"));
                }
                let comment_end = source[p..].find("-->").map(|off| p + off)?;
                return Some(Delimiter {
                    closing,
                    self_closing,
                    attrs_invalid,
                    name,
                    attrs,
                    end: comment_end + 3,
                });
            }
            Some(json_end) => {
                let json = &source[p..=json_end];
                match serde_json::from_str::<Value>(json) {
                    Ok(Value::Object(object)) => attrs = object,
                    Ok(_) => {
                        attrs_invalid = true;
                        if error.is_none() {
                            *error = Some(format!("invalid JSON attributes in block {name}"));
                        }
                    }
                    Err(err) => {
                        attrs_invalid = true;
                        if error.is_none() {
                            *error = Some(format!("invalid JSON attributes in block {name}: {err}"));
                        }
                    }
                }
                p = json_end + 1;
                skip_space(source, &mut p);
            }
        }
    }

    if !closing && source.as_bytes().get(p) == Some(&b'/') {
        self_closing = true;
        p += 1;
        skip_space(source, &mut p);
    }

    if starts_at(source, p, "-->") {
        return Some(Delimiter {
            closing,
            self_closing,
            attrs_invalid,
            name,
            attrs,
            end: p + 3,
        });
    }

    // Tolerate spacing and a slash that ended up before the delimiter.
    let comment_end = source[p..].find("-->").map(|off| p + off)?;
    let between = source[p..comment_end].trim();
    if between.is_empty() {
        return Some(Delimiter {
            closing,
            self_closing,
            attrs_invalid,
            name,
            attrs,
            end: comment_end + 3,
        });
    }
    if between == "/" && !closing {
        return Some(Delimiter {
            closing,
            self_closing: true,
            attrs_invalid,
            name,
            attrs,
            end: comment_end + 3,
        });
    }
    None
}

fn find_block_end(
    source: &str,
    opening: &Delimiter,
    error: &mut Option<String>,
) -> Option<(Option<usize>, usize)> {
    if opening.self_closing {
        return Some((None, opening.end));
    }
    let mut stack = vec![opening.name.clone()];
    let mut position = opening.end;
    while position < source.len() {
        let Some(rel) = source[position..].find("<!--") else {
            break;
        };
        let comment_start = position + rel;
        let Some(candidate) = parse_delimiter(source, comment_start, error) else {
            position = comment_start + 4;
            continue;
        };
        position = candidate.end;
        if candidate.closing {
            if stack.last().map(String::as_str) == Some(candidate.name.as_str()) {
                stack.pop();
                if stack.is_empty() {
                    return Some((Some(comment_start), candidate.end));
                }
            } else if error.is_none() {
                *error = Some(format!("mismatched closing block {}", candidate.name));
            }
        } else if !candidate.self_closing {
            stack.push(candidate.name.clone());
        }
    }
    if error.is_none() {
        *error = Some(format!("unclosed block {}", opening.name));
    }
    None
}

fn free_block(source: &str) -> Block {
    Block {
        name: FREE_HTML.to_string(),
        inner_html: source.to_string(),
        raw: source.to_string(),
        locked: true,
        ..Block::default()
    }
}

fn parse_sequence(source: &str, error: &mut Option<String>) -> Vec<Block> {
    let mut result = Vec::new();
    let mut position = 0usize;
    let mut free_start = 0usize;
    let size = source.len();

    while position < size {
        let Some(rel) = source[position..].find("<!--") else {
            break;
        };
        let comment_start = position + rel;
        let Some(delimiter) = parse_delimiter(source, comment_start, error) else {
            position = comment_start + 4;
            continue;
        };

        if comment_start > free_start {
            result.push(free_block(&source[free_start..comment_start]));
        }

        if delimiter.closing {
            // A stray closing comment is preserved as free HTML.
            result.push(free_block(&source[comment_start..delimiter.end]));
            position = delimiter.end;
            free_start = position;
            continue;
        }

        let Some((close_start, block_end)) = find_block_end(source, &delimiter, error) else {
            // Preserve the rest verbatim instead of guessing where it ends.
            result.push(free_block(&source[comment_start..size]));
            position = size;
            free_start = size;
            break;
        };

        let note_ids = note_ids_from_attrs(&delimiter.attrs);
        let mut block = Block {
            name: delimiter.name.clone(),
            attrs: delimiter.attrs.clone(),
            raw: source[comment_start..block_end].to_string(),
            locked: delimiter.attrs_invalid || !is_supported(&delimiter.name),
            note_ids,
            ..Block::default()
        };
        if !delimiter.self_closing {
            let inner_end = close_start.unwrap_or(block_end);
            block.inner_html = source[delimiter.end..inner_end].to_string();
            let mut inner_error = None;
            block.inner_blocks = parse_sequence(&block.inner_html, &mut inner_error);
            if error.is_none() {
                *error = inner_error;
            }
        }
        result.push(block);
        position = block_end;
        free_start = position;
    }

    if free_start < size {
        result.push(free_block(&source[free_start..size]));
    }
    result
}

/// Parse a WordPress post content string. On malformed markup the function
/// still returns everything it could read and reports the first problem.
pub fn parse_blocks(content: &str) -> (Vec<Block>, Option<String>) {
    let mut error = None;
    let blocks = parse_sequence(content, &mut error);
    (blocks, error)
}

// ---------------------------------------------------------------------------
// Registry
// ---------------------------------------------------------------------------

pub fn is_editable_name(name: &str) -> bool {
    matches!(
        name,
        "core/paragraph"
            | "core/heading"
            | "core/list"
            | "core/list-item"
            | "core/quote"
            | "core/pullquote"
            | "core/verse"
            | "core/preformatted"
            | "core/code"
    )
}

pub fn is_supported(name: &str) -> bool {
    is_editable_name(name) || matches!(name, "core/separator" | "core/spacer")
}

/// True when this block can be changed in the editor right now.
/// True when the block has child blocks beyond free HTML wrappers.
pub fn has_real_inner_blocks(block: &Block) -> bool {
    block.inner_blocks.iter().any(|b| !b.is_free())
}

pub fn editable(block: &Block) -> bool {
    if block.locked || block.is_free() {
        return false;
    }
    match block.name.as_str() {
        "core/list" | "core/quote" | "core/pullquote" | "core/list-item" => {
            !has_real_inner_blocks(block)
        }
        "core/separator" | "core/spacer" => true,
        other => is_editable_name(other),
    }
}

pub fn kind_label(name: &str, english: bool) -> &'static str {
    match name {
        "core/paragraph" => if english { "Paragraph" } else { "Absatz" },
        "core/heading" => if english { "Heading" } else { "Überschrift" },
        "core/list" => if english { "List" } else { "Liste" },
        "core/list-item" => if english { "List item" } else { "Listenpunkt" },
        "core/quote" => if english { "Quote" } else { "Zitat" },
        "core/pullquote" => if english { "Pull quote" } else { "Pullquote" },
        "core/verse" => if english { "Verse" } else { "Vers" },
        "core/preformatted" => if english { "Preformatted" } else { "Vorformatiert" },
        "core/code" => if english { "Code" } else { "Code" },
        "core/separator" => if english { "Divider" } else { "Trennlinie" },
        "core/spacer" => if english { "Spacer" } else { "Abstand" },
        "core/image" => if english { "Image" } else { "Bild" },
        "core/footnotes" => if english { "Footnotes" } else { "Fußnoten" },
        "core/gallery" => if english { "Gallery" } else { "Galerie" },
        "core/table" => if english { "Table" } else { "Tabelle" },
        "core/details" => if english { "Details" } else { "Details" },
        "core/media-text" => if english { "Media & text" } else { "Medien mit Text" },
        "core/embed" => if english { "Embed" } else { "Einbettung" },
        "core/button" => if english { "Button" } else { "Button" },
        "core/columns" => if english { "Columns" } else { "Spalten" },
        "core/group" => if english { "Group" } else { "Gruppe" },
        "core/cover" => if english { "Cover" } else { "Cover" },
        "core/html" => if english { "Custom HTML" } else { "Eigenes HTML" },
        "core/shortcode" => if english { "Shortcode" } else { "Shortcode" },
        FREE_HTML => if english { "HTML" } else { "HTML" },
        _ => if english { "Block" } else { "Block" },
    }
}

/// Kinds offered by the block inserter, in the order the menu shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewBlockKind {
    Paragraph,
    Heading2,
    Heading3,
    Heading4,
    List,
    OrderedList,
    Quote,
    Pullquote,
    Verse,
    Preformatted,
    Code,
    Separator,
    Spacer,
}

pub const INSERTER_KINDS: &[NewBlockKind] = &[
    NewBlockKind::Paragraph,
    NewBlockKind::Heading2,
    NewBlockKind::Heading3,
    NewBlockKind::Heading4,
    NewBlockKind::List,
    NewBlockKind::OrderedList,
    NewBlockKind::Quote,
    NewBlockKind::Pullquote,
    NewBlockKind::Verse,
    NewBlockKind::Preformatted,
    NewBlockKind::Code,
    NewBlockKind::Separator,
    NewBlockKind::Spacer,
];

impl NewBlockKind {
    pub fn label(self, english: bool) -> &'static str {
        match self {
            NewBlockKind::Paragraph => if english { "Paragraph" } else { "Absatz" },
            NewBlockKind::Heading2 => if english { "Heading 2" } else { "Überschrift 2" },
            NewBlockKind::Heading3 => if english { "Heading 3" } else { "Überschrift 3" },
            NewBlockKind::Heading4 => if english { "Heading 4" } else { "Überschrift 4" },
            NewBlockKind::List => if english { "Bulleted list" } else { "Liste" },
            NewBlockKind::OrderedList => if english { "Numbered list" } else { "Nummerierte Liste" },
            NewBlockKind::Quote => if english { "Quote" } else { "Zitat" },
            NewBlockKind::Pullquote => if english { "Pull quote" } else { "Pullquote" },
            NewBlockKind::Verse => if english { "Verse" } else { "Vers" },
            NewBlockKind::Preformatted => if english { "Preformatted" } else { "Vorformatiert" },
            NewBlockKind::Code => if english { "Code" } else { "Code" },
            NewBlockKind::Separator => if english { "Divider" } else { "Trennlinie" },
            NewBlockKind::Spacer => if english { "Spacer" } else { "Abstand" },
        }
    }

    pub fn create(self) -> Block {
        let mut block = Block { dirty: true, ..Block::default() };
        match self {
            NewBlockKind::Paragraph => {
                block.name = "core/paragraph".into();
                block.inner_html = String::new();
            }
            NewBlockKind::Heading2 | NewBlockKind::Heading3 | NewBlockKind::Heading4 => {
                let level = match self {
                    NewBlockKind::Heading2 => 2,
                    NewBlockKind::Heading3 => 3,
                    _ => 4,
                };
                block.name = "core/heading".into();
                block.attrs.insert("level".into(), Value::from(level));
                block.inner_html = String::new();
            }
            NewBlockKind::List | NewBlockKind::OrderedList => {
                block.name = "core/list".into();
                if self == NewBlockKind::OrderedList {
                    block.attrs.insert("ordered".into(), Value::Bool(true));
                }
                block.inner_html = String::new();
            }
            NewBlockKind::Quote => {
                block.name = "core/quote".into();
                block.inner_html = String::new();
            }
            NewBlockKind::Pullquote => {
                block.name = "core/pullquote".into();
                block.inner_html = String::new();
            }
            NewBlockKind::Verse => {
                block.name = "core/verse".into();
                block.inner_html = String::new();
            }
            NewBlockKind::Preformatted => {
                block.name = "core/preformatted".into();
                block.inner_html = String::new();
            }
            NewBlockKind::Code => {
                block.name = "core/code".into();
                block.inner_html = String::new();
            }
            NewBlockKind::Separator => {
                block.name = "core/separator".into();
                block.locked = false;
            }
            NewBlockKind::Spacer => {
                block.name = "core/spacer".into();
                block.attrs.insert("height".into(), Value::from("100px"));
            }
        }
        block
    }
}

// ---------------------------------------------------------------------------
// Editing text
// ---------------------------------------------------------------------------

/// Strip one outer `<tag ...>...</tag>` wrapper when the block's inner markup
/// carries it. WordPress writes both shapes: paragraph inner text is usually
/// bare, while quotes and footnotes wrap it.
fn strip_outer(inner: &str, tag: &str) -> String {
    let trimmed = inner.trim();
    let open_prefix = format!("<{tag}");
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with(&open_prefix.to_ascii_lowercase()) {
        if let Some(gt) = trimmed.find('>') {
            let close = format!("</{tag}>").to_ascii_lowercase();
            if lower.ends_with(&close) {
                let end = trimmed.len() - close.len();
                if end >= gt + 1 {
                    return trimmed[gt + 1..end].to_string();
                }
            }
            return trimmed[gt + 1..].to_string();
        }
    }
    trimmed.to_string()
}

/// Text shown in the block editor. Inline markup is reduced to its text for
/// display; see `set_editable_text` for what a save writes back.
fn paragraph_texts(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    loop {
        let lower = rest.to_ascii_lowercase();
        let Some(start) = lower.find("<p") else { break };
        let Some(gt_rel) = rest[start..].find('>') else { break };
        let content_start = start + gt_rel + 1;
        let lower_content = rest[content_start..].to_ascii_lowercase();
        let Some(end_rel) = lower_content.find("</p>") else { break };
        let text = rest[content_start..content_start + end_rel].trim().to_string();
        if !text.is_empty() {
            out.push(text);
        }
        rest = &rest[content_start + end_rel + 4..];
    }
    out
}

pub fn editable_text(block: &Block) -> String {
    match block.name.as_str() {
        "core/paragraph" => plain_text(&strip_outer(&block.inner_html, "p"))
            .trim()
            .to_string(),
        "core/heading" => {
            let level = block.attr_i64("level").unwrap_or(2).clamp(1, 6);
            plain_text(&strip_outer(&block.inner_html, &format!("h{level}")))
                .trim()
                .to_string()
        }
        "core/list" => {
            let inner = block.inner_html.trim();
            if inner.is_empty() {
                return String::new();
            }
            let body = if starts_with_tag(inner, "ul") || starts_with_tag(inner, "ol") {
                let open_end = inner.find('>').map(|i| i + 1).unwrap_or(0);
                let close_start = inner.rfind("</").unwrap_or(inner.len());
                inner[open_end.min(close_start)..close_start].to_string()
            } else {
                inner.to_string()
            };
            let mut items = Vec::new();
            let mut rest = body.as_str();
            loop {
                let lower = rest.to_ascii_lowercase();
                let Some(start) = lower.find("<li") else { break };
                let Some(gt) = rest[start..].find('>') else { break };
                let content_start = start + gt + 1;
                let lower_content = rest[content_start..].to_ascii_lowercase();
                let end_rel = lower_content.find("</li>").unwrap_or(rest.len() - content_start);
                items.push(
                    plain_text(&rest[content_start..content_start + end_rel])
                        .trim()
                        .to_string(),
                );
                let next = content_start + end_rel + 5;
                if next >= rest.len() {
                    break;
                }
                rest = &rest[next..];
            }
            items.join("\n")
        }
        "core/list-item" => plain_text(&strip_outer(&block.inner_html, "li"))
            .trim()
            .to_string(),
        "core/quote" => {
            let body = strip_outer(&block.inner_html, "blockquote");
            let paragraphs = paragraph_texts(&body);
            if paragraphs.is_empty() {
                plain_text(&body).trim().to_string()
            } else {
                paragraphs
                    .iter()
                    .map(|p| plain_text(p).trim().to_string())
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        "core/pullquote" => {
            let body = strip_outer(&block.inner_html, "figure");
            let body = strip_outer(&body, "blockquote");
            let paragraphs = paragraph_texts(&body);
            if paragraphs.is_empty() {
                plain_text(&body).trim().to_string()
            } else {
                paragraphs
                    .iter()
                    .map(|p| plain_text(p).trim().to_string())
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        "core/verse" | "core/preformatted" => strip_outer(&block.inner_html, "pre"),
        "core/code" => {
            let body = strip_outer(&block.inner_html, "pre");
            strip_outer(&body, "code")
        }
        _ => String::new(),
    }
}

/// Write edited text into the block and mark it dirty.
///
/// The editor works on plain text per block in this rebuild, so the text is
/// escaped on the way in. Inline markup that was in the block before is not
/// carried over once the text changes; the status document lists this as a
/// phase 2 item (inline formatting toolbar).
pub fn set_editable_text(block: &mut Block, text: &str) {
    if !editable(block) {
        return;
    }
    if text == editable_text(block) {
        return;
    }
    match block.name.as_str() {
        "core/list" => {
            let mut html = String::new();
            for line in text.lines() {
                let line = line.trim_end();
                if line.trim().is_empty() {
                    continue;
                }
                html.push_str(&format!("<li>{}</li>\n", escape_html(line)));
            }
            block.inner_html = html;
        }
        "core/quote" => {
            let mut html = String::new();
            let mut any = false;
            for line in text.lines() {
                let line = line.trim_end();
                if line.trim().is_empty() && !any {
                    continue;
                }
                any = true;
                html.push_str(&format!("<p>{}</p>\n", escape_html(line)));
            }
            block.inner_html = html;
        }
        "core/pullquote" => {
            block.inner_html = format!("<blockquote><p>{}</p></blockquote>", escape_html(text.trim()));
        }
        _ => {
            block.inner_html = escape_html(text);
        }
    }
    block.dirty = true;
}

pub fn set_heading_level(block: &mut Block, level: i64) {
    if block.name != "core/heading" {
        return;
    }
    let level = level.clamp(1, 6);
    block.attrs.insert("level".into(), Value::from(level));
    block.dirty = true;
}

pub fn toggle_list_ordered(block: &mut Block) {
    if block.name != "core/list" {
        return;
    }
    let ordered = block.attr_bool("ordered").unwrap_or(false);
    if ordered {
        block.attrs.remove("ordered");
    } else {
        block.attrs.insert("ordered".into(), Value::Bool(true));
    }
    block.dirty = true;
}

pub fn mark_dirty(block: &mut Block) {
    if editable(block) {
        block.dirty = true;
    }
}

// ---------------------------------------------------------------------------
// Serializer
// ---------------------------------------------------------------------------

fn serialized_attributes(attrs: &Map<String, Value>) -> String {
    if attrs.is_empty() {
        return String::new();
    }
    let mut text = serde_json::to_string(attrs).unwrap_or_default();
    // A literal -- inside an HTML comment can close it early. WordPress
    // escapes the pair as two unicode escapes that JSON reads back intact.
    text = text.replace("--", "\\u002d\\u002d");
    text
}

fn attribute_suffix(attrs: &Map<String, Value>) -> String {
    let json = serialized_attributes(attrs);
    if json.is_empty() {
        String::new()
    } else {
        format!(" {json}")
    }
}

pub fn comment_open(name: &str, attrs: &Map<String, Value>) -> String {
    let short = name.strip_prefix("core/").unwrap_or(name);
    format!("<!-- wp:{short}{} -->", attribute_suffix(attrs))
}

pub fn comment_close(name: &str) -> String {
    let short = name.strip_prefix("core/").unwrap_or(name);
    format!("<!-- /wp:{short} -->")
}

fn wrap_block(name: &str, attrs: &Map<String, Value>, inner: &str) -> String {
    format!("{}\n{}\n{}", comment_open(name, attrs), inner, comment_close(name))
}

fn self_closing_block(name: &str, attrs: &Map<String, Value>) -> String {
    let short = name.strip_prefix("core/").unwrap_or(name);
    format!("<!-- wp:{short}{} /-->", attribute_suffix(attrs))
}

fn trimmed(value: &str) -> &str {
    value.trim()
}

fn starts_with_tag(html: &str, tag: &str) -> bool {
    let t = html.trim_start();
    let lower = t.to_ascii_lowercase();
    let prefix = format!("<{}", tag.to_ascii_lowercase());
    if !lower.starts_with(&prefix) {
        return false;
    }
    matches!(lower.as_bytes().get(prefix.len()), Some(b' ') | Some(b'/') | Some(b'>') | Some(b'\t') | Some(b'\n') | Some(b'\r'))
}

fn contains_tag_name(html: &str, tag: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    let needle = format!("<{}", tag.to_ascii_lowercase());
    let mut start = 0;
    while let Some(pos) = lower[start..].find(&needle) {
        let at = start + pos + needle.len();
        if matches!(lower.as_bytes().get(at), Some(b' ') | Some(b'/') | Some(b'>') | Some(b'\t') | Some(b'\n') | Some(b'\r')) {
            return true;
        }
        start = at;
    }
    false
}

fn text_alignment(attrs: &Map<String, Value>) -> Option<String> {
    for key in ["align", "textAlign"] {
        if let Some(v) = attrs.get(key).and_then(Value::as_str) {
            if matches!(v, "left" | "center" | "right") {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn class_value_from_tag(tag: &str) -> Vec<String> {
    let lower = tag.to_ascii_lowercase();
    let Some(pos) = lower.find("class=") else {
        return Vec::new();
    };
    let rest = &tag[pos + 6..];
    let quote = rest.chars().next().unwrap_or('"');
    if quote != '"' && quote != '\'' {
        return Vec::new();
    }
    rest[1..]
        .split(quote)
        .next()
        .unwrap_or("")
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

fn merge_classes(existing: &[String], required: &[String], removals: &[String]) -> Vec<String> {
    let mut out: Vec<String> = existing
        .iter()
        .filter(|c| !removals.iter().any(|r| c.starts_with(r.as_str())))
        .cloned()
        .collect();
    for class in required {
        if !out.iter().any(|c| c == class) {
            out.push(class.clone());
        }
    }
    out
}

fn set_class_on_tag(tag: &str, classes: &[String]) -> String {
    let open_end = tag.find('>').unwrap_or(tag.len());
    let head = &tag[..open_end];
    let tail = &tag[open_end..];
    let lower = head.to_ascii_lowercase();
    let mut updated = head.to_string();
    if let Some(pos) = lower.find("class=") {
        let rest = &head[pos + 6..];
        if let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') {
            if let Some(close_rel) = rest[1..].find(quote) {
                let end_idx = pos + 6 + 1 + close_rel + 1;
                updated = format!("{}class=\"{}\"{}", &head[..pos], classes.join(" "), &head[end_idx..]);
                return format!("{updated}{tail}");
            }
        }
    }
    if classes.is_empty() {
        return tag.to_string();
    }
    format!("{head} class=\"{}\"{tail}", classes.join(" "))
}

fn paragraph_markup(inner: &str, attrs: &Map<String, Value>) -> String {
    let mut required = Vec::new();
    let alignment = text_alignment(attrs);
    if let Some(align) = &alignment {
        required.push(format!("has-text-align-{align}"));
    }
    let drop_cap = attrs.get("dropCap").and_then(Value::as_bool).unwrap_or(false);
    if drop_cap && alignment.as_deref() != Some("center") && alignment.as_deref() != Some("right") {
        required.push("has-drop-cap".to_string());
    }
    let mut removals = Vec::new();
    if attrs.contains_key("align") || attrs.contains_key("textAlign") {
        removals.push("has-text-align-".to_string());
    }
    if attrs.contains_key("dropCap") {
        removals.push("has-drop-cap".to_string());
    }

    let t = inner.trim_start();
    let lower = t.to_ascii_lowercase();
    let starts = lower.starts_with("<p>") || lower.starts_with("<p ") || lower.starts_with("<p\t");
    if starts {
        if let Some(gt) = t.find('>') {
            let tag = &t[..=gt];
            let rest = &t[gt + 1..];
            let closing = rest.trim_end();
            let body = closing
                .strip_suffix("</p>")
                .or_else(|| closing.strip_suffix("</P>"))
                .unwrap_or(rest);
            let existing = class_value_from_tag(tag);
            let merged = merge_classes(&existing, &required, &removals);
            return format!("{}{}", set_class_on_tag(tag, &merged), body);
        }
    }
    let merged = merge_classes(&[], &required, &[]);
    if merged.is_empty() {
        format!("<p>{inner}</p>")
    } else {
        format!("<p class=\"{}\">{inner}</p>", merged.join(" "))
    }
}

fn heading_markup(inner: &str, attrs: &Map<String, Value>) -> String {
    let mut level = attrs.get("level").and_then(Value::as_i64).unwrap_or(2).clamp(1, 6);
    let mut text = inner.to_string();
    let mut tag_attrs = String::new();
    let trimmed_inner = inner.trim();
    let lower = trimmed_inner.to_ascii_lowercase();
    if lower.starts_with("<h") && trimmed_inner.as_bytes().get(2).is_some_and(u8::is_ascii_digit) {
        let n = (trimmed_inner.as_bytes()[2] - b'0') as i64;
        if let Some(gt) = trimmed_inner.find('>') {
            let close = format!("</h{n}>");
            if lower.ends_with(&close.to_ascii_lowercase()) {
                if !attrs.contains_key("level") {
                    level = n.clamp(1, 6);
                }
                tag_attrs = trimmed_inner[3..gt].to_string();
                text = trimmed_inner[gt + 1..trimmed_inner.len() - close.len()].to_string();
            }
        }
    }
    let mut required = vec!["wp-block-heading".to_string()];
    if let Some(align) = text_alignment(attrs) {
        required.push(format!("has-text-align-{align}"));
    }
    let mut removals = Vec::new();
    if attrs.contains_key("align") || attrs.contains_key("textAlign") {
        removals.push("has-text-align-".to_string());
    }
    let opening = format!("<h{level}{tag_attrs}>");
    let existing = class_value_from_tag(&opening);
    let merged = merge_classes(&existing, &required, &removals);
    format!("{}{}</h{level}>", set_class_on_tag(&opening, &merged), text)
}

fn list_start_value(attrs: &Map<String, Value>, ordered: bool) -> Option<String> {
    if !ordered {
        return None;
    }
    match attrs.get("start") {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.as_i64().unwrap_or(1).to_string()),
        _ => None,
    }
}

fn ensure_list_wrapper(html: &str, wanted: &str, ordered: bool, attrs: &Map<String, Value>) -> String {
    let start_value = list_start_value(attrs, ordered);
    let trimmed_html = html.trim_start();
    let lower = trimmed_html.to_ascii_lowercase();
    if (lower.starts_with("<ul") || lower.starts_with("<ol")) && trimmed_html.contains('>') {
        let gt = trimmed_html.find('>').unwrap();
        let mut open_attrs = trimmed_html[3..gt].to_string();
        let open_class_lower = open_attrs.to_ascii_lowercase();
        if let Some(pos) = open_class_lower.find("class=") {
            let rest = &open_attrs[pos + 6..];
            let quote = rest.chars().next().unwrap_or('"');
            if quote == '"' || quote == '\'' {
                if let Some(close_rel) = rest[1..].find(quote) {
                    let value = &rest[1..1 + close_rel];
                    if !value.split_whitespace().any(|c| c == "wp-block-list") {
                        let replacement = format!("class=\"{value} wp-block-list\"");
                        open_attrs.replace_range(pos..pos + 6 + 1 + close_rel + 1, &replacement);
                    }
                }
            }
        } else {
            open_attrs.push_str(" class=\"wp-block-list\"");
        }
        if let Some(start) = &start_value {
            if open_attrs.to_ascii_lowercase().contains("start=") {
                // Keep the existing attribute text; WordPress accepts it.
            } else {
                open_attrs.push_str(&format!(" start=\"{}\"", escape_html(start)));
            }
        }
        let body_end = trimmed_html
            .rfind("</")
            .unwrap_or(trimmed_html.len());
        let body = &trimmed_html[gt + 1..body_end.max(gt + 1)];
        return format!("<{wanted}{open_attrs}>{body}</{wanted}>");
    }
    let start_attr = start_value
        .map(|s| format!(" start=\"{}\"", escape_html(&s)))
        .unwrap_or_default();
    format!("<{wanted}{start_attr} class=\"wp-block-list\">{html}</{wanted}>")
}

fn find_cite(attrs: &Map<String, Value>) -> Option<String> {
    attrs
        .get("citation")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(escape_html)
}

/// Serialize a block sequence. Untouched, locked and free blocks emit their
/// original source unchanged.
pub fn serialize_blocks(blocks: &[Block]) -> String {
    let mut out = String::new();
    for block in blocks {
        out.push_str(&serialize_block(block));
    }
    out
}

fn serialize_block(block: &Block) -> String {
    if block.is_free() {
        return block.inner_html.clone();
    }
    if !block.dirty || block.locked {
        return block.raw.clone();
    }
    let attrs = &block.attrs;
    let inner = &block.inner_html;
    match block.name.as_str() {
        "core/paragraph" => {
            let content = if trimmed(inner).is_empty() {
                "<p></p>".to_string()
            } else {
                paragraph_markup(inner, attrs)
            };
            wrap_block(&block.name, attrs, &content)
        }
        "core/heading" => wrap_block(&block.name, attrs, &heading_markup(inner, attrs)),
        "core/list" => {
            let ordered = block.attr_bool("ordered").unwrap_or(false);
            let tag = if ordered { "ol" } else { "ul" };
            if has_real_inner_blocks(block) {
                let mut content = serialize_blocks(&block.inner_blocks);
                if starts_with_tag(&content, "ul") || starts_with_tag(&content, "ol") {
                    content = ensure_list_wrapper(&content, tag, ordered, attrs);
                } else {
                    content = format!("{}{}</{tag}>", list_opening(tag, ordered, attrs), content);
                }
                wrap_block(&block.name, attrs, &content)
            } else {
                let content = if starts_with_tag(inner, "ul") || starts_with_tag(inner, "ol") {
                    ensure_list_wrapper(inner, tag, ordered, attrs)
                } else {
                    format!("{}{}</{tag}>", list_opening(tag, ordered, attrs), inner)
                };
                wrap_block(&block.name, attrs, &content)
            }
        }
        "core/list-item" => {
            let content = if starts_with_tag(inner, "li") {
                inner.clone()
            } else {
                format!("<li>{inner}</li>")
            };
            wrap_block(&block.name, attrs, &content)
        }
        "core/quote" => {
            let mut content = if starts_with_tag(inner, "blockquote") {
                inner.clone()
            } else {
                let text = if starts_with_tag(inner, "p") || inner.contains('<') {
                    inner.clone()
                } else {
                    format!("<p>{inner}</p>")
                };
                format!("<blockquote class=\"wp-block-quote\">{text}</blockquote>")
            };
            if let Some(cite) = find_cite(attrs) {
                if !content.to_ascii_lowercase().contains("<cite") {
                    if let Some(pos) = content.to_ascii_lowercase().rfind("</blockquote>") {
                        content.insert_str(pos, &format!("<cite>{cite}</cite>"));
                    }
                }
            }
            wrap_block(&block.name, attrs, &content)
        }
        "core/pullquote" => {
            let mut content = if starts_with_tag(inner, "figure") {
                inner.clone()
            } else if starts_with_tag(inner, "blockquote") {
                format!("<figure class=\"wp-block-pullquote\">{inner}</figure>")
            } else if inner.trim().is_empty() {
                "<figure class=\"wp-block-pullquote\"><blockquote><p></p></blockquote></figure>".to_string()
            } else {
                format!(
                    "<figure class=\"wp-block-pullquote\"><blockquote><p>{inner}</p></blockquote></figure>"
                )
            };
            if let Some(cite) = find_cite(attrs) {
                if !content.to_ascii_lowercase().contains("<cite") {
                    if let Some(pos) = content.to_ascii_lowercase().rfind("</blockquote>") {
                        content.insert_str(pos, &format!("<cite>{cite}</cite>"));
                    }
                }
            }
            wrap_block(&block.name, attrs, &content)
        }
        "core/verse" => {
            let content = if starts_with_tag(inner, "pre") {
                inner.clone()
            } else {
                format!("<pre class=\"wp-block-verse\">{inner}</pre>")
            };
            wrap_block(&block.name, attrs, &content)
        }
        "core/preformatted" => {
            let content = if starts_with_tag(inner, "pre") {
                inner.clone()
            } else {
                format!("<pre class=\"wp-block-preformatted\">{inner}</pre>")
            };
            wrap_block(&block.name, attrs, &content)
        }
        "core/code" => {
            let content = if starts_with_tag(inner, "pre") {
                inner.clone()
            } else if starts_with_tag(inner, "code") {
                format!("<pre class=\"wp-block-code\">{inner}</pre>")
            } else {
                format!("<pre class=\"wp-block-code\"><code>{inner}</code></pre>")
            };
            wrap_block(&block.name, attrs, &content)
        }
        "core/separator" => {
            let content = if contains_tag_name(inner, "hr") {
                trimmed(inner).to_string()
            } else {
                "<hr class=\"wp-block-separator has-alpha-channel-opacity\"/>".to_string()
            };
            wrap_block(&block.name, attrs, &content)
        }
        "core/spacer" => {
            let height = block
                .attr_str("height")
                .filter(|s| !s.is_empty())
                .unwrap_or("100px")
                .to_string();
            let content = if contains_tag_name(inner, "div") {
                trimmed(inner).to_string()
            } else {
                format!(
                    "<div style=\"height:{}\" aria-hidden=\"true\" class=\"wp-block-spacer\"></div>",
                    escape_html(&height)
                )
            };
            wrap_block(&block.name, attrs, &content)
        }
        "core/freeform" => wrap_block(&block.name, attrs, inner),
        _ => block.raw.clone(),
    }
}

fn list_opening(tag: &str, ordered: bool, attrs: &Map<String, Value>) -> String {
    let start = list_start_value(attrs, ordered)
        .map(|s| format!(" start=\"{}\"", escape_html(&s)))
        .unwrap_or_default();
    format!("<{tag}{start} class=\"wp-block-list\">")
}

// ---------------------------------------------------------------------------
// Read-only helpers for summaries and the checklist
// ---------------------------------------------------------------------------

/// Strip tags and decode the common HTML entities for list rows and previews.
pub fn plain_text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// First real text in the article, used for list titles and excerpts.
pub fn summary_text(blocks: &[Block]) -> String {
    for block in blocks {
        if block.is_free() {
            let text = plain_text(&block.inner_html).trim().to_string();
            if !text.is_empty() {
                return text;
            }
            continue;
        }
        let text = plain_text(&editable_text(block)).trim().to_string();
        if !text.is_empty() {
            return text;
        }
        if !block.inner_blocks.is_empty() {
            let nested = summary_text(&block.inner_blocks);
            if !nested.is_empty() {
                return nested;
            }
        }
    }
    String::new()
}

pub fn count_blocks(blocks: &[Block]) -> usize {
    blocks
        .iter()
        .filter(|b| !b.is_free())
        .map(|b| 1 + count_blocks(&b.inner_blocks))
        .sum()
}

pub fn count_images(blocks: &[Block]) -> usize {
    let mut total = 0;
    for block in blocks {
        if block.name == "core/image" {
            total += 1;
        } else if block.name == "core/gallery" {
            let nested = count_images(&block.inner_blocks);
            if nested > 0 {
                total += nested;
            } else if block.inner_html.to_ascii_lowercase().contains("<img") {
                total += 1;
            }
        }
        total += count_images(&block.inner_blocks);
    }
    total
}

pub fn has_footnotes(blocks: &[Block]) -> bool {
    for block in blocks {
        if block.name == "core/footnotes" {
            return true;
        }
        if has_footnotes(&block.inner_blocks) {
            return true;
        }
        let haystack = format!(
            "{}\n{}",
            block.inner_html,
            block.attr_str("content").unwrap_or("")
        )
        .to_ascii_lowercase();
        for needle in ["quellen", "sources", "fußnoten", "footnotes"] {
            if haystack.contains(needle) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "<!-- wp:paragraph {\"align\":\"center\"} -->\n<p class=\"has-text-align-center\">Hallo</p>\n<!-- /wp:paragraph -->\n\n<!-- wp:heading {\"level\":3} -->\n<h3 class=\"wp-block-heading\">Titel</h3>\n<!-- /wp:heading -->\n\n<!-- wp:acme/poll {\"id\":7} /-->\n\n<!-- wp:image -->\n<figure class=\"wp-block-image\"><img src=\"a.png\" alt=\"Bild\"/></figure>\n<!-- /wp:image -->";

    #[test]
    fn round_trip_is_byte_exact() {
        let (blocks, error) = parse_blocks(SAMPLE);
        assert!(error.is_none());
        assert_eq!(serialize_blocks(&blocks), SAMPLE);
        assert_eq!(count_blocks(&blocks), 4);
    }

    #[test]
    fn free_html_between_blocks_is_preserved() {
        let content = "Intro text\n\n<!-- wp:paragraph -->\n<p>Body</p>\n<!-- /wp:paragraph -->\n\nOutro";
        let (blocks, error) = parse_blocks(content);
        assert!(error.is_none());
        assert!(blocks.iter().any(|b| b.is_free()));
        assert_eq!(serialize_blocks(&blocks), content);
    }

    #[test]
    fn unknown_block_is_locked_and_untouched() {
        let content = "<!-- wp:acme/poll {\"id\":7} -->\n<div class=\"poll\">?</div>\n<!-- /wp:acme/poll -->";
        let (mut blocks, _) = parse_blocks(content);
        assert_eq!(blocks.len(), 1);
        assert!(blocks[0].locked);
        assert!(!editable(&blocks[0]));
        set_editable_text(&mut blocks[0], "changed");
        assert_eq!(serialize_blocks(&blocks), content);
    }

    #[test]
    fn nested_blocks_parse_and_preserve() {
        let content = "<!-- wp:quote -->\n<blockquote class=\"wp-block-quote\"><!-- wp:paragraph -->\n<p>Zitat</p>\n<!-- /wp:paragraph --></blockquote>\n<!-- /wp:quote -->";
        let (blocks, error) = parse_blocks(content);
        assert!(error.is_none());
        assert_eq!(blocks.len(), 1);
        assert!(blocks[0].inner_blocks.iter().any(|b| b.name == "core/paragraph"));
        assert_eq!(serialize_blocks(&blocks), content);
    }

    #[test]
    fn malformed_json_keeps_source_as_locked() {
        let content = "<!-- wp:paragraph {bad json} -->\n<p>x</p>\n<!-- /wp:paragraph -->";
        let (blocks, error) = parse_blocks(content);
        assert!(error.is_some());
        assert_eq!(serialize_blocks(&blocks), content);
        assert!(blocks.iter().all(|b| b.is_free() || b.locked));
    }

    #[test]
    fn unclosed_block_keeps_remainder() {
        let content = "<!-- wp:paragraph -->\ntext without close";
        let (blocks, error) = parse_blocks(content);
        assert!(error.is_some());
        assert_eq!(serialize_blocks(&blocks), content);
    }

    #[test]
    fn paragraph_edit_rebuilds_markup_with_alignment() {
        let content = "<!-- wp:paragraph {\"align\":\"center\"} -->\n<p class=\"has-text-align-center\">Alt</p>\n<!-- /wp:paragraph -->";
        let (mut blocks, _) = parse_blocks(content);
        assert_eq!(editable_text(&blocks[0]), "Alt");
        set_editable_text(&mut blocks[0], "Neu & besser");
        let out = serialize_blocks(&blocks);
        assert!(out.contains("<p class=\"has-text-align-center\">Neu &amp; besser</p>"), "{out}");
        assert!(out.starts_with("<!-- wp:paragraph {\"align\":\"center\"} -->"));
    }

    #[test]
    fn untouched_block_stays_verbatim_next_to_edited_one() {
        let content = "<!-- wp:paragraph -->\n<p>Eins</p>\n<!-- /wp:paragraph -->\n\n<!-- wp:paragraph {\"dropCap\":true} -->\n<p class=\"has-drop-cap\">Zwei</p>\n<!-- /wp:paragraph -->";
        let (mut blocks, _) = parse_blocks(content);
        set_editable_text(&mut blocks[0], "Eins geändert");
        let out = serialize_blocks(&blocks);
        assert!(out.contains("Eins geändert"));
        assert!(out.ends_with("<!-- wp:paragraph {\"dropCap\":true} -->\n<p class=\"has-drop-cap\">Zwei</p>\n<!-- /wp:paragraph -->"));
    }

    #[test]
    fn heading_edit_keeps_level() {
        let content = "<!-- wp:heading {\"level\":3} -->\n<h3 class=\"wp-block-heading\">Alt</h3>\n<!-- /wp:heading -->";
        let (mut blocks, _) = parse_blocks(content);
        assert_eq!(editable_text(&blocks[0]), "Alt");
        set_editable_text(&mut blocks[0], "Neu");
        assert!(serialize_blocks(&blocks).contains("<h3 class=\"wp-block-heading\">Neu</h3>"));
        set_heading_level(&mut blocks[0], 4);
        assert!(serialize_blocks(&blocks).contains("<h4 class=\"wp-block-heading\">Neu</h4>"));
    }

    #[test]
    fn list_edit_writes_items() {
        let content = "<!-- wp:list -->\n<ul class=\"wp-block-list\"><!-- wp:list-item -->\n<li>Eins</li>\n<!-- /wp:list-item --></ul>\n<!-- /wp:list -->";
        let (blocks, _) = parse_blocks(content);
        assert!(!editable(&blocks[0]), "nested list items stay read-only");
        let legacy = "<!-- wp:list -->\n<ul class=\"wp-block-list\"><li>Eins</li><li>Zwei</li></ul>\n<!-- /wp:list -->";
        let (mut blocks, _) = parse_blocks(legacy);
        assert!(editable(&blocks[0]));
        assert_eq!(editable_text(&blocks[0]), "Eins\nZwei");
        set_editable_text(&mut blocks[0], "Neu\nZwei");
        let out = serialize_blocks(&blocks);
        assert!(out.contains("<li>Neu</li>"));
        assert!(out.contains("<li>Zwei</li>"));
    }

    #[test]
    fn quote_edit_rebuilds_blockquote_and_citation() {
        let content = "<!-- wp:quote {\"citation\":\"Quelle\"} -->\n<blockquote class=\"wp-block-quote\"><p>Alt</p><cite>Quelle</cite></blockquote>\n<!-- /wp:quote -->";
        let (mut blocks, _) = parse_blocks(content);
        set_editable_text(&mut blocks[0], "Neu");
        let out = serialize_blocks(&blocks);
        assert!(out.contains("<blockquote class=\"wp-block-quote\"><p>Neu</p>\n<cite>Quelle</cite></blockquote>"), "{out}");
    }

    #[test]
    fn separator_and_spacer_serialize() {
        let sep = NewBlockKind::Separator.create();
        assert!(serialize_blocks(&[sep]).contains("<hr class=\"wp-block-separator"));
        let mut spacer = NewBlockKind::Spacer.create();
        spacer.attrs.insert("height".into(), Value::from("40px"));
        assert!(serialize_blocks(&[spacer]).contains("height:40px"));
    }

    #[test]
    fn footnotes_block_is_self_closing() {
        let content = "<!-- wp:footnotes /-->";
        let (blocks, _) = parse_blocks(content);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].name, "core/footnotes");
        assert_eq!(serialize_blocks(&blocks), content);
        assert!(has_footnotes(&blocks));
    }

    #[test]
    fn note_ids_are_collected_from_arrays() {
        let content = "<!-- wp:paragraph {\"metadata\":{\"noteId\":[8,9]}} -->\n<p>x</p>\n<!-- /wp:paragraph -->";
        let (blocks, _) = parse_blocks(content);
        assert_eq!(blocks[0].note_ids, vec!["8", "9"]);
    }

    #[test]
    fn plain_text_decodes_entities() {
        assert_eq!(plain_text("<p>A &amp; B</p>"), "A & B");
    }

    #[test]
    fn comment_escapes_double_hyphen() {
        let mut attrs = Map::new();
        attrs.insert("note".into(), Value::from("a--b"));
        let open = comment_open("core/paragraph", &attrs);
        assert!(open.contains("\\u002d\\u002d"), "{open}");
        assert!(!open.contains("--b"));
    }

    #[test]
    fn summary_falls_back_to_nested_blocks() {
        let content = "<!-- wp:quote -->\n<blockquote><!-- wp:paragraph -->\n<p>Tief</p>\n<!-- /wp:paragraph --></blockquote>\n<!-- /wp:quote -->";
        let (blocks, _) = parse_blocks(content);
        assert_eq!(summary_text(&blocks), "Tief");
    }
}
