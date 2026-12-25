use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::omml::{latex_to_omml_display, latex_to_omml_inline, xml_escape};
use crate::parser::{Block, DocumentAst, Inline};

const NS_W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_M: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";
const NS_WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_PIC: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";

// A4 = 11906 x 16838 twips; margins: top/bottom 1440 (2.54cm), left/right 1600 (2.82cm) -> content width = 8706 twips (~15.36cm)
const PAGE_W: u32 = 11906;
const PAGE_H: u32 = 16838;
const MARGIN_TB: u32 = 1440;
const MARGIN_LR: u32 = 1600;
const CONTENT_W: u32 = PAGE_W - 2 * MARGIN_LR; // 8706 twips

struct MediaImage {
    rid: String,
    zip_path: String,
    bytes: Vec<u8>,
}

fn read_png_dims(bytes: &[u8]) -> (u32, u32) {
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        if w > 0 && h > 0 {
            return (w, h);
        }
    }
    (1200, 700)
}

fn rpr(ea: &str, ascii: &str, sz: u32, bold: bool, color: Option<&str>) -> String {
    let mut s = format!(
        "<w:rPr><w:rFonts w:ascii=\"{ascii}\" w:hAnsi=\"{ascii}\" w:eastAsia=\"{ea}\" w:cs=\"{ascii}\"/>"
    );
    if bold {
        s.push_str("<w:b/><w:bCs/>");
    }
    if let Some(c) = color {
        s.push_str(&format!("<w:color w:val=\"{c}\"/>"));
    }
    s.push_str(&format!("<w:sz w:val=\"{sz}\"/><w:szCs w:val=\"{sz}\"/></w:rPr>"));
    s
}

fn text_run(text: &str, ea: &str, ascii: &str, sz: u32, bold: bool, color: Option<&str>) -> String {
    format!(
        "<w:r>{}<w:t xml:space=\"preserve\">{}</w:t></w:r>",
        rpr(ea, ascii, sz, bold, color),
        xml_escape(text)
    )
}

fn emit_inlines(inlines: &[Inline], ea: &str, ascii: &str, sz: u32, base_bold: bool, out: &mut String) {
    for inl in inlines {
        match inl {
            Inline::Text(t) => out.push_str(&text_run(t, ea, ascii, sz, base_bold, None)),
            Inline::Bold(t) => out.push_str(&text_run(t, ea, ascii, sz, true, None)),
            Inline::Code(t) => {
                out.push_str(&format!(
                    "<w:r><w:rPr><w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" w:eastAsia=\"{ea}\"/><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F1F5F9\"/><w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/></w:rPr><w:t xml:space=\"preserve\">{1}</w:t></w:r>",
                    sz.saturating_sub(2).max(16),
                    xml_escape(t)
                ));
            }
            Inline::Math(latex) => {
                out.push_str(&latex_to_omml_inline(latex, sz));
            }
            Inline::Footnote(id) => {
                out.push_str(&format!(
                    "<w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:eastAsia=\"宋体\"/><w:vertAlign w:val=\"superscript\"/><w:sz w:val=\"18\"/></w:rPr><w:footnoteReference w:id=\"{id}\"/></w:r>"
                ));
            }
        }
    }
}

