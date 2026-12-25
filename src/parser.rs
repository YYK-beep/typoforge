use std::collections::HashMap;

#[derive(Debug, Default, Clone)]
pub struct Meta {
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub student_id: String,
    pub school: String,
    pub major: String,
    pub advisor: String,
    pub date: String,
    pub header_text: String,
    pub abstract_zh: String,
    pub keywords_zh: String,
    pub abstract_en: String,
    pub keywords_en: String,
}

#[derive(Debug, Clone)]
pub enum Inline {
    Text(String),
    Bold(String),
    Code(String),
    Math(String),
    Footnote(usize),
}

#[derive(Debug, Clone)]
pub enum Block {
    Heading { level: u8, text: String },
    Paragraph(Vec<Inline>),
    OrderedItem { num: String, inlines: Vec<Inline> },
    DisplayMath { latex: String, tag: Option<String> },
    Table { headers: Vec<Vec<Inline>>, rows: Vec<Vec<Vec<Inline>>>, caption: String },
    Figure { caption: String, path: String },
    CodeBlock { _lang: String, code: String },
    Reference { text: String },
}

#[derive(Debug, Clone)]
pub struct DocumentAst {
    pub meta: Meta,
    pub blocks: Vec<Block>,
    pub footnotes: HashMap<usize, String>,
}

