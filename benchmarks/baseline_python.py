"""
Default Python (`python-docx`) academic thesis typesetting baseline.
Represents the standard, conscientious Python approach (without a custom Rust OOXML/OMML kernel).
"""
import argparse
import os
import re
import time
from pathlib import Path

from docx import Document
from docx.enum.section import WD_SECTION
from docx.enum.table import WD_TABLE_ALIGNMENT, WD_ALIGN_VERTICAL
from docx.enum.text import WD_ALIGN_PARAGRAPH
from docx.oxml import OxmlElement, parse_xml
from docx.oxml.ns import nsdecls, qn
from docx.shared import Cm, Pt, RGBColor


def parse_markdown(text: str):
    text = text.replace("\r\n", "\n")
    meta = {}
    body = text
    if text.startswith("---\n"):
        end = text.find("\n---\n", 4)
        if end != -1:
            fm = text[4:end]
            body = text[end + 5:]
            lines = fm.splitlines()
            i = 0
            while i < len(lines):
                line = lines[i]
                if ":" in line:
                    k, v = line.split(":", 1)
                    k = k.strip()
                    v = v.strip()
                    if v == "|":
                        i += 1
                        buf = []
                        while i < len(lines) and (lines[i].startswith("  ") or not lines[i].strip()):
                            buf.append(lines[i].strip())
                            i += 1
                        meta[k] = " ".join(x for x in buf if x)
                    else:
                        meta[k] = v.strip('"').strip("'")
                        i += 1
                else:
                    i += 1

    footnotes = {}
    clean_lines = []
    for ln in body.splitlines():
        m = re.match(r"^\[\^(\d+)\]:\s*(.*)$", ln)
        if m:
            footnotes[int(m.group(1))] = m.group(2).strip()
        else:
            clean_lines.append(ln)

    blocks = []
    i = 0
    n = len(clean_lines)
    in_refs = False
    while i < n:
        ln = clean_lines[i]
        t = ln.strip()
        if not t:
            i += 1
            continue
        if t.startswith("```"):
            lang = t[3:].strip()
            i += 1
            code = []
            while i < n and not clean_lines[i].strip().startswith("```"):
                code.append(clean_lines[i])
                i += 1
            if i < n:
                i += 1
            blocks.append(("code", lang, "\n".join(code)))
            continue
        if t.startswith("$$"):
            buf = []
            after = t[2:].strip()
            if after.endswith("$$") and len(after) >= 2:
                buf.append(after[:-2].strip())
                i += 1
            else:
                if after:
                    buf.append(after)
                i += 1
                while i < n:
                    cur = clean_lines[i].strip()
                    if cur.endswith("$$"):
                        if cur[:-2].strip():
                            buf.append(cur[:-2].strip())
                        i += 1
                        break
                    buf.append(cur)
                    i += 1
            raw_m = " ".join(buf).strip()
            tag = None
            tm = re.search(r"\\tag\{([^}]+)\}", raw_m)
            if tm:
                tag = tm.group(1).strip()
                raw_m = re.sub(r"\\tag\{[^}]+\}", "", raw_m).strip()
            blocks.append(("math", raw_m, tag))
            continue
        if t.startswith("### "):
            blocks.append(("h3", t[4:].strip()))
            i += 1
            continue
        if t.startswith("## "):
            blocks.append(("h2", t[3:].strip()))
            i += 1
            continue
        if t.startswith("# "):
            ht = t[2:].strip()
            in_refs = ht in ("参考文献", "References")
            blocks.append(("h1", ht))
            i += 1
            continue
        fm = re.match(r"^!\[([^\]]*)\]\(([^)]+)\)$", t)
        if fm:
            blocks.append(("figure", fm.group(1).strip(), fm.group(2).strip()))
            i += 1
            continue
        if t.startswith("|") and i + 1 < n and clean_lines[i + 1].strip().startswith("|") and "---" in clean_lines[i + 1]:
            hdr = [c.strip() for c in t.strip("|").split("|")]
            i += 2
            rows = []
            while i < n and clean_lines[i].strip().startswith("|"):
                rows.append([c.strip() for c in clean_lines[i].strip().strip("|").split("|")])
                i += 1
            cap = ""
            if i < n and clean_lines[i].strip().startswith("Table:"):
                cap = clean_lines[i].strip()[6:].strip()
                i += 1
            blocks.append(("table", hdr, rows, cap))
            continue
        if in_refs and t.startswith("["):
            blocks.append(("ref", t))
            i += 1
            continue
        om = re.match(r"^(\d+\.)\s+(.*)$", t)
        if om:
            blocks.append(("ol", om.group(1), om.group(2)))
            i += 1
            continue
        para = [t]
        i += 1
        while i < n:
            nxt = clean_lines[i].strip()
            if (not nxt or nxt.startswith(("#", "$$", "```", "|", "!["))
                    or (in_refs and nxt.startswith("["))
                    or re.match(r"^\d+\.\s+", nxt)):
                break
            para.append(nxt)
            i += 1
        blocks.append(("p", " ".join(para)))

    return meta, blocks, footnotes


