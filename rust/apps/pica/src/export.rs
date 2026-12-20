//! Export to DOCX, ODT and PDF from the parsed article.
//!
//! The writers are self-contained (stored ZIP entries, small XML documents, a
//! minimal PDF object tree) so the app carries no extra crate for export.

use crate::article::Article;
use crate::blocks::{self, parse_inline, Block, InlineFormat, InlineKind};
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExportFormat {
    Docx,
    Odt,
    Pdf,
}

impl ExportFormat {
    pub fn from_index(index: i64) -> ExportFormat {
        match index {
            0 => ExportFormat::Docx,
            1 => ExportFormat::Odt,
            _ => ExportFormat::Pdf,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Docx => "docx",
            ExportFormat::Odt => "odt",
            ExportFormat::Pdf => "pdf",
        }
    }

    pub fn label(self, english: bool) -> &'static str {
        match self {
            ExportFormat::Docx => if english { "Word document (.docx)" } else { "Word-Dokument (.docx)" },
            ExportFormat::Odt => if english { "OpenDocument (.odt)" } else { "OpenDocument (.odt)" },
            ExportFormat::Pdf => "PDF",
        }
    }
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

// ---------------------------------------------------------------------------
// ZIP (stored)
// ---------------------------------------------------------------------------

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn zip_stored(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method stored
        out.extend_from_slice(&0x0021u16.to_le_bytes()); // time
        out.extend_from_slice(&0x5A21u16.to_le_bytes()); // date (2025-01-01)
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x0021u16.to_le_bytes());
        central.extend_from_slice(&0x5A21u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

// ---------------------------------------------------------------------------
// Block flattening shared by the writers
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Line {
    text: String,
    style: LineStyle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineStyle {
    Title,
    Heading(u8),
    Body,
    Quote,
    List,
    Code,
    Muted,
}

fn flatten(blocks: &[Block], out: &mut Vec<Line>, depth: usize) {
    for block in blocks {
        if block.is_free() {
            continue;
        }
        let inline_text = |b: &Block| -> String {
            let raw = blocks::raw_inner(b);
            parse_inline(&raw).0
        };
        match block.name.as_str() {
            "core/heading" => {
                let level = block.attr_i64("level").unwrap_or(2).clamp(1, 6) as u8;
                out.push(Line { text: inline_text(block), style: LineStyle::Heading(level) });
            }
            "core/paragraph" => {
                let text = inline_text(block);
                if !text.trim().is_empty() {
                    out.push(Line { text, style: LineStyle::Body });
                }
            }
            "core/list" => {
                let inner = blocks::editable_text(block);
                for item in inner.lines() {
                    let item = item.trim();
                    if !item.is_empty() {
                        out.push(Line { text: item.to_string(), style: LineStyle::List });
                    }
                }
            }
            "core/quote" | "core/pullquote" => {
                let inner = blocks::editable_text(block);
                for item in inner.lines() {
                    let item = item.trim();
                    if !item.is_empty() {
                        out.push(Line { text: item.to_string(), style: LineStyle::Quote });
                    }
                }
            }
            "core/verse" | "core/preformatted" | "core/code" => {
                for item in blocks::editable_text(block).lines() {
                    out.push(Line { text: item.to_string(), style: LineStyle::Code });
                }
            }
            "core/separator" => out.push(Line { text: "———".into(), style: LineStyle::Muted }),
            "core/image" => {
                let fields = blocks::image_fields(block);
                let credit = blocks::image_credit_line(
                    &fields.credit_creator,
                    &fields.credit_origin,
                    &fields.credit_license,
                );
                let mut text = format!("[Bild: {}]", if fields.alt.is_empty() { "ohne Alt-Text" } else { &fields.alt });
                if !fields.caption.is_empty() {
                    text.push_str(&format!(" {}", fields.caption));
                }
                if !credit.is_empty() {
                    text.push_str(&format!(" ({credit})"));
                }
                out.push(Line { text, style: LineStyle::Muted });
            }
            "core/footnotes" => {}
            _ => {
                if !block.inner_blocks.is_empty() {
                    flatten(&block.inner_blocks, out, depth + 1);
                } else {
                    let text = blocks::plain_text(&block.inner_html);
                    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    if !text.is_empty() {
                        out.push(Line { text, style: LineStyle::Muted });
                    }
                }
            }
        }
    }
}

fn article_lines(article: &Article, blocks: &[Block]) -> Vec<Line> {
    let mut out = Vec::new();
    if !article.title.trim().is_empty() {
        out.push(Line { text: article.title.clone(), style: LineStyle::Title });
    }
    flatten(blocks, &mut out, 0);
    if !article.sources.is_empty() {
        out.push(Line { text: "Quellen".into(), style: LineStyle::Heading(3) });
        for (i, source) in article.sources.iter().enumerate() {
            let mut text = format!("{}. {}", i + 1, source.title);
            if !source.who.is_empty() {
                text.push_str(&format!(", {}", source.who));
            }
            if !source.retrieved.is_empty() {
                text.push_str(&format!(", abgerufen am {}", source.retrieved));
            }
            if !source.link.is_empty() {
                text.push_str(&format!(", {}", source.link));
            }
            out.push(Line { text, style: LineStyle::Body });
        }
    }
    out
}

// ---------------------------------------------------------------------------
// DOCX
// ---------------------------------------------------------------------------

fn docx_runs(text: &str, formats: &[InlineFormat]) -> String {
    if formats.is_empty() {
        return format!(
            "<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>",
            xml_escape(text)
        );
    }
    let chars: Vec<char> = text.chars().collect();
    let mut bounds: Vec<usize> = vec![0, chars.len()];
    for f in formats {
        if f.start < f.end && f.end <= chars.len() {
            bounds.push(f.start);
            bounds.push(f.end);
        }
    }
    bounds.sort_unstable();
    bounds.dedup();
    let mut out = String::new();
    for pair in bounds.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a >= b {
            continue;
        }
        let seg: String = chars[a..b].iter().collect();
        let bold = formats.iter().any(|f| matches!(f.kind, InlineKind::Bold) && f.start <= a && b <= f.end);
        let italic = formats.iter().any(|f| matches!(f.kind, InlineKind::Italic) && f.start <= a && b <= f.end);
        let strike = formats.iter().any(|f| matches!(f.kind, InlineKind::Strike) && f.start <= a && b <= f.end);
        let mut props = String::new();
        if bold {
            props.push_str("<w:b/>");
        }
        if italic {
            props.push_str("<w:i/>");
        }
        if strike {
            props.push_str("<w:strike/>");
        }
        let rpr = if props.is_empty() {
            String::new()
        } else {
            format!("<w:rPr>{props}</w:rPr>")
        };
        out.push_str(&format!(
            "<w:r>{rpr}<w:t xml:space=\"preserve\">{}</w:t></w:r>",
            xml_escape(&seg)
        ));
    }
    out
}

fn docx_paragraph(line: &Line) -> String {
    let text = if line.style == LineStyle::List {
        format!("• {}", line.text)
    } else {
        line.text.clone()
    };
    let (style, formats): (&str, Vec<InlineFormat>) = match line.style {
        LineStyle::Title => ("Title", Vec::new()),
        LineStyle::Heading(level) => (
            match level {
                1 => "Heading1",
                2 => "Heading2",
                _ => "Heading3",
            },
            Vec::new(),
        ),
        LineStyle::Quote => ("Quote", Vec::new()),
        LineStyle::Code => ("Code", Vec::new()),
        _ => ("Normal", parse_inline(&line.text).1),
    };
    let runs = docx_runs(&text, &formats);
    format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr>{runs}</w:p>")
}

fn write_docx(article: &Article, blocks: &[Block], path: &Path) -> Result<(), String> {
    let lines = article_lines(article, blocks);
    let body: String = lines.iter().map(docx_paragraph).collect();
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/>\
<w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\"/></w:sectPr></w:body></w:document>"
    );
    let styles = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:style w:type=\"paragraph\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Title\"><w:name w:val=\"Title\"/><w:rPr><w:b/><w:sz w:val=\"40\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:rPr><w:b/><w:sz w:val=\"32\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Heading2\"><w:name w:val=\"heading 2\"/><w:rPr><w:b/><w:sz w:val=\"28\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Heading3\"><w:name w:val=\"heading 3\"/><w:rPr><w:b/><w:sz w:val=\"24\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Quote\"><w:name w:val=\"Quote\"/><w:rPr><w:i/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Code\"><w:name w:val=\"Code\"/><w:rPr><w:rFonts w:ascii=\"Courier New\"/></w:rPr></w:style>\
</w:styles>";
    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
</Types>";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
</Relationships>";
    let doc_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
</Relationships>";
    let zip = zip_stored(&[
        ("[Content_Types].xml", content_types.as_bytes().to_vec()),
        ("_rels/.rels", rels.as_bytes().to_vec()),
        ("word/_rels/document.xml.rels", doc_rels.as_bytes().to_vec()),
        ("word/document.xml", document.into_bytes()),
        ("word/styles.xml", styles.as_bytes().to_vec()),
    ]);
    fs::write(path, zip).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// ODT
// ---------------------------------------------------------------------------

fn write_odt(article: &Article, blocks: &[Block], path: &Path) -> Result<(), String> {
    let lines = article_lines(article, blocks);
    let mut body = String::new();
    for line in &lines {
        let text = xml_escape(&line.text);
        match line.style {
            LineStyle::Title => {
                body.push_str(&format!("<text:h text:style-name=\"Title\" text:outline-level=\"1\">{text}</text:h>"))
            }
            LineStyle::Heading(level) => body.push_str(&format!(
                "<text:h text:style-name=\"Heading\" text:outline-level=\"{}\">{text}</text:h>",
                level.clamp(1, 6)
            )),
            LineStyle::Quote => body.push_str(&format!("<text:p text:style-name=\"Quote\">{text}</text:p>")),
            LineStyle::List => body.push_str(&format!("<text:p text:style-name=\"List\">• {text}</text:p>")),
            LineStyle::Code => body.push_str(&format!("<text:p text:style-name=\"Code\">{text}</text:p>")),
            _ => body.push_str(&format!("<text:p text:style-name=\"Body\">{text}</text:p>")),
        }
    }
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" \
xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" \
xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" office:version=\"1.3\">\
<office:automatic-styles>\
<style:style style:name=\"Body\" style:family=\"paragraph\"/>\
<style:style style:name=\"Title\" style:family=\"paragraph\"><style:text-properties fo:font-size=\"20pt\" fo:font-weight=\"bold\"/></style:style>\
<style:style style:name=\"Heading\" style:family=\"paragraph\"><style:text-properties fo:font-size=\"14pt\" fo:font-weight=\"bold\"/></style:style>\
<style:style style:name=\"Quote\" style:family=\"paragraph\"><style:paragraph-properties fo:margin-left=\"1cm\"/><style:text-properties fo:font-style=\"italic\"/></style:style>\
<style:style style:name=\"List\" style:family=\"paragraph\"/>\
<style:style style:name=\"Code\" style:family=\"paragraph\"><style:text-properties fo:font-family=\"monospace\"/></style:style>\
</office:automatic-styles>\
<office:body><office:text>{body}</office:text></office:body></office:document-content>"
    );
    let manifest = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.3\">\
<manifest:file-entry manifest:full-path=\"/\" manifest:media-type=\"application/vnd.oasis.opendocument.text\"/>\
<manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/>\
</manifest:manifest>";
    let zip = zip_stored(&[
        ("mimetype", b"application/vnd.oasis.opendocument.text".to_vec()),
        ("content.xml", content.into_bytes()),
        ("META-INF/manifest.xml", manifest.as_bytes().to_vec()),
    ]);
    fs::write(path, zip).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// PDF
// ---------------------------------------------------------------------------

fn pdf_escape(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push(' '),
            c if (c as u32) > 0xFF => out.push('?'),
            c => out.push(c),
        }
    }
    out
}

fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for raw_line in text.lines() {
        let mut current = String::new();
        for word in raw_line.split_whitespace() {
            if current.is_empty() {
                current.push_str(word);
            } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(std::mem::take(&mut current));
                current.push_str(word);
            }
        }
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn write_pdf(article: &Article, blocks: &[Block], path: &Path) -> Result<(), String> {
    let lines = article_lines(article, blocks);
    let mut rows: Vec<(bool, f32, String)> = Vec::new();
    for line in &lines {
        let (bold, size, wrap) = match line.style {
            LineStyle::Title => (true, 20.0, 60),
            LineStyle::Heading(level) => (true, match level { 1 => 16.0, 2 => 14.0, _ => 12.0 }, 70),
            LineStyle::Quote => (false, 11.0, 85),
            LineStyle::Code => (false, 10.0, 95),
            LineStyle::Muted => (false, 10.0, 90),
            _ => (false, 11.0, 90),
        };
        for part in wrap_text(&line.text, wrap) {
            rows.push((bold, size, part));
        }
    }
    if rows.is_empty() {
        rows.push((false, 11.0, String::new()));
    }
    let mut pages: Vec<Vec<(bool, f32, String, f32)>> = Vec::new();
    let mut current: Vec<(bool, f32, String, f32)> = Vec::new();
    let mut y = 780.0f32;
    for (bold, size, text) in rows {
        let step = size * 1.5;
        if y < 60.0 {
            pages.push(std::mem::take(&mut current));
            y = 780.0;
        }
        current.push((bold, size, text, y));
        y -= step;
    }
    if !current.is_empty() {
        pages.push(current);
    }

    let mut pdf = String::from("%PDF-1.4\n");
    let mut offs: Vec<usize> = Vec::new();
    let mut push = |out: &mut String, offsets: &mut Vec<usize>, body: String| {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{body}\nendobj\n", offsets.len()));
    };
    push(&mut pdf, &mut offs, "<< /Type /Catalog /Pages 2 0 R >>".into());
    let kids: Vec<String> = (0..pages.len())
        .map(|index| format!("{} 0 R", 5 + (index as u32) * 2))
        .collect();
    push(
        &mut pdf,
        &mut offs,
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            pages.len()
        ),
    );
    push(&mut pdf, &mut offs, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
    push(&mut pdf, &mut offs, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".into());
    for (index, page) in pages.iter().enumerate() {
        let content_id = 5 + (index as u32) * 2 + 1;
        let mut stream = String::from("BT\n");
        for (bold, size, text, y) in page {
            let font = if *bold { "/F2" } else { "/F1" };
            stream.push_str(&format!(
                "{font} {} Tf 1 0 0 1 56 {:.1} Tm ({}) Tj\n",
                size,
                y,
                pdf_escape(text)
            ));
        }
        stream.push_str("ET");
        push(
            &mut pdf,
            &mut offs,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents "
                .to_string()
                + &format!("{content_id} 0 R >>"),
        );
        push(
            &mut pdf,
            &mut offs,
            format!(
                "<< /Length {} >>\nstream\n{stream}\nendstream",
                stream.len()
            ),
        );
    }
    let xref_pos = pdf.len();
    pdf.push_str(&format!("xref\n0 {}\n", offs.len() + 1));
    pdf.push_str("0000000000 65535 f \n");
    for off in &offs {
        pdf.push_str(&format!("{off:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
        offs.len() + 1
    ));
    fs::write(path, pdf).map_err(|e| e.to_string())
}

pub fn export_article(
    format: ExportFormat,
    article: &Article,
    blocks: &[Block],
    path: &Path,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    match format {
        ExportFormat::Docx => write_docx(article, blocks, path),
        ExportFormat::Odt => write_odt(article, blocks, path),
        ExportFormat::Pdf => write_pdf(article, blocks, path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::article::{Article, Source};

    fn article() -> (Article, Vec<Block>) {
        let article = Article {
            title: "Die neue Mensa".into(),
            content: "x".into(),
            sources: vec![Source {
                id: "s1".into(),
                title: "Quelle eins".into(),
                who: "Amt".into(),
                ..Source::default()
            }],
            ..Article::default()
        };
        let content = "<!-- wp:heading {\"level\":2} -->\n<h2 class=\"wp-block-heading\">Was sich ändert</h2>\n<!-- /wp:heading -->\n\n<!-- wp:paragraph -->\n<p>Ein <strong>wichtiger</strong> Absatz.</p>\n<!-- /wp:paragraph -->\n\n<!-- wp:list -->\n<ul class=\"wp-block-list\"><li>Erster Punkt</li></ul>\n<!-- /wp:list -->";
        let (blocks, _) = blocks::parse_blocks(content);
        (article, blocks)
    }

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("pica-export-{}-{name}", std::process::id()))
    }

    #[test]
    fn docx_is_a_zip_with_document_xml() {
        let (article, blocks) = article();
        let path = temp_path("test.docx");
        export_article(ExportFormat::Docx, &article, &blocks, &path).unwrap();
        let data = std::fs::read(&path).unwrap();
        assert_eq!(&data[..2], b"PK");
        let text = String::from_utf8_lossy(&data);
        assert!(text.contains("word/document.xml"));
        assert!(text.contains("Die neue Mensa"));
        assert!(text.contains("<w:b/>"));
        assert!(text.contains("Quelle eins"));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn odt_starts_with_mimetype_entry() {
        let (article, blocks) = article();
        let path = temp_path("test.odt");
        export_article(ExportFormat::Odt, &article, &blocks, &path).unwrap();
        let data = std::fs::read(&path).unwrap();
        assert_eq!(&data[..2], b"PK");
        let text = String::from_utf8_lossy(&data);
        assert!(text.contains("mimetype"));
        assert!(text.contains("application/vnd.oasis.opendocument.text"));
        assert!(text.contains("Was sich ändert"));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn pdf_has_header_trailer_and_text() {
        let (article, blocks) = article();
        let path = temp_path("test.pdf");
        export_article(ExportFormat::Pdf, &article, &blocks, &path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("%PDF-1.4\n"));
        assert!(text.trim_end().ends_with("%%EOF"));
        assert!(text.contains("(Die neue Mensa) Tj"));
        assert!(text.contains("/Type /Page"));
        assert!(text.contains("startxref"));
        std::fs::remove_file(path).ok();
    }
}
