//! Small text diff used for the revision comparison and the conflict dialog.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffOp {
    Equal(String),
    Delete(String),
    Insert(String),
}

fn tokens(text: &str) -> Vec<&str> {
    text.split_inclusive(char::is_whitespace).collect()
}

/// Word-level diff with an LCS table. Inputs above 1200 tokens fall back to a
/// plain replace to keep the table bounded.
pub fn diff_words(old: &str, new: &str) -> Vec<DiffOp> {
    let a = tokens(old);
    let b = tokens(new);
    if a.is_empty() && b.is_empty() {
        return Vec::new();
    }
    if a.len() > 1200 || b.len() > 1200 {
        let mut out = Vec::new();
        if !old.is_empty() {
            out.push(DiffOp::Delete(old.to_string()));
        }
        if !new.is_empty() {
            out.push(DiffOp::Insert(new.to_string()));
        }
        return out;
    }
    let n = a.len();
    let m = b.len();
    let mut table = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] = if a[i] == b[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let mut out: Vec<DiffOp> = Vec::new();
    let mut i = 0;
    let mut j = 0;
    while i < n && j < m {
        if a[i] == b[j] {
            match out.last_mut() {
                Some(DiffOp::Equal(s)) => s.push_str(a[i]),
                _ => out.push(DiffOp::Equal(a[i].to_string())),
            }
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            out.push(DiffOp::Delete(a[i].to_string()));
            i += 1;
        } else {
            out.push(DiffOp::Insert(b[j].to_string()));
            j += 1;
        }
    }
    while i < n {
        out.push(DiffOp::Delete(a[i].to_string()));
        i += 1;
    }
    while j < m {
        out.push(DiffOp::Insert(b[j].to_string()));
        j += 1;
    }
    out
}

pub fn summary(ops: &[DiffOp]) -> (usize, usize) {
    let mut added = 0;
    let mut removed = 0;
    for op in ops {
        match op {
            DiffOp::Insert(s) => added += s.split_whitespace().count(),
            DiffOp::Delete(s) => removed += s.split_whitespace().count(),
            DiffOp::Equal(_) => {}
        }
    }
    (added, removed)
}

pub fn render_plain(ops: &[DiffOp]) -> String {
    let mut out = String::new();
    for op in ops {
        match op {
            DiffOp::Equal(s) => out.push_str(s),
            DiffOp::Delete(s) => {
                out.push_str("[-");
                out.push_str(s.trim_end());
                out.push_str("-] ");
            }
            DiffOp::Insert(s) => {
                out.push_str("[+");
                out.push_str(s.trim_end());
                out.push_str("+] ");
            }
        }
    }
    out.trim_end().to_string()
}

/// HTML fragment for the diff view. Text is escaped; classes are diff-add and
/// diff-del.
pub fn render_html(ops: &[DiffOp]) -> String {
    let mut out = String::new();
    for op in ops {
        match op {
            DiffOp::Equal(s) => out.push_str(&crate::blocks::escape_html(s)),
            DiffOp::Delete(s) => {
                out.push_str("<span class=\"diff-del\">");
                out.push_str(&crate::blocks::escape_html(s.trim_end()));
                out.push_str("</span> ");
            }
            DiffOp::Insert(s) => {
                out.push_str("<span class=\"diff-add\">");
                out.push_str(&crate::blocks::escape_html(s.trim_end()));
                out.push_str("</span> ");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_text_has_no_changes() {
        let ops = diff_words("Ein Satz", "Ein Satz");
        assert_eq!(ops, vec![DiffOp::Equal("Ein Satz".into())]);
        assert_eq!(summary(&ops), (0, 0));
    }

    #[test]
    fn changed_word_is_reported() {
        let ops = diff_words("Der alte Absatz", "Der neue Absatz");
        let (added, removed) = summary(&ops);
        assert_eq!(added, 1);
        assert_eq!(removed, 1);
        let plain = render_plain(&ops);
        assert!(plain.contains("[-alte-]"), "{plain}");
        assert!(plain.contains("[+neue+]"), "{plain}");
    }

    #[test]
    fn html_escapes_markup() {
        let ops = diff_words("a <b>", "a <c>");
        let html = render_html(&ops);
        assert!(!html.contains("<b>"));
        assert!(html.contains("&lt;"));
    }
}