def set_run_font(run, ea="宋体", ascii_f="Times New Roman", sz=12, bold=False, color=None):
    run.font.name = ascii_f
    run.font.size = Pt(sz)
    run.bold = bold
    if color:
        run.font.color.rgb = RGBColor(*color)
    rPr = run._r.get_or_add_rPr()
    rFonts = rPr.find(qn("w:rFonts"))
    if rFonts is None:
        rFonts = OxmlElement("w:rFonts")
        rPr.insert(0, rFonts)
    rFonts.set(qn("w:eastAsia"), ea)
    rFonts.set(qn("w:ascii"), ascii_f)
    rFonts.set(qn("w:hAnsi"), ascii_f)


def set_first_line_chars(p, chars=200):
    pPr = p._p.get_or_add_pPr()
    ind = pPr.find(qn("w:ind"))
    if ind is None:
        ind = OxmlElement("w:ind")
        pPr.append(ind)
    ind.set(qn("w:firstLineChars"), str(chars))


def set_hanging_chars(p, chars=200):
    pPr = p._p.get_or_add_pPr()
    ind = pPr.find(qn("w:ind"))
    if ind is None:
        ind = OxmlElement("w:ind")
        pPr.append(ind)
    ind.set(qn("w:left"), "480")
    ind.set(qn("w:hanging"), "480")
    ind.set(qn("w:hangingChars"), str(chars))


def add_page_number_field(p):
    p.alignment = WD_ALIGN_PARAGRAPH.CENTER
    r1 = p.add_run()
    fld1 = OxmlElement("w:fldChar")
    fld1.set(qn("w:fldCharType"), "begin")
    r1._r.append(fld1)

    r2 = p.add_run()
    instr = OxmlElement("w:instrText")
    instr.set(qn("xml:space"), "preserve")
    instr.text = " PAGE "
    r2._r.append(instr)

    r3 = p.add_run()
    fld2 = OxmlElement("w:fldChar")
    fld2.set(qn("w:fldCharType"), "separate")
    r3._r.append(fld2)

    r4 = p.add_run("1")
    set_run_font(r4, "宋体", "Times New Roman", 9, False, (71, 85, 105))

    r5 = p.add_run()
    fld3 = OxmlElement("w:fldChar")
    fld3.set(qn("w:fldCharType"), "end")
    r5._r.append(fld3)


def set_pg_num_type(section, fmt=None, start=None):
    sectPr = section._sectPr
    pg = sectPr.find(qn("w:pgNumType"))
    if pg is None:
        pg = OxmlElement("w:pgNumType")
        sectPr.append(pg)
    if fmt:
        pg.set(qn("w:fmt"), fmt)
    if start is not None:
        pg.set(qn("w:start"), str(start))