fn build_cover_section(ast: &DocumentAst, doc: &mut String) {
    let m = &ast.meta;
    // Top school header
    doc.push_str("<w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"360\" w:after=\"480\" w:line=\"360\" w:lineRule=\"auto\"/></w:pPr>");
    doc.push_str(&text_run(&m.school, "黑体", "Times New Roman", 32, true, Some("1F2937")));
    doc.push_str("</w:p>");

    // Thesis badge
    doc.push_str("<w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"240\" w:after=\"640\"/></w:pPr>");
    doc.push_str(&text_run("硕 士 学 位 论 文", "宋体", "Times New Roman", 44, true, Some("111827")));
    doc.push_str("</w:p>");

    // Main title
    doc.push_str("<w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"200\" w:after=\"180\" w:line=\"520\" w:lineRule=\"exact\"/></w:pPr>");
    doc.push_str(&text_run(&m.title, "黑体", "Times New Roman", 36, true, Some("0F172A")));
    doc.push_str("</w:p>");

    // Subtitle
    if !m.subtitle.is_empty() {
        doc.push_str("<w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"80\" w:after=\"1200\" w:line=\"360\" w:lineRule=\"auto\"/></w:pPr>");
        doc.push_str(&text_run(&m.subtitle, "仿宋", "Times New Roman", 26, false, Some("475569")));
        doc.push_str("</w:p>");
    }

    // Cover metadata underline table (centered, clean academic layout)
    let fields = [
        ("作    者", m.author.as_str()),
        ("学    号", m.student_id.as_str()),
        ("所在学院", m.school.as_str()),
        ("学科专业", m.major.as_str()),
        ("指导教师", m.advisor.as_str()),
        ("完成日期", m.date.as_str()),
    ];
    doc.push_str("<w:tbl><w:tblPr><w:tblW w:w=\"6200\" w:type=\"dxa\"/><w:jc w:val=\"center\"/>");
    doc.push_str("<w:tblBorders><w:top w:val=\"none\"/><w:left w:val=\"none\"/><w:bottom w:val=\"none\"/><w:right w:val=\"none\"/><w:insideH w:val=\"none\"/><w:insideV w:val=\"none\"/></w:tblBorders>");
    doc.push_str("<w:tblCellMar><w:top w:w=\"90\" w:type=\"dxa\"/><w:bottom w:w=\"90\" w:type=\"dxa\"/><w:left w:w=\"100\" w:type=\"dxa\"/><w:right w:w=\"100\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr>");
    doc.push_str("<w:tblGrid><w:gridCol w:w=\"1900\"/><w:gridCol w:w=\"4300\"/></w:tblGrid>");
    for (k, v) in fields {
        doc.push_str("<w:tr><w:trPr><w:cantSplit/></w:trPr>");
        doc.push_str("<w:tc><w:tcPr><w:tcW w:w=\"1900\" w:type=\"dxa\"/><w:vAlign w:val=\"bottom\"/></w:tcPr>");
        doc.push_str("<w:p><w:pPr><w:jc w:val=\"right\"/><w:spacing w:before=\"40\" w:after=\"40\"/></w:pPr>");
        doc.push_str(&text_run(&format!("{k}："), "黑体", "Times New Roman", 28, false, Some("1E293B")));
        doc.push_str("</w:p></w:tc>");

        doc.push_str("<w:tc><w:tcPr><w:tcW w:w=\"4300\" w:type=\"dxa\"/><w:tcBorders><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"0\" w:color=\"334155\"/></w:tcBorders><w:vAlign w:val=\"bottom\"/></w:tcPr>");
        doc.push_str("<w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"40\" w:after=\"40\"/></w:pPr>");
        doc.push_str(&text_run(v, "宋体", "Times New Roman", 28, false, Some("0F172A")));
        doc.push_str("</w:p></w:tc></w:tr>");
    }
    doc.push_str("</w:tbl>");

    // Inline section break paragraph ending Cover Section (Section 1: NO header/footer, zero extra blank page)
    doc.push_str(&format!(
        "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/><w:sectPr>\
        <w:headerReference w:type=\"default\" r:id=\"rIdHdr1\"/>\
        <w:footerReference w:type=\"default\" r:id=\"rIdFtr1\"/>\
        <w:type w:val=\"nextPage\"/>\
        <w:pgSz w:w=\"{PAGE_W}\" w:h=\"{PAGE_H}\"/>\
        <w:pgMar w:top=\"{MARGIN_TB}\" w:right=\"{MARGIN_LR}\" w:bottom=\"{MARGIN_TB}\" w:left=\"{MARGIN_LR}\" w:header=\"851\" w:footer=\"992\" w:gutter=\"0\"/>\
        </w:sectPr></w:pPr></w:p>"
    ));
}