pub fn parse_markdown(input: &str) -> DocumentAst {
    let normalized = input.replace("\r\n", "\n");
    let (meta, body) = parse_frontmatter(&normalized);

    let mut footnotes: HashMap<usize, String> = HashMap::new();
    let mut clean_lines: Vec<&str> = Vec::new();
    for line in body.lines() {
        if let Some(rest) = line.strip_prefix("[^") {
            if let Some(pos) = rest.find("]:") {
                if let Ok(id) = rest[..pos].trim().parse::<usize>() {
                    footnotes.insert(id, rest[pos + 2..].trim().to_string());
                    continue;
                }
            }
        }
        clean_lines.push(line);
    }

    let mut blocks: Vec<Block> = Vec::new();
    let mut i = 0usize;
    let n = clean_lines.len();
    let mut in_references = false;

    while i < n {
        let line = clean_lines[i];
        let trimmed = line.trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Code block
        if let Some(lang_raw) = trimmed.strip_prefix("```") {
            let lang = lang_raw.trim().to_string();
            i += 1;
            let mut code_lines = Vec::new();
            while i < n && !clean_lines[i].trim().starts_with("```") {
                code_lines.push(clean_lines[i]);
                i += 1;
            }
            if i < n {
                i += 1; // skip closing ```
            }
            blocks.push(Block::CodeBlock {
                _lang: lang,
                code: code_lines.join("\n"),
            });
            continue;
        }

        // Display math block $$ ... $$
        if trimmed.starts_with("$$") {
            let mut math_lines = Vec::new();
            let after_open = trimmed.trim_start_matches("$$").trim();
            if after_open.ends_with("$$") && after_open.len() >= 2 {
                math_lines.push(after_open.trim_end_matches("$$").trim().to_string());
                i += 1;
            } else {
                if !after_open.is_empty() {
                    math_lines.push(after_open.to_string());
                }
                i += 1;
                while i < n {
                    let cur = clean_lines[i].trim();
                    if cur.ends_with("$$") {
                        let before = cur.trim_end_matches("$$").trim();
                        if !before.is_empty() {
                            math_lines.push(before.to_string());
                        }
                        i += 1;
                        break;
                    }
                    math_lines.push(cur.to_string());
                    i += 1;
                }
            }
            let raw_math = math_lines.join(" ").trim().to_string();
            let (latex, tag) = extract_math_tag(&raw_math);
            blocks.push(Block::DisplayMath { latex, tag });
            continue;
        }

        // Headings
        if let Some(h3) = trimmed.strip_prefix("### ") {
            blocks.push(Block::Heading { level: 3, text: h3.trim().to_string() });
            i += 1;
            continue;
        }
        if let Some(h2) = trimmed.strip_prefix("## ") {
            blocks.push(Block::Heading { level: 2, text: h2.trim().to_string() });
            i += 1;
            continue;
        }
        if let Some(h1) = trimmed.strip_prefix("# ") {
            let txt = h1.trim().to_string();
            in_references = txt == "参考文献" || txt.eq_ignore_ascii_case("references");
            blocks.push(Block::Heading { level: 1, text: txt });
            i += 1;
            continue;
        }

        // Figure ![caption](path)
        if trimmed.starts_with("![") && trimmed.ends_with(')') {
            if let Some(mid) = trimmed.find("](") {
                let caption = trimmed[2..mid].trim().to_string();
                let path = trimmed[mid + 2..trimmed.len() - 1].trim().to_string();
                blocks.push(Block::Figure { caption, path });
                i += 1;
                continue;
            }
        }

        // Markdown Table
        if trimmed.starts_with('|') && i + 1 < n && clean_lines[i + 1].trim().starts_with('|')
            && clean_lines[i + 1].contains("---")
        {
            let header_cells = split_table_row(trimmed);
            i += 2; // skip header and separator
            let mut rows = Vec::new();
            while i < n && clean_lines[i].trim().starts_with('|') {
                let r = split_table_row(clean_lines[i].trim());
                rows.push(r.into_iter().map(|c| parse_inlines(&c)).collect());
                i += 1;
            }
            let mut caption = String::new();
            if i < n {
                let nxt = clean_lines[i].trim();
                if let Some(cap) = nxt.strip_prefix("Table:") {
                    caption = cap.trim().to_string();
                    i += 1;
                }
            }
            blocks.push(Block::Table {
                headers: header_cells.into_iter().map(|c| parse_inlines(&c)).collect(),
                rows,
                caption,
            });
            continue;
        }

        // Reference entries under # 参考文献
        if in_references && trimmed.starts_with('[') {
            blocks.push(Block::Reference { text: trimmed.to_string() });
            i += 1;
            continue;
        }

        // Ordered list item (1. ..., 2. ...)
        if let Some((num, rest)) = parse_ordered_prefix(trimmed) {
            blocks.push(Block::OrderedItem {
                num,
                inlines: parse_inlines(rest),
            });
            i += 1;
            continue;
        }

        // Normal paragraph (join consecutive plain text lines)
        let mut para = String::from(trimmed);
        i += 1;
        while i < n {
            let nxt = clean_lines[i].trim();
            if nxt.is_empty()
                || nxt.starts_with('#')
                || nxt.starts_with("$$")
                || nxt.starts_with("```")
                || nxt.starts_with('|')
                || nxt.starts_with("![")
                || (in_references && nxt.starts_with('['))
                || parse_ordered_prefix(nxt).is_some()
            {
                break;
            }
            para.push(' ');
            para.push_str(nxt);
            i += 1;
        }
        blocks.push(Block::Paragraph(parse_inlines(&para)));
    }

    DocumentAst { meta, blocks, footnotes }
}

fn parse_frontmatter(src: &str) -> (Meta, &str) {
    let mut meta = Meta::default();
    if !src.starts_with("---\n") {
        return (meta, src);
    }
    let rest = &src[4..];
    let Some(end_pos) = rest.find("\n---\n") else {
        return (meta, src);
    };
    let fm = &rest[..end_pos];
    let body = &rest[end_pos + 5..];

    let lines: Vec<&str> = fm.lines().collect();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        if let Some(colon) = line.find(':') {
            let key = line[..colon].trim();
            let val_raw = line[colon + 1..].trim();
            let val = if val_raw == "|" {
                i += 1;
                let mut block = Vec::new();
                while i < lines.len() && (lines[i].starts_with("  ") || lines[i].trim().is_empty()) {
                    block.push(lines[i].trim());
                    i += 1;
                }
                block.join(" ").trim().to_string()
            } else {
                i += 1;
                val_raw.trim_matches('"').trim_matches('\'').to_string()
            };
            match key {
                "title" => meta.title = val,
                "subtitle" => meta.subtitle = val,
                "author" => meta.author = val,
                "student_id" => meta.student_id = val,
                "school" => meta.school = val,
                "major" => meta.major = val,
                "advisor" => meta.advisor = val,
                "date" => meta.date = val,
                "header_text" => meta.header_text = val,
                "abstract_zh" => meta.abstract_zh = val,
                "keywords_zh" => meta.keywords_zh = val,
                "abstract_en" => meta.abstract_en = val,
                "keywords_en" => meta.keywords_en = val,
                _ => {}
            }
        } else {
            i += 1;
        }
    }
    (meta, body)
}