def latex_to_readable_unicode(expr: str) -> str:
    """Typical Python fallback without native OMML compiler."""
    s = expr
    repl = [
        (r"\times", "×"), (r"\cdot", "·"), (r"\approx", "≈"), (r"\in", "∈"),
        (r"\leq", "≤"), (r"\geq", "≥"), (r"\pm", "±"), (r"\to", "→"),
        (r"\partial", "∂"), (r"\sum", "∑"), (r"\int", "∫"), (r"\sqrt", "√"),
        (r"\alpha", "α"), (r"\beta", "β"), (r"\gamma", "γ"), (r"\delta", "δ"),
        (r"\Delta", "Δ"), (r"\varepsilon", "ε"), (r"\epsilon", "ϵ"), (r"\eta", "η"),
        (r"\theta", "θ"), (r"\lambda", "λ"), (r"\mu", "μ"), (r"\rho", "ρ"),
        (r"\sigma", "σ"), (r"\tau", "τ"), (r"\phi", "ϕ"), (r"\omega", "ω"),
        (r"\quad", "  "), (r"\,", " "), (r"\%", "%"), (r"\left", ""), (r"\right", ""),
        (r"\bigg|", "|"), (r"\top", "ᵀ"), (r"\lfloor", "⌊"), (r"\rfloor", "⌋"),
    ]
    for k, v in repl:
        s = s.replace(k, v)
    s = re.sub(r"\\(?:text|mathrm|mathbf|mathcal|mathbb|hat|widehat|bar|tilde)\{([^}]*)\}", r"\1", s)
    return s


def add_inline_text(p, text: str, ea="宋体", ascii_f="Times New Roman", sz=12, base_bold=False):
    pattern = re.compile(r"(\[\^\d+\]|\$[^$]+\$|\*\*[^*]+\*\*|`[^`]+`)")
    pos = 0
    for m in pattern.finditer(text):
        if m.start() > pos:
            r = p.add_run(text[pos:m.start()])
            set_run_font(r, ea, ascii_f, sz, base_bold)
        tok = m.group(0)
        if tok.startswith("[^"):
            # python-docx has no native footnote API -> superscript marker fallback
            fid = tok[2:-1]
            r = p.add_run(f"[{fid}]")
            set_run_font(r, ea, ascii_f, 9, False)
            r.font.superscript = True
        elif tok.startswith("$"):
            r = p.add_run(latex_to_readable_unicode(tok[1:-1]))
            set_run_font(r, ea, "Cambria Math", sz, base_bold)
            r.italic = True
        elif tok.startswith("**"):
            r = p.add_run(tok[2:-2])
            set_run_font(r, ea, ascii_f, sz, True)
        elif tok.startswith("`"):
            r = p.add_run(tok[1:-1])
            set_run_font(r, ea, "Consolas", max(9, sz - 1), False)
        pos = m.end()
    if pos < len(text):
        r = p.add_run(text[pos:])
        set_run_font(r, ea, ascii_f, sz, base_bold)


def set_cell_borders(cell, **kwargs):
    tcPr = cell._tc.get_or_add_tcPr()
    tcBorders = tcPr.find(qn("w:tcBorders"))
    if tcBorders is None:
        tcBorders = OxmlElement("w:tcBorders")
        tcPr.append(tcBorders)
    for edge, spec in kwargs.items():
        el = OxmlElement(f"w:{edge}")
        for ak, av in spec.items():
            el.set(qn(f"w:{ak}"), str(av))
        tcBorders.append(el)