fn build_front_matter_section(ast: &DocumentAst, doc: &mut String) {
    let m = &ast.meta;

    // Chinese Abstract
    doc.push_str("<w:p><w:pPr><w:jc w:val=\"center\"/><w:keepNext/><w:spacing w:before=\"120\" w:after=\"240\"/></w:pPr>");
    doc.push_str(&text_run("摘  要", "黑体", "Times New Roman", 32, true, None));
    doc.push_str("</w:p>");

    doc.push_str("<w:p><w:pPr><w:jc w:val=\"both\"/><w:ind w:firstLineChars=\"200\" w:firstLine=\"480\"/><w:spacing w:before=\"0\" w:after=\"120\" w:line=\"400\" w:lineRule=\"exact\"/></w:pPr>");
    doc.push_str(&text_run(&m.abstract_zh, "宋体", "Times New Roman", 24, false, None));
    doc.push_str("</w:p>");

    doc.push_str("<w:p><w:pPr><w:jc w:val=\"both\"/><w:spacing w:before=\"160\" w:after=\"120\" w:line=\"400\" w:lineRule=\"exact\"/></w:pPr>");
    doc.push_str(&text_run("关键词：", "黑体", "Times New Roman", 24, true, None));
    doc.push_str(&text_run(&m.keywords_zh, "宋体", "Times New Roman", 24, false, None));
    doc.push_str("</w:p>");

    // English Abstract (new page inside front matter)
    doc.push_str("<w:p><w:pPr><w:pageBreakBefore/><w:jc w:val=\"center\"/><w:keepNext/><w:spacing w:before=\"120\" w:after=\"240\"/></w:pPr>");
    doc.push_str(&text_run("ABSTRACT", "黑体", "Times New Roman", 32, true, None));
    doc.push_str("</w:p>");

    doc.push_str("<w:p><w:pPr><w:jc w:val=\"both\"/><w:ind w:firstLine=\"480\"/><w:spacing w:before=\"0\" w:after=\"120\" w:line=\"400\" w:lineRule=\"exact\"/></w:pPr>");
    doc.push_str(&text_run(&m.abstract_en, "宋体", "Times New Roman", 24, false, None));
    doc.push_str("</w:p>");

    doc.push_str("<w:p><w:pPr><w:jc w:val=\"both\"/><w:spacing w:before=\"160\" w:after=\"120\" w:line=\"400\" w:lineRule=\"exact\"/></w:pPr>");
    doc.push_str(&text_run("Keywords: ", "黑体", "Times New Roman", 24, true, None));
    doc.push_str(&text_run(&m.keywords_en, "宋体", "Times New Roman", 24, false, None));
    doc.push_str("</w:p>");

    // Native Word TOC Page
    doc.push_str("<w:p><w:pPr><w:pageBreakBefore/><w:jc w:val=\"center\"/><w:keepNext/><w:spacing w:before=\"120\" w:after=\"240\"/></w:pPr>");
    doc.push_str(&text_run("目  录", "黑体", "Times New Roman", 32, true, None));
    doc.push_str("</w:p>");

    // Native TOC field with dirty="true" so Word updates automatically on open
    doc.push_str(
        "<w:p><w:pPr><w:spacing w:before=\"60\" w:after=\"60\" w:line=\"360\" w:lineRule=\"exact\"/></w:pPr>\
        <w:r><w:fldChar w:fldCharType=\"begin\" w:dirty=\"true\"/></w:r>\
        <w:r><w:instrText xml:space=\"preserve\"> TOC \\o \"1-3\" \\h \\z \\u </w:instrText></w:r>\
        <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>\
        <w:r><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:eastAsia=\"宋体\"/><w:color w:val=\"64748B\"/><w:sz w:val=\"21\"/></w:rPr><w:t>（在 Word 中打开时将自动更新目录页码，或右键选择“更新域”）</w:t></w:r>\
        <w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p>"
    );

    // End Section 2 (Roman I, II, III... page numbers)
    doc.push_str(&format!(
        "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/><w:sectPr>\
        <w:headerReference w:type=\"default\" r:id=\"rIdHdr2\"/>\
        <w:footerReference w:type=\"default\" r:id=\"rIdFtr2\"/>\
        <w:type w:val=\"nextPage\"/>\
        <w:pgSz w:w=\"{PAGE_W}\" w:h=\"{PAGE_H}\"/>\
        <w:pgMar w:top=\"{MARGIN_TB}\" w:right=\"{MARGIN_LR}\" w:bottom=\"{MARGIN_TB}\" w:left=\"{MARGIN_LR}\" w:header=\"851\" w:footer=\"992\" w:gutter=\"0\"/>\
        <w:pgNumType w:fmt=\"upperRoman\" w:start=\"1\"/>\
        </w:sectPr></w:pPr></w:p>"
    ));
}

