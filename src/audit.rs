use std::fs::File;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

#[derive(Debug)]
pub struct AuditReport {
    pub total_score: u32,
    pub checks: Vec<(&'static str, u32, u32, String)>,
}

fn read_entry(zip: &mut ZipArchive<File>, name: &str) -> Option<String> {
    let mut f = zip.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

fn count_substr(hay: &str, needle: &str) -> usize {
    hay.matches(needle).count()
}

pub fn audit_docx(path: &Path) -> Result<AuditReport, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut zip = ZipArchive::new(file).map_err(|e| e.to_string())?;

    let doc = read_entry(&mut zip, "word/document.xml").ok_or("Missing word/document.xml")?;
    let settings = read_entry(&mut zip, "word/settings.xml").unwrap_or_default();
    let footnotes = read_entry(&mut zip, "word/footnotes.xml").unwrap_or_default();
    let mut media_count = 0usize;
    let mut header_count = 0usize;
    let mut footer_count = 0usize;
    for i in 0..zip.len() {
        if let Ok(e) = zip.by_index(i) {
            let n = e.name();
            if n.starts_with("word/media/") { media_count += 1; }
            if n.starts_with("word/header") && n.ends_with(".xml") { header_count += 1; }
            if n.starts_with("word/footer") && n.ends_with(".xml") { footer_count += 1; }
        }
    }

    let mut checks: Vec<(&'static str, u32, u32, String)> = Vec::new();

    // 1. Cover & section count (8 pts)
    let sect_count = count_substr(&doc, "<w:sectPr");
    let s1 = if sect_count >= 3 { 8 } else if sect_count >= 2 { 5 } else { 2 };
    checks.push(("封面与多节结构 (sectPr)", s1, 8, format!("sectPr={sect_count}")));

    // 2. Multi-section Roman + Arabic headers/footers (10 pts)
    let has_roman = doc.contains("upperRoman");
    let has_arabic_start = doc.contains("w:fmt=\"decimal\"") && doc.contains("w:start=\"1\"");
    let mut s2 = 0u32;
    if header_count >= 2 && footer_count >= 2 { s2 += 4; }
    if has_roman { s2 += 3; }
    if has_arabic_start { s2 += 3; }
    checks.push(("差异化页眉页脚与独立页码", s2, 10, format!("hdr={header_count}, ftr={footer_count}, roman={has_roman}, arabic_restart={has_arabic_start}")));

    // 3. Native TOC field + updateFields (6 pts)
    let has_toc = doc.contains("TOC \\o");
    let has_upd = settings.contains("updateFields");
    let s3 = (if has_toc { 4 } else { 0 }) + (if has_upd { 2 } else { 0 });
    checks.push(("自动目录域与刷新标志", s3, 6, format!("toc_field={has_toc}, updateFields={has_upd}")));

    // 4. CJK eastAsia + ascii font separation (10 pts) — count ONLY true <w:t> / <w:t ...> text runs (not <w:tbl>/<w:tr>/<w:tc>!)
    let runs = count_substr(&doc, "<w:t>") + count_substr(&doc, "<w:t ");
    let ea_fonts = count_substr(&doc, "w:eastAsia=");
    let ascii_fonts = count_substr(&doc, "w:ascii=");
    let ratio = if runs > 0 { ((ea_fonts.min(ascii_fonts) as f64) / (runs as f64)).min(1.0) } else { 0.0 };
    let s4 = if ratio >= 0.90 { 10 } else if ratio >= 0.70 { 7 } else if ratio >= 0.40 { 4 } else { 1 };
    checks.push(("中英文字体精确分离 (rFonts)", s4, 10, format!("eastAsia={ea_fonts}, ascii={ascii_fonts}, text_runs={runs} ({:.0}%)", ratio * 100.0)));

    // 5. Chinese firstLineChars="200" + exact 20pt line spacing + outlineLvl (8 pts)
    let flc = count_substr(&doc, "firstLineChars=\"200\"");
    let exact_line = count_substr(&doc, "w:line=\"400\"");
    let outlines = count_substr(&doc, "<w:outlineLvl");
    let mut s5 = 0u32;
    if flc >= 15 { s5 += 3; } else if flc > 0 { s5 += 1; }
    if exact_line >= 15 { s5 += 3; } else if exact_line > 0 { s5 += 1; }
    if outlines >= 10 { s5 += 2; }
    checks.push(("国标2字符缩进/20pt行距/大纲级", s5, 8, format!("firstLineChars={flc}, line400={exact_line}, outlineLvl={outlines}")));

    // 6. Native Word OMML math equations + matrices (16 pts)
    let omath = count_substr(&doc, "<m:oMath>");
    let omath_para = count_substr(&doc, "<m:oMathPara>");
    let matrices = count_substr(&doc, "<m:m>");
    let fracs = count_substr(&doc, "<m:f>");
    let narys = count_substr(&doc, "<m:nary>");
    let mut s6 = 0u32;
    if omath >= 20 { s6 += 8; } else if omath >= 10 { s6 += 5; } else if omath > 0 { s6 += 2; }
    if omath_para >= 9 { s6 += 4; } else if omath_para > 0 { s6 += 2; }
    if matrices >= 1 && fracs >= 5 && narys >= 3 { s6 += 4; }
    checks.push(("原生 Word OMML 数学公式", s6, 16, format!("oMath={omath}, display={omath_para}, frac={fracs}, nary={narys}, matrix={matrices}")));

    // 7. Right-aligned equation tags (1-1)..(5-1) (8 pts)
    let tag_hits = ["(1-1)", "(1-2)", "(2-1)", "(3-1)", "(3-5)", "(4-1)", "(5-1)"]
        .iter()
        .filter(|t| doc.contains(**t))
        .count();
    let s7 = if tag_hits >= 7 && omath_para >= 9 { 8 } else if tag_hits >= 5 { 5 } else { 2 };
    checks.push(("公式居中与右对齐编号", s7, 8, format!("tags_found={tag_hits}/7")));

    // 8. Three-line academic tables (10 pts)
    let tbl_headers = count_substr(&doc, "<w:tblHeader/>");
    let cant_splits = count_substr(&doc, "<w:cantSplit/>");
    let thick_top = count_substr(&doc, "w:top w:val=\"single\" w:sz=\"12\"");
    let mut s8 = 0u32;
    if tbl_headers >= 6 { s8 += 4; } else if tbl_headers > 0 { s8 += 2; }
    if cant_splits >= 25 { s8 += 3; } else if cant_splits > 0 { s8 += 1; }
    if thick_top >= 6 { s8 += 3; } else if thick_top > 0 { s8 += 1; }
    checks.push(("学术三线表 (tblHeader/cantSplit)", s8, 10, format!("tblHeader={tbl_headers}, cantSplit={cant_splits}, top1.5pt={thick_top}")));

    // 9. Embedded high-res figures & keepNext (6 pts)
    let drawings = count_substr(&doc, "<w:drawing>");
    let keep_next = count_substr(&doc, "<w:keepNext/>");
    let s9 = (if media_count >= 4 && drawings >= 4 { 4 } else if media_count > 0 { 2 } else { 0 })
        + (if keep_next >= 20 { 2 } else if keep_next >= 8 { 1 } else { 0 });
    checks.push(("高清插图与图文防分离 (keepNext)", s9, 6, format!("media={media_count}, drawings={drawings}, keepNext={keep_next}")));

    // 10. Code blocks (4 pts)
    let consolas = count_substr(&doc, "Consolas");
    let keep_lines = count_substr(&doc, "<w:keepLines/>");
    let s10 = (if consolas >= 10 { 2 } else if consolas > 0 { 1 } else { 0 })
        + (if keep_lines >= 10 { 2 } else if keep_lines > 0 { 1 } else { 0 });
    checks.push(("代码块等宽与不断页保护", s10, 4, format!("consolas_runs={consolas}, keepLines={keep_lines}")));

    // 11. Native footnotes + hanging-indent references (6 pts)
    let fn_refs = count_substr(&doc, "<w:footnoteReference ");
    let fn_defs = count_substr(&footnotes, "<w:footnote w:id=\"1\"") + count_substr(&footnotes, "<w:footnote w:id=\"2\"")
        + count_substr(&footnotes, "<w:footnote w:id=\"3\"") + count_substr(&footnotes, "<w:footnote w:id=\"4\"");
    let hanging = count_substr(&doc, "hangingChars=\"200\"");
    let s11 = (if fn_refs >= 4 && fn_defs >= 4 { 3 } else { 0 }) + (if hanging >= 15 { 3 } else if hanging > 0 { 1 } else { 0 });
    checks.push(("原生脚注与参考文献悬挂缩进", s11, 6, format!("fn_refs={fn_refs}, fn_xml={fn_defs}, hangingChars={hanging}")));

    // 12. Package completeness (8 pts)
    let valid_root = doc.starts_with("<?xml") && doc.contains("</w:document>");
    let s12 = if valid_root && media_count >= 4 { 8 } else { 4 };
    checks.push(("OOXML 完整性与无损封装", s12, 8, format!("valid_root={valid_root}, zip_entries={}", zip.len())));

    let total_score = checks.iter().map(|c| c.1).sum();
    Ok(AuditReport { total_score, checks })
}