fn extract_math_tag(s: &str) -> (String, Option<String>) {
    if let Some(pos) = s.rfind("\\tag{") {
        if let Some(end) = s[pos + 5..].find('}') {
            let tag = s[pos + 5..pos + 5 + end].trim().to_string();
            let before = s[..pos].trim();
            let after = s[pos + 5 + end + 1..].trim();
            let latex = if after.is_empty() {
                before.to_string()
            } else {
                format!("{} {}", before, after)
            };
            return (latex, Some(tag));
        }
    }
    (s.to_string(), None)
}

fn split_table_row(line: &str) -> Vec<String> {
    let s = line.trim().trim_start_matches('|').trim_end_matches('|');
    s.split('|').map(|c| c.trim().to_string()).collect()
}

fn parse_ordered_prefix(s: &str) -> Option<(String, &str)> {
    let bytes = s.as_bytes();
    let mut k = 0usize;
    while k < bytes.len() && bytes[k].is_ascii_digit() {
        k += 1;
    }
    if k > 0 && k + 1 < bytes.len() && bytes[k] == b'.' && bytes[k + 1] == b' ' {
        Some((s[..=k].to_string(), s[k + 2..].trim()))
    } else {
        None
    }
}

pub fn parse_inlines(s: &str) -> Vec<Inline> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    let mut buf = String::new();

    let flush = |buf: &mut String, out: &mut Vec<Inline>| {
        if !buf.is_empty() {
            out.push(Inline::Text(std::mem::take(buf)));
        }
    };

    while i < n {
        // Footnote [^N]
        if chars[i] == '[' && i + 2 < n && chars[i + 1] == '^' {
            if let Some(rel_end) = chars[i + 2..].iter().position(|&c| c == ']') {
                let id_str: String = chars[i + 2..i + 2 + rel_end].iter().collect();
                if let Ok(fid) = id_str.parse::<usize>() {
                    flush(&mut buf, &mut out);
                    out.push(Inline::Footnote(fid));
                    i = i + 2 + rel_end + 1;
                    continue;
                }
            }
        }
        // Inline math $...$
        if chars[i] == '$' && (i + 1 >= n || chars[i + 1] != '$') {
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == '$') {
                let math_str: String = chars[i + 1..i + 1 + rel_end].iter().collect();
                if !math_str.trim().is_empty() {
                    flush(&mut buf, &mut out);
                    out.push(Inline::Math(math_str));
                    i = i + 1 + rel_end + 1;
                    continue;
                }
            }
        }
        // Bold **...**
        if chars[i] == '*' && i + 1 < n && chars[i + 1] == '*' {
            let mut j = i + 2;
            let mut found = None;
            while j + 1 < n {
                if chars[j] == '*' && chars[j + 1] == '*' {
                    found = Some(j);
                    break;
                }
                j += 1;
            }
            if let Some(end) = found {
                let b_str: String = chars[i + 2..end].iter().collect();
                flush(&mut buf, &mut out);
                out.push(Inline::Bold(b_str));
                i = end + 2;
                continue;
            }
        }
        // Inline code `...`
        if chars[i] == '`' {
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == '`') {
                let c_str: String = chars[i + 1..i + 1 + rel_end].iter().collect();
                flush(&mut buf, &mut out);
                out.push(Inline::Code(c_str));
                i = i + 1 + rel_end + 1;
                continue;
            }
        }
        buf.push(chars[i]);
        i += 1;
    }
    flush(&mut buf, &mut out);
    out
}