fn build_body_section(ast: &DocumentAst, base_dir: &Path, doc: &mut String, media: &mut Vec<MediaImage>) -> Result<(), String> {
    let mut first_h1 = true;
    let mut doc_pr_id = 1u32;

    for block in &ast.blocks {
        match block {
            Block::Heading { level, text } => match *level {
                1 => {
                    let pb = if first_h1 {
                        first_h1 = false;
                        ""
                    } else {
                        "<w:pageBreakBefore/>"
                    };
                    doc.push_str(&format!(
                        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/>{pb}<w:keepNext/><w:jc w:val=\"center\"/><w:spacing w:before=\"240\" w:after=\"200\" w:line=\"420\" w:lineRule=\"exact\"/><w:outlineLvl w:val=\"0\"/></w:pPr>"
                    ));
                    doc.push_str(&text_run(text, "黑体", "Times New Roman", 32, true, None));
                    doc.push_str("</w:p>");
                }
                2 => {
                    doc.push_str(
                        "<w:p><w:pPr><w:pStyle w:val=\"Heading2\"/><w:keepNext/><w:jc w:val=\"left\"/><w:spacing w:before=\"220\" w:after=\"120\" w:line=\"400\" w:lineRule=\"exact\"/><w:outlineLvl w:val=\"1\"/></w:pPr>"
                    );
                    doc.push_str(&text_run(text, "黑体", "Times New Roman", 28, true, None));
                    doc.push_str("</w:p>");
                }
                _ => {
                    doc.push_str(
                        "<w:p><w:pPr><w:pStyle w:val=\"Heading3\"/><w:keepNext/><w:jc w:val=\"left\"/><w:spacing w:before=\"160\" w:after=\"80\" w:line=\"400\" w:lineRule=\"exact\"/><w:outlineLvl w:val=\"2\"/></w:pPr>"
                    );
                    doc.push_str(&text_run(text, "黑体", "Times New Roman", 24, true, None));
                    doc.push_str("</w:p>");
                }
            },

            Block::Paragraph(inlines) => {
                doc.push_str(
                    "<w:p><w:pPr><w:jc w:val=\"both\"/><w:ind w:firstLineChars=\"200\" w:firstLine=\"480\"/><w:spacing w:before=\"0\" w:after=\"80\" w:line=\"400\" w:lineRule=\"exact\"/></w:pPr>"
                );
                emit_inlines(inlines, "宋体", "Times New Roman", 24, false, doc);
                doc.push_str("</w:p>");
            }

            Block::OrderedItem { num, inlines } => {
                doc.push_str(
                    "<w:p><w:pPr><w:jc w:val=\"both\"/><w:ind w:left=\"480\" w:hanging=\"360\"/><w:spacing w:before=\"40\" w:after=\"60\" w:line=\"400\" w:lineRule=\"exact\"/></w:pPr>"
                );
                doc.push_str(&text_run(&format!("{num} "), "宋体", "Times New Roman", 24, true, None));
                emit_inlines(inlines, "宋体", "Times New Roman", 24, false, doc);
                doc.push_str("</w:p>");
            }

            Block::DisplayMath { latex, tag } => {
                // Borderless 3-column table: 9% left | 82% centered OMML | 9% right-aligned equation tag
                let col_side = CONTENT_W * 9 / 100;
                let col_mid = CONTENT_W - 2 * col_side;
                doc.push_str(&format!(
                    "<w:tbl><w:tblPr><w:tblW w:w=\"{CONTENT_W}\" w:type=\"dxa\"/><w:jc w:val=\"center\"/>\
                    <w:tblBorders><w:top w:val=\"none\"/><w:left w:val=\"none\"/><w:bottom w:val=\"none\"/><w:right w:val=\"none\"/><w:insideH w:val=\"none\"/><w:insideV w:val=\"none\"/></w:tblBorders>\
                    <w:tblCellMar><w:top w:w=\"80\" w:type=\"dxa\"/><w:bottom w:w=\"80\" w:type=\"dxa\"/><w:left w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"0\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr>\
                    <w:tblGrid><w:gridCol w:w=\"{col_side}\"/><w:gridCol w:w=\"{col_mid}\"/><w:gridCol w:w=\"{col_side}\"/></w:tblGrid>\
                    <w:tr><w:trPr><w:cantSplit/></w:trPr>"
                ));
                // Left spacer cell
                doc.push_str(&format!(
                    "<w:tc><w:tcPr><w:tcW w:w=\"{col_side}\" w:type=\"dxa\"/><w:vAlign w:val=\"center\"/></w:tcPr><w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr></w:p></w:tc>"
                ));
                // Center OMML equation cell (MUST use lineRule="auto" so tall fractions/matrices are NEVER clipped!)
                doc.push_str(&format!(
                    "<w:tc><w:tcPr><w:tcW w:w=\"{col_mid}\" w:type=\"dxa\"/><w:vAlign w:val=\"center\"/></w:tcPr><w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"60\" w:after=\"60\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr>"
                ));
                doc.push_str(&latex_to_omml_display(latex, 24));
                doc.push_str("</w:p></w:tc>");
                // Right-aligned equation number cell
                doc.push_str(&format!(
                    "<w:tc><w:tcPr><w:tcW w:w=\"{col_side}\" w:type=\"dxa\"/><w:vAlign w:val=\"center\"/></w:tcPr><w:p><w:pPr><w:jc w:val=\"right\"/><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr>"
                ));
                if let Some(t) = tag {
                    doc.push_str(&text_run(&format!("({t})"), "宋体", "Times New Roman", 22, false, None));
                }
                doc.push_str("</w:p></w:tc></w:tr></w:tbl>");
            }

            Block::Table { headers, rows, caption } => {
                // Table caption above table (五号黑体 centered + keepNext)
                if !caption.is_empty() {
                    doc.push_str(
                        "<w:p><w:pPr><w:jc w:val=\"center\"/><w:keepNext/><w:spacing w:before=\"180\" w:after=\"80\" w:line=\"320\" w:lineRule=\"exact\"/></w:pPr>"
                    );
                    doc.push_str(&text_run(caption, "黑体", "Times New Roman", 21, true, None));
                    doc.push_str("</w:p>");
                }
                let ncols = headers.len().max(1);
                let col_w = CONTENT_W / (ncols as u32);
                // Three-line academic table: top=1.5pt (sz=12), bottom=1.5pt (sz=12), no vertical lines
                doc.push_str(&format!(
                    "<w:tbl><w:tblPr><w:tblW w:w=\"{CONTENT_W}\" w:type=\"dxa\"/><w:jc w:val=\"center\"/>\
                    <w:tblBorders>\
                    <w:top w:val=\"single\" w:sz=\"12\" w:space=\"0\" w:color=\"000000\"/>\
                    <w:bottom w:val=\"single\" w:sz=\"12\" w:space=\"0\" w:color=\"000000\"/>\
                    <w:left w:val=\"none\"/><w:right w:val=\"none\"/><w:insideH w:val=\"none\"/><w:insideV w:val=\"none\"/>\
                    </w:tblBorders>\
                    <w:tblCellMar><w:top w:w=\"75\" w:type=\"dxa\"/><w:bottom w:w=\"75\" w:type=\"dxa\"/><w:left w:w=\"85\" w:type=\"dxa\"/><w:right w:w=\"85\" w:type=\"dxa\"/></w:tblCellMar>\
                    </w:tblPr><w:tblGrid>"
                ));
                for _ in 0..ncols {
                    doc.push_str(&format!("<w:gridCol w:w=\"{col_w}\"/>"));
                }
                doc.push_str("</w:tblGrid>");

                // Header row with tblHeader + cantSplit + 0.75pt (sz=6) bottom border
                doc.push_str("<w:tr><w:trPr><w:tblHeader/><w:cantSplit/></w:trPr>");
                for cell in headers {
                    doc.push_str(&format!(
                        "<w:tc><w:tcPr><w:tcW w:w=\"{col_w}\" w:type=\"dxa\"/><w:tcBorders><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"0\" w:color=\"000000\"/></w:tcBorders><w:vAlign w:val=\"center\"/></w:tcPr>\
                        <w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"20\" w:after=\"20\" w:line=\"300\" w:lineRule=\"exact\"/></w:pPr>"
                    ));
                    emit_inlines(cell, "黑体", "Times New Roman", 20, true, doc);
                    doc.push_str("</w:p></w:tc>");
                }
                doc.push_str("</w:tr>");

                // Body rows with cantSplit
                for row in rows {
                    doc.push_str("<w:tr><w:trPr><w:cantSplit/></w:trPr>");
                    for (ci, cell) in row.iter().enumerate() {
                        let align = if ci == 0 { "left" } else { "center" };
                        doc.push_str(&format!(
                            "<w:tc><w:tcPr><w:tcW w:w=\"{col_w}\" w:type=\"dxa\"/><w:vAlign w:val=\"center\"/></w:tcPr>\
                            <w:p><w:pPr><w:jc w:val=\"{align}\"/><w:spacing w:before=\"20\" w:after=\"20\" w:line=\"300\" w:lineRule=\"exact\"/></w:pPr>"
                        ));
                        emit_inlines(cell, "宋体", "Times New Roman", 20, false, doc);
                        doc.push_str("</w:p></w:tc>");
                    }
                    doc.push_str("</w:tr>");
                }
                doc.push_str("</w:tbl>");
                // Small post-table breathing room
                doc.push_str("<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"80\" w:line=\"100\" w:lineRule=\"exact\"/></w:pPr></w:p>");
            }

            Block::Figure { caption, path } => {
                let img_path = base_dir.join(path);
                let bytes = fs::read(&img_path)
                    .map_err(|e| format!("Failed to read image {}: {}", img_path.display(), e))?;
                let (pw, ph) = read_png_dims(&bytes);
                // Fit within max 14.2 cm width (5,112,000 EMU) and 9.5 cm height (3,420,000 EMU) preserving exact aspect ratio
                let max_w: f64 = 5_112_000.0;
                let max_h: f64 = 3_420_000.0;
                let scale = (max_w / (pw as f64)).min(max_h / (ph as f64));
                let emu_w = ((pw as f64) * scale).round() as u64;
                let emu_h = ((ph as f64) * scale).round() as u64;

                let idx = media.len() + 1;
                let rid = format!("rIdImg{idx}");
                let zip_path = format!("word/media/image{idx}.png");
                media.push(MediaImage { rid: rid.clone(), zip_path, bytes });

                let pid = doc_pr_id;
                doc_pr_id += 1;
                // Picture paragraph with keepNext + lineRule="auto" so images are NEVER clipped!
                doc.push_str(&format!(
                    "<w:p><w:pPr><w:jc w:val=\"center\"/><w:keepNext/><w:spacing w:before=\"160\" w:after=\"60\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr>\
                    <w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">\
                    <wp:extent cx=\"{emu_w}\" cy=\"{emu_h}\"/>\
                    <wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/>\
                    <wp:docPr id=\"{pid}\" name=\"Picture {pid}\"/>\
                    <wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr>\
                    <a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
                    <pic:pic><pic:nvPicPr><pic:cNvPr id=\"{pid}\" name=\"image{idx}.png\"/><pic:cNvPicPr/></pic:nvPicPr>\
                    <pic:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
                    <pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{emu_w}\" cy=\"{emu_h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr>\
                    </pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"
                ));

                // Figure caption (五号宋体 centered beneath image)
                doc.push_str(
                    "<w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"40\" w:after=\"180\" w:line=\"320\" w:lineRule=\"exact\"/></w:pPr>"
                );
                doc.push_str(&text_run(caption, "宋体", "Times New Roman", 21, false, Some("1E293B")));
                doc.push_str("</w:p>");
            }

            Block::CodeBlock { _lang: _, code } => {
                // Single-cell shaded code box with Consolas + keepLines + cantSplit
                doc.push_str(&format!(
                    "<w:tbl><w:tblPr><w:tblW w:w=\"{CONTENT_W}\" w:type=\"dxa\"/><w:jc w:val=\"center\"/>\
                    <w:tblBorders>\
                    <w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"CBD5E1\"/>\
                    <w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"CBD5E1\"/>\
                    <w:left w:val=\"single\" w:sz=\"12\" w:space=\"0\" w:color=\"64748B\"/>\
                    <w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"CBD5E1\"/>\
                    </w:tblBorders>\
                    <w:tblCellMar><w:top w:w=\"100\" w:type=\"dxa\"/><w:bottom w:w=\"100\" w:type=\"dxa\"/><w:left w:w=\"160\" w:type=\"dxa\"/><w:right w:w=\"140\" w:type=\"dxa\"/></w:tblCellMar>\
                    </w:tblPr><w:tblGrid><w:gridCol w:w=\"{CONTENT_W}\"/></w:tblGrid>\
                    <w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr><w:tcW w:w=\"{CONTENT_W}\" w:type=\"dxa\"/><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F8FAFC\"/></w:tcPr>"
                ));
                for cline in code.lines() {
                    doc.push_str("<w:p><w:pPr><w:keepLines/><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"280\" w:lineRule=\"exact\"/></w:pPr>");
                    doc.push_str(&text_run(cline, "宋体", "Consolas", 19, false, Some("0F172A")));
                    doc.push_str("</w:p>");
                }
                doc.push_str("</w:tc></w:tr></w:tbl>");
                doc.push_str("<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"80\" w:line=\"100\" w:lineRule=\"exact\"/></w:pPr></w:p>");
            }

            Block::Reference { text } => {
                doc.push_str(
                    "<w:p><w:pPr><w:jc w:val=\"both\"/><w:ind w:left=\"480\" w:hangingChars=\"200\" w:hanging=\"480\"/><w:spacing w:before=\"20\" w:after=\"40\" w:line=\"360\" w:lineRule=\"exact\"/></w:pPr>"
                );
                doc.push_str(&text_run(text, "宋体", "Times New Roman", 21, false, None));
                doc.push_str("</w:p>");
            }
        }
    }

    // Final Section 3 sectPr (Main body: Arabic page numbers starting at 1, header3 + footer3)
    doc.push_str(&format!(
        "<w:sectPr>\
        <w:headerReference w:type=\"default\" r:id=\"rIdHdr3\"/>\
        <w:footerReference w:type=\"default\" r:id=\"rIdFtr3\"/>\
        <w:pgSz w:w=\"{PAGE_W}\" w:h=\"{PAGE_H}\"/>\
        <w:pgMar w:top=\"{MARGIN_TB}\" w:right=\"{MARGIN_LR}\" w:bottom=\"{MARGIN_TB}\" w:left=\"{MARGIN_LR}\" w:header=\"851\" w:footer=\"992\" w:gutter=\"0\"/>\
        <w:pgNumType w:fmt=\"decimal\" w:start=\"1\"/>\
        </w:sectPr>"
    ));
    Ok(())
}