def build_docx(input_md: Path, out_docx: Path):
    meta, blocks, footnotes = parse_markdown(input_md.read_text(encoding="utf-8"))
    base_dir = input_md.parent

    doc = Document()

    # Enable updateFields in settings.xml
    upd = OxmlElement("w:updateFields")
    upd.set(qn("w:val"), "true")
    doc.settings.element.append(upd)

    def setup_section(sec):
        sec.page_width = Cm(21.0)
        sec.page_height = Cm(29.7)
        sec.top_margin = Cm(2.54)
        sec.bottom_margin = Cm(2.54)
        sec.left_margin = Cm(2.82)
        sec.right_margin = Cm(2.82)

    # Section 1: Cover
    sec1 = doc.sections[0]
    setup_section(sec1)
    sec1.header.is_linked_to_previous = False
    sec1.footer.is_linked_to_previous = False

    p = doc.add_paragraph()
    p.alignment = WD_ALIGN_PARAGRAPH.CENTER
    p.paragraph_format.space_before = Pt(18)
    p.paragraph_format.space_after = Pt(24)
    set_run_font(p.add_run(meta.get("school", "")), "黑体", "Times New Roman", 16, True, (31, 41, 55))

    p = doc.add_paragraph()
    p.alignment = WD_ALIGN_PARAGRAPH.CENTER
    p.paragraph_format.space_before = Pt(12)
    p.paragraph_format.space_after = Pt(32)
    set_run_font(p.add_run("硕 士 学 位 论 文"), "宋体", "Times New Roman", 22, True, (17, 24, 39))

    p = doc.add_paragraph()
    p.alignment = WD_ALIGN_PARAGRAPH.CENTER
    p.paragraph_format.space_before = Pt(10)
    p.paragraph_format.space_after = Pt(9)
    p.paragraph_format.line_spacing = Pt(26)
    set_run_font(p.add_run(meta.get("title", "")), "黑体", "Times New Roman", 18, True, (15, 23, 42))

    if meta.get("subtitle"):
        p = doc.add_paragraph()
        p.alignment = WD_ALIGN_PARAGRAPH.CENTER
        p.paragraph_format.space_after = Pt(60)
        set_run_font(p.add_run(meta["subtitle"]), "仿宋", "Times New Roman", 13, False, (71, 85, 105))

    tbl = doc.add_table(rows=6, cols=2)
    tbl.alignment = WD_TABLE_ALIGNMENT.CENTER
    fields = [
        ("作    者：", meta.get("author", "")),
        ("学    号：", meta.get("student_id", "")),
        ("所在学院：", meta.get("school", "")),
        ("学科专业：", meta.get("major", "")),
        ("指导教师：", meta.get("advisor", "")),
        ("完成日期：", meta.get("date", "")),
    ]
    for ridx, (k, v) in enumerate(fields):
        c0, c1 = tbl.rows[ridx].cells
        c0.width = Cm(3.5); c1.width = Cm(7.6)
        p0 = c0.paragraphs[0]; p0.alignment = WD_ALIGN_PARAGRAPH.RIGHT
        set_run_font(p0.add_run(k), "黑体", "Times New Roman", 14, False)
        p1 = c1.paragraphs[0]; p1.alignment = WD_ALIGN_PARAGRAPH.CENTER
        set_run_font(p1.add_run(v), "宋体", "Times New Roman", 14, False)
        set_cell_borders(c1, bottom={"val": "single", "sz": 6, "space": 0, "color": "334155"})

    # Section 2: Front Matter (Roman)
    sec2 = doc.add_section(WD_SECTION.NEW_PAGE)
    setup_section(sec2)
    sec2.header.is_linked_to_previous = False
    sec2.footer.is_linked_to_previous = False
    set_pg_num_type(sec2, fmt="upperRoman", start=1)
    hp2 = sec2.header.paragraphs[0]
    hp2.alignment = WD_ALIGN_PARAGRAPH.CENTER
    set_run_font(hp2.add_run("摘  要 / 目  录"), "宋体", "Times New Roman", 9, False, (71, 85, 105))
    add_page_number_field(sec2.footer.paragraphs[0])

    # Chinese Abstract
    p = doc.add_paragraph()
    p.alignment = WD_ALIGN_PARAGRAPH.CENTER
    p.paragraph_format.space_after = Pt(12)
    set_run_font(p.add_run("摘  要"), "黑体", "Times New Roman", 16, True)

    p = doc.add_paragraph()
    p.alignment = WD_ALIGN_PARAGRAPH.JUSTIFY
    p.paragraph_format.line_spacing = Pt(20)
    set_first_line_chars(p, 200)
    set_run_font(p.add_run(meta.get("abstract_zh", "")), "宋体", "Times New Roman", 12, False)

    p = doc.add_paragraph()
    p.paragraph_format.space_before = Pt(8)
    p.paragraph_format.line_spacing = Pt(20)
    set_run_font(p.add_run("关键词："), "黑体", "Times New Roman", 12, True)
    set_run_font(p.add_run(meta.get("keywords_zh", "")), "宋体", "Times New Roman", 12, False)

    # English Abstract
    doc.add_page_break()
    p = doc.add_paragraph()
    p.alignment = WD_ALIGN_PARAGRAPH.CENTER
    p.paragraph_format.space_after = Pt(12)
    set_run_font(p.add_run("ABSTRACT"), "黑体", "Times New Roman", 16, True)

    p = doc.add_paragraph()
    p.alignment = WD_ALIGN_PARAGRAPH.JUSTIFY
    p.paragraph_format.line_spacing = Pt(20)
    p.paragraph_format.first_line_indent = Pt(24)
    set_run_font(p.add_run(meta.get("abstract_en", "")), "宋体", "Times New Roman", 12, False)

    p = doc.add_paragraph()
    p.paragraph_format.space_before = Pt(8)
    p.paragraph_format.line_spacing = Pt(20)
    set_run_font(p.add_run("Keywords: "), "黑体", "Times New Roman", 12, True)
    set_run_font(p.add_run(meta.get("keywords_en", "")), "宋体", "Times New Roman", 12, False)

    # TOC page
    doc.add_page_break()
    p = doc.add_paragraph()
    p.alignment = WD_ALIGN_PARAGRAPH.CENTER
    p.paragraph_format.space_after = Pt(12)
    set_run_font(p.add_run("目  录"), "黑体", "Times New Roman", 16, True)

    toc_p = doc.add_paragraph()
    r = toc_p.add_run()
    fc1 = OxmlElement("w:fldChar"); fc1.set(qn("w:fldCharType"), "begin"); fc1.set(qn("w:dirty"), "true")
    r._r.append(fc1)
    it = OxmlElement("w:instrText"); it.set(qn("xml:space"), "preserve"); it.text = ' TOC \\o "1-3" \\h \\z \\u '
    r._r.append(it)
    fc2 = OxmlElement("w:fldChar"); fc2.set(qn("w:fldCharType"), "separate")
    r._r.append(fc2)
    r_tip = toc_p.add_run("（在 Word 中打开时更新域生成目录）")
    set_run_font(r_tip, "宋体", "Times New Roman", 10.5, False, (100, 116, 139))
    fc3 = OxmlElement("w:fldChar"); fc3.set(qn("w:fldCharType"), "end")
    r_tip._r.append(fc3)

    # Section 3: Main Body (Arabic from 1)
    sec3 = doc.add_section(WD_SECTION.NEW_PAGE)
    setup_section(sec3)
    sec3.header.is_linked_to_previous = False
    sec3.footer.is_linked_to_previous = False
    set_pg_num_type(sec3, fmt="decimal", start=1)
    hp3 = sec3.header.paragraphs[0]
    hp3.alignment = WD_ALIGN_PARAGRAPH.CENTER
    set_run_font(hp3.add_run(meta.get("header_text", "")), "宋体", "Times New Roman", 9, False, (71, 85, 105))
    add_page_number_field(sec3.footer.paragraphs[0])

    first_h1 = True
    for blk in blocks:
        kind = blk[0]
        if kind == "h1":
            p = doc.add_heading("", level=1)
            if first_h1:
                first_h1 = False
            else:
                p.paragraph_format.page_break_before = True
            p.alignment = WD_ALIGN_PARAGRAPH.CENTER
            p.paragraph_format.keep_with_next = True
            p.paragraph_format.space_before = Pt(12)
            p.paragraph_format.space_after = Pt(10)
            set_run_font(p.add_run(blk[1]), "黑体", "Times New Roman", 16, True, (0, 0, 0))
        elif kind == "h2":
            p = doc.add_heading("", level=2)
            p.paragraph_format.keep_with_next = True
            p.paragraph_format.space_before = Pt(11)
            p.paragraph_format.space_after = Pt(6)
            set_run_font(p.add_run(blk[1]), "黑体", "Times New Roman", 14, True, (0, 0, 0))
        elif kind == "h3":
            p = doc.add_heading("", level=3)
            p.paragraph_format.keep_with_next = True
            p.paragraph_format.space_before = Pt(8)
            p.paragraph_format.space_after = Pt(4)
            set_run_font(p.add_run(blk[1]), "黑体", "Times New Roman", 12, True, (0, 0, 0))
        elif kind == "p":
            p = doc.add_paragraph()
            p.alignment = WD_ALIGN_PARAGRAPH.JUSTIFY
            p.paragraph_format.line_spacing = Pt(20)
            p.paragraph_format.space_after = Pt(4)
            set_first_line_chars(p, 200)
            add_inline_text(p, blk[1])
        elif kind == "ol":
            p = doc.add_paragraph()
            p.alignment = WD_ALIGN_PARAGRAPH.JUSTIFY
            p.paragraph_format.line_spacing = Pt(20)
            p.paragraph_format.left_indent = Pt(24)
            p.paragraph_format.first_line_indent = Pt(-18)
            set_run_font(p.add_run(blk[1] + " "), "宋体", "Times New Roman", 12, True)
            add_inline_text(p, blk[2])
        elif kind == "math":
            _, raw_m, tag = blk
            p = doc.add_paragraph()
            p.alignment = WD_ALIGN_PARAGRAPH.CENTER
            p.paragraph_format.space_before = Pt(6)
            p.paragraph_format.space_after = Pt(6)
            r = p.add_run(latex_to_readable_unicode(raw_m))
            set_run_font(r, "宋体", "Cambria Math", 11.5, False)
            r.italic = True
            if tag:
                rt = p.add_run(f"    ({tag})")
                set_run_font(rt, "宋体", "Times New Roman", 11, False)
        elif kind == "table":
            _, hdr, rows, cap = blk
            if cap:
                cp = doc.add_paragraph()
                cp.alignment = WD_ALIGN_PARAGRAPH.CENTER
                cp.paragraph_format.keep_with_next = True
                cp.paragraph_format.space_before = Pt(9)
                cp.paragraph_format.space_after = Pt(4)
                set_run_font(cp.add_run(cap), "黑体", "Times New Roman", 10.5, True)
            t = doc.add_table(rows=1 + len(rows), cols=len(hdr))
            t.alignment = WD_TABLE_ALIGNMENT.CENTER
            # Three-line table borders via tblBorders
            tblPr = t._tbl.tblPr
            borders = parse_xml(
                f'<w:tblBorders {nsdecls("w")}>'
                '<w:top w:val="single" w:sz="12" w:space="0" w:color="000000"/>'
                '<w:bottom w:val="single" w:sz="12" w:space="0" w:color="000000"/>'
                '<w:left w:val="none"/><w:right w:val="none"/>'
                '<w:insideH w:val="none"/><w:insideV w:val="none"/>'
                '</w:tblBorders>'
            )
            tblPr.append(borders)
            # Header row
            trPr0 = t.rows[0]._tr.get_or_add_trPr()
            trPr0.append(OxmlElement("w:tblHeader"))
            trPr0.append(OxmlElement("w:cantSplit"))
            for ci, htxt in enumerate(hdr):
                cell = t.rows[0].cells[ci]
                cell.vertical_alignment = WD_ALIGN_VERTICAL.CENTER
                set_cell_borders(cell, bottom={"val": "single", "sz": 6, "space": 0, "color": "000000"})
                cp = cell.paragraphs[0]
                cp.alignment = WD_ALIGN_PARAGRAPH.CENTER
                add_inline_text(cp, htxt, "黑体", "Times New Roman", 10, True)
            for ridx, rvals in enumerate(rows, 1):
                t.rows[ridx]._tr.get_or_add_trPr().append(OxmlElement("w:cantSplit"))
                for ci, val in enumerate(rvals):
                    cell = t.rows[ridx].cells[ci]
                    cell.vertical_alignment = WD_ALIGN_VERTICAL.CENTER
                    cp = cell.paragraphs[0]
                    cp.alignment = WD_ALIGN_PARAGRAPH.LEFT if ci == 0 else WD_ALIGN_PARAGRAPH.CENTER
                    add_inline_text(cp, val, "宋体", "Times New Roman", 10, False)
        elif kind == "figure":
            _, cap, rel = blk
            p = doc.add_paragraph()
            p.alignment = WD_ALIGN_PARAGRAPH.CENTER
            p.paragraph_format.keep_with_next = True
            p.paragraph_format.space_before = Pt(8)
            p.paragraph_format.space_after = Pt(3)
            p.add_run().add_picture(str(base_dir / rel), width=Cm(14.0))
            cp = doc.add_paragraph()
            cp.alignment = WD_ALIGN_PARAGRAPH.CENTER
            cp.paragraph_format.space_after = Pt(9)
            set_run_font(cp.add_run(cap), "宋体", "Times New Roman", 10.5, False)
        elif kind == "code":
            _, _, code_txt = blk
            for cline in code_txt.splitlines():
                p = doc.add_paragraph()
                p.paragraph_format.line_spacing = Pt(14)
                p.paragraph_format.space_before = Pt(0)
                p.paragraph_format.space_after = Pt(0)
                p.paragraph_format.keep_together = True
                pPr = p._p.get_or_add_pPr()
                pPr.append(parse_xml(f'<w:shd {nsdecls("w")} w:val="clear" w:color="auto" w:fill="F8FAFC"/>'))
                set_run_font(p.add_run(cline), "宋体", "Consolas", 9.5, False, (15, 23, 42))
        elif kind == "ref":
            p = doc.add_paragraph()
            p.alignment = WD_ALIGN_PARAGRAPH.JUSTIFY
            p.paragraph_format.line_spacing = Pt(18)
            p.paragraph_format.space_after = Pt(2)
            set_hanging_chars(p, 200)
            set_run_font(p.add_run(blk[1]), "宋体", "Times New Roman", 10.5, False)

    # Append footnotes as endnotes fallback (since python-docx has no native footnotes.xml API)
    if footnotes:
        p = doc.add_heading("", level=2)
        p.paragraph_format.space_before = Pt(12)
        set_run_font(p.add_run("附注（python-docx 无原生脚注 API 回退）"), "黑体", "Times New Roman", 12, True)
        for fid in sorted(footnotes):
            fp = doc.add_paragraph()
            fp.paragraph_format.line_spacing = Pt(16)
            set_run_font(fp.add_run(f"[{fid}] {footnotes[fid]}"), "宋体", "Times New Roman", 9.5, False)

    out_docx.parent.mkdir(parents=True, exist_ok=True)
    doc.save(str(out_docx))


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    b = sub.add_parser("build")
    b.add_argument("input")
    b.add_argument("-o", "--output", required=True)
    ba = sub.add_parser("batch")
    ba.add_argument("input")
    ba.add_argument("-o", "--out-dir", required=True)
    ba.add_argument("-n", "--count", type=int, default=50)
    args = ap.parse_args()

    if args.cmd == "build":
        t0 = time.perf_counter()
        build_docx(Path(args.input), Path(args.output))
        ms = (time.perf_counter() - t0) * 1000.0
        sz = os.path.getsize(args.output)
        print(f"OK | out={args.output} | bytes={sz} | elapsed_ms={ms:.2f}")
    elif args.cmd == "batch":
        t0 = time.perf_counter()
        out_dir = Path(args.out_dir)
        out_dir.mkdir(parents=True, exist_ok=True)
        inp = Path(args.input)
        for i in range(1, args.count + 1):
            build_docx(inp, out_dir / f"doc_{i:03d}.docx")
        total_ms = (time.perf_counter() - t0) * 1000.0
        avg = total_ms / args.count
        tps = args.count / (total_ms / 1000.0)
        print(f"BATCH_OK | count={args.count} | total_ms={total_ms:.2f} | avg_ms={avg:.2f} | throughput={tps:.1f} docs/s")


if __name__ == "__main__":
    main()