fn build_footnotes_xml(ast: &DocumentAst) -> String {
    let mut s = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <w:footnotes xmlns:w=\"{NS_W}\" xmlns:r=\"{NS_R}\">\
        <w:footnote w:type=\"separator\" w:id=\"-1\"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>\
        <w:footnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"
    );
    let mut ids: Vec<usize> = ast.footnotes.keys().copied().collect();
    ids.sort_unstable();
    for id in ids {
        let body = &ast.footnotes[&id];
        s.push_str(&format!(
            "<w:footnote w:id=\"{id}\"><w:p><w:pPr><w:pStyle w:val=\"FootnoteText\"/><w:spacing w:before=\"0\" w:after=\"40\" w:line=\"280\" w:lineRule=\"exact\"/></w:pPr>\
            <w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/><w:vertAlign w:val=\"superscript\"/><w:sz w:val=\"18\"/></w:rPr><w:footnoteRef/></w:r>\
            <w:r>{}<w:t xml:space=\"preserve\"> {}</w:t></w:r></w:p></w:footnote>",
            rpr("宋体", "Times New Roman", 18, false, Some("334155")),
            xml_escape(body)
        ));
    }
    s.push_str("</w:footnotes>");
    s
}

fn header_xml(text: Option<&str>) -> String {
    match text {
        None => format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
            <w:hdr xmlns:w=\"{NS_W}\"><w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\"/></w:pPr></w:p></w:hdr>"
        ),
        Some(t) => format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
            <w:hdr xmlns:w=\"{NS_W}\"><w:p><w:pPr><w:jc w:val=\"center\"/>\
            <w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"4\" w:color=\"475569\"/></w:pBdr>\
            <w:spacing w:before=\"0\" w:after=\"0\"/></w:pPr>{}</w:p></w:hdr>",
            text_run(t, "宋体", "Times New Roman", 18, false, Some("475569"))
        ),
    }
}

fn footer_xml(with_page_num: bool) -> String {
    if !with_page_num {
        return format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
            <w:ftr xmlns:w=\"{NS_W}\"><w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\"/></w:pPr></w:p></w:ftr>"
        );
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <w:ftr xmlns:w=\"{NS_W}\"><w:p><w:pPr><w:jc w:val=\"center\"/><w:spacing w:before=\"0\" w:after=\"0\"/></w:pPr>\
        <w:r><w:fldChar w:fldCharType=\"begin\"/></w:r>\
        <w:r><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r>\
        <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>\
        <w:r>{}<w:t>1</w:t></w:r>\
        <w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p></w:ftr>",
        rpr("宋体", "Times New Roman", 18, false, Some("475569"))
    )
}

fn styles_xml() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <w:styles xmlns:w=\"{NS_W}\">\
        <w:docDefaults><w:rPrDefault><w:rPr>\
        <w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:eastAsia=\"宋体\" w:cs=\"Times New Roman\"/>\
        <w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/>\
        <w:lang w:val=\"en-US\" w:eastAsia=\"zh-CN\"/>\
        </w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:line=\"240\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\
        <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:qFormat/>\
        <w:pPr><w:keepNext/><w:jc w:val=\"center\"/><w:outlineLvl w:val=\"0\"/></w:pPr>\
        <w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:eastAsia=\"黑体\"/><w:b/><w:sz w:val=\"32\"/></w:rPr></w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"Heading2\"><w:name w:val=\"heading 2\"/><w:basedOn w:val=\"Normal\"/><w:qFormat/>\
        <w:pPr><w:keepNext/><w:outlineLvl w:val=\"1\"/></w:pPr>\
        <w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:eastAsia=\"黑体\"/><w:b/><w:sz w:val=\"28\"/></w:rPr></w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"Heading3\"><w:name w:val=\"heading 3\"/><w:basedOn w:val=\"Normal\"/><w:qFormat/>\
        <w:pPr><w:keepNext/><w:outlineLvl w:val=\"2\"/></w:pPr>\
        <w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:eastAsia=\"黑体\"/><w:b/><w:sz w:val=\"24\"/></w:rPr></w:style>\
        <w:style w:type=\"paragraph\" w:styleId=\"FootnoteText\"><w:name w:val=\"footnote text\"/><w:basedOn w:val=\"Normal\"/>\
        <w:rPr><w:sz w:val=\"18\"/></w:rPr></w:style>\
        <w:style w:type=\"character\" w:styleId=\"FootnoteReference\"><w:name w:val=\"footnote reference\"/><w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr></w:style>\
        </w:styles>"
    )
}

fn settings_xml() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <w:settings xmlns:w=\"{NS_W}\" xmlns:m=\"{NS_M}\">\
        <w:updateFields w:val=\"true\"/>\
        <w:defaultTabStop w:val=\"420\"/>\
        <w:characterSpacingControl w:val=\"compressPunctuation\"/>\
        <w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat>\
        <m:mathPr><m:mathFont m:val=\"Cambria Math\"/><m:brkBin m:val=\"before\"/><m:brkBinSub m:val=\"--\"/><m:smallFrac m:val=\"0\"/><m:dispDef/><m:lMargin m:val=\"0\"/><m:rMargin m:val=\"0\"/><m:defJc m:val=\"centerGroup\"/><m:wrapIndent m:val=\"1440\"/><m:intLim m:val=\"subSup\"/><m:naryLim m:val=\"undOvr\"/></m:mathPr>\
        </w:settings>"
    )
}

pub fn write_docx(ast: &DocumentAst, base_dir: &Path, out_path: &Path) -> Result<(), String> {
    let mut media: Vec<MediaImage> = Vec::new();
    let mut body_xml = String::with_capacity(128 * 1024);
    body_xml.push_str(&format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <w:document xmlns:w=\"{NS_W}\" xmlns:r=\"{NS_R}\" xmlns:m=\"{NS_M}\" xmlns:wp=\"{NS_WP}\" xmlns:a=\"{NS_A}\" xmlns:pic=\"{NS_PIC}\"><w:body>"
    ));

    build_cover_section(ast, &mut body_xml);
    build_front_matter_section(ast, &mut body_xml);
    build_body_section(ast, base_dir, &mut body_xml, &mut media)?;
    body_xml.push_str("</w:body></w:document>");

    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
        <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
        <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
        <Default Extension=\"png\" ContentType=\"image/png\"/>\
        <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
        <Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
        <Override PartName=\"/word/settings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml\"/>\
        <Override PartName=\"/word/footnotes.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml\"/>\
        <Override PartName=\"/word/header1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\"/>\
        <Override PartName=\"/word/header2.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\"/>\
        <Override PartName=\"/word/header3.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\"/>\
        <Override PartName=\"/word/footer1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/>\
        <Override PartName=\"/word/footer2.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/>\
        <Override PartName=\"/word/footer3.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/>\
        </Types>";

    let root_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
        </Relationships>";

    let mut doc_rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rIdStyles\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
        <Relationship Id=\"rIdSettings\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings\" Target=\"settings.xml\"/>\
        <Relationship Id=\"rIdFootnotes\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes\" Target=\"footnotes.xml\"/>\
        <Relationship Id=\"rIdHdr1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/header\" Target=\"header1.xml\"/>\
        <Relationship Id=\"rIdHdr2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/header\" Target=\"header2.xml\"/>\
        <Relationship Id=\"rIdHdr3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/header\" Target=\"header3.xml\"/>\
        <Relationship Id=\"rIdFtr1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer\" Target=\"footer1.xml\"/>\
        <Relationship Id=\"rIdFtr2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer\" Target=\"footer2.xml\"/>\
        <Relationship Id=\"rIdFtr3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer\" Target=\"footer3.xml\"/>"
    );
    for img in &media {
        let target = img.zip_path.trim_start_matches("word/");
        doc_rels.push_str(&format!(
            "<Relationship Id=\"{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"{target}\"/>",
            img.rid
        ));
    }
    doc_rels.push_str("</Relationships>");

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let file = File::create(out_path).map_err(|e| e.to_string())?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);

    let mut add_str = |name: &str, data: &str| -> Result<(), String> {
        zip.start_file(name, opts).map_err(|e| e.to_string())?;
        zip.write_all(data.as_bytes()).map_err(|e| e.to_string())
    };

    add_str("[Content_Types].xml", content_types)?;
    add_str("_rels/.rels", root_rels)?;
    add_str("word/_rels/document.xml.rels", &doc_rels)?;
    add_str("word/document.xml", &body_xml)?;
    add_str("word/styles.xml", &styles_xml())?;
    add_str("word/settings.xml", &settings_xml())?;
    add_str("word/footnotes.xml", &build_footnotes_xml(ast))?;
    add_str("word/header1.xml", &header_xml(None))?;
    add_str("word/header2.xml", &header_xml(Some("摘  要 / 目  录")))?;
    add_str("word/header3.xml", &header_xml(Some(&ast.meta.header_text)))?;
    add_str("word/footer1.xml", &footer_xml(false))?;
    add_str("word/footer2.xml", &footer_xml(true))?;
    add_str("word/footer3.xml", &footer_xml(true))?;

    // PNGs are already compressed -> store without wasting CPU re-deflating!
    for img in &media {
        zip.start_file(&img.zip_path, stored).map_err(|e| e.to_string())?;
        zip.write_all(&img.bytes).map_err(|e| e.to_string())?;
    }

    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}
