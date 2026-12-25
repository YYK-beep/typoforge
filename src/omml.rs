//! Pure-Rust recursive-descent LaTeX -> native Microsoft Word OMML (<m:oMath>) compiler.

pub fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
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

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Cmd(String),
    LBrace,
    RBrace,
    Sup,
    Sub,
    Amp,
    NewLine,
    Char(char),
}

fn tokenize(src: &str) -> Vec<Tok> {
    let mut toks = Vec::new();
    let chars: Vec<char> = src.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    while i < n {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        match c {
            '{' => { toks.push(Tok::LBrace); i += 1; }
            '}' => { toks.push(Tok::RBrace); i += 1; }
            '^' => { toks.push(Tok::Sup); i += 1; }
            '_' => { toks.push(Tok::Sub); i += 1; }
            '&' => { toks.push(Tok::Amp); i += 1; }
            '\\' => {
                i += 1;
                if i >= n { break; }
                let nxt = chars[i];
                if nxt == '\\' {
                    toks.push(Tok::NewLine);
                    i += 1;
                } else if nxt.is_ascii_alphabetic() {
                    let start = i;
                    while i < n && chars[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let cmd: String = chars[start..i].iter().collect();
                    toks.push(Tok::Cmd(cmd));
                } else {
                    toks.push(Tok::Cmd(nxt.to_string()));
                    i += 1;
                }
            }
            _ => {
                toks.push(Tok::Char(c));
                i += 1;
            }
        }
    }
    toks
}

#[derive(Debug, Clone)]
enum Node {
    Seq(Vec<Node>),
    Run { text: String, upright: bool, bold: bool },
    Frac { num: Box<Node>, den: Box<Node> },
    Sqrt { deg: Option<Box<Node>>, body: Box<Node> },
    Sub { base: Box<Node>, sub: Box<Node> },
    Sup { base: Box<Node>, sup: Box<Node> },
    SubSup { base: Box<Node>, sub: Box<Node>, sup: Box<Node> },
    Nary { op: String, lim_und_ovr: bool, sub: Option<Box<Node>>, sup: Option<Box<Node>>, body: Box<Node> },
    Delim { beg: String, end: String, body: Box<Node> },
    Accent { chr: String, body: Box<Node> },
    Matrix { rows: Vec<Vec<Node>> },
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        if self.pos < self.toks.len() {
            let t = self.toks[self.pos].clone();
            self.pos += 1;
            Some(t)
        } else {
            None
        }
    }

    fn parse_seq_until(&mut self, stop_on_rbrace: bool, stop_on_right: bool, stop_on_matrix_sep: bool) -> Node {
        let mut items = Vec::new();
        while let Some(t) = self.peek().cloned() {
            if stop_on_rbrace && t == Tok::RBrace {
                self.next();
                break;
            }
            if stop_on_right && matches!(&t, Tok::Cmd(c) if c == "right") {
                break;
            }
            if stop_on_matrix_sep {
                if t == Tok::Amp || t == Tok::NewLine {
                    break;
                }
                if matches!(&t, Tok::Cmd(c) if c == "end") {
                    break;
                }
            }
            if let Some(node) = self.parse_item(stop_on_right, stop_on_matrix_sep) {
                items.push(node);
            }
        }
        if items.len() == 1 {
            items.pop().unwrap()
        } else {
            Node::Seq(items)
        }
    }

    fn parse_item(&mut self, stop_on_right: bool, stop_on_matrix_sep: bool) -> Option<Node> {
        // Handle n-ary operators (\sum, \int, \prod) with their limits and operand
        if let Some(Tok::Cmd(cmd)) = self.peek().cloned() {
            if cmd == "sum" || cmd == "int" || cmd == "prod" {
                self.next();
                let (op, lim_und_ovr) = match cmd.as_str() {
                    "sum" => ("∑".to_string(), true),
                    "prod" => ("∏".to_string(), true),
                    _ => ("∫".to_string(), false),
                };
                let (sub, sup) = self.parse_optional_scripts();
                // Consume the following operand expression up to binary +/-/= or terminator
                let mut body_items = Vec::new();
                while let Some(t) = self.peek().cloned() {
                    if t == Tok::RBrace || t == Tok::Amp || t == Tok::NewLine {
                        break;
                    }
                    if stop_on_right && matches!(&t, Tok::Cmd(c) if c == "right") {
                        break;
                    }
                    if stop_on_matrix_sep && matches!(&t, Tok::Cmd(c) if c == "end") {
                        break;
                    }
                    if !body_items.is_empty() && matches!(t, Tok::Char('+') | Tok::Char('-') | Tok::Char('=') | Tok::Char(',')) {
                        break;
                    }
                    if !body_items.is_empty() && matches!(&t, Tok::Cmd(c) if matches!(c.as_str(), "quad" | "qquad" | "approx" | "leq" | "geq")) {
                        break;
                    }
                    if let Some(subnode) = self.parse_atom_with_scripts() {
                        body_items.push(subnode);
                    } else {
                        break;
                    }
                }
                let body = if body_items.is_empty() {
                    Node::Run { text: " ".into(), upright: false, bold: false }
                } else if body_items.len() == 1 {
                    body_items.pop().unwrap()
                } else {
                    Node::Seq(body_items)
                };
                return Some(Node::Nary { op, lim_und_ovr, sub, sup, body: Box::new(body) });
            }
        }
        self.parse_atom_with_scripts()
    }

    fn parse_optional_scripts(&mut self) -> (Option<Box<Node>>, Option<Box<Node>>) {
        let mut sub: Option<Box<Node>> = None;
        let mut sup: Option<Box<Node>> = None;
        loop {
            match self.peek() {
                Some(Tok::Sub) => {
                    self.next();
                    let arg = self.parse_required_arg();
                    sub = Some(Box::new(arg));
                }
                Some(Tok::Sup) => {
                    self.next();
                    let arg = self.parse_required_arg();
                    sup = Some(Box::new(arg));
                }
                _ => break,
            }
        }
        (sub, sup)
    }

    fn parse_atom_with_scripts(&mut self) -> Option<Node> {
        let base = self.parse_atom()?;
        let (sub, sup) = self.parse_optional_scripts();
        match (sub, sup) {
            (Some(s), Some(p)) => Some(Node::SubSup { base: Box::new(base), sub: s, sup: p }),
            (Some(s), None) => Some(Node::Sub { base: Box::new(base), sub: s }),
            (None, Some(p)) => Some(Node::Sup { base: Box::new(base), sup: p }),
            (None, None) => Some(base),
        }
    }

    fn parse_required_arg(&mut self) -> Node {
        match self.peek() {
            Some(Tok::LBrace) => {
                self.next();
                self.parse_seq_until(true, false, false)
            }
            _ => self.parse_atom().unwrap_or(Node::Run { text: String::new(), upright: false, bold: false }),
        }
    }

    fn parse_text_group_raw(&mut self) -> String {
        if self.peek() == Some(&Tok::LBrace) {
            self.next();
            let mut s = String::new();
            let mut depth = 1usize;
            while let Some(t) = self.next() {
                match t {
                    Tok::LBrace => depth += 1,
                    Tok::RBrace => {
                        depth -= 1;
                        if depth == 0 { break; }
                    }
                    Tok::Char(c) => s.push(c),
                    Tok::Sub => s.push('_'),
                    Tok::Sup => s.push('^'),
                    Tok::Cmd(c) => s.push_str(cmd_to_symbol(&c).unwrap_or(&c)),
                    _ => {}
                }
            }
            s
        } else if let Some(Tok::Char(c)) = self.next() {
            c.to_string()
        } else {
            String::new()
        }
    }

    fn parse_delim_char(&mut self) -> String {
        match self.next() {
            Some(Tok::Char('.')) => String::new(),
            Some(Tok::Char(c)) => c.to_string(),
            Some(Tok::Cmd(c)) => match c.as_str() {
                "|" => "‖".to_string(),
                "{" => "{".to_string(),
                "}" => "}".to_string(),
                "lfloor" => "⌊".to_string(),
                "rfloor" => "⌋".to_string(),
                "lceil" => "⌈".to_string(),
                "rceil" => "⌉".to_string(),
                "langle" => "⟨".to_string(),
                "rangle" => "⟩".to_string(),
                _ => cmd_to_symbol(&c).unwrap_or("").to_string(),
            },
            _ => String::new(),
        }
    }

    fn parse_atom(&mut self) -> Option<Node> {
        let tok = self.next()?;
        match tok {
            Tok::LBrace => Some(self.parse_seq_until(true, false, false)),
            Tok::RBrace => None,
            Tok::Char(c) => {
                // Coalesce consecutive digits or plain punctuation for clean XML runs
                let s = match c {
                    '-' => "−".to_string(), // proper minus sign
                    _ => c.to_string(),
                };
                Some(Node::Run { text: s, upright: false, bold: false })
            }
            Tok::Cmd(cmd) => match cmd.as_str() {
                "frac" | "dfrac" | "tfrac" => {
                    let num = self.parse_required_arg();
                    let den = self.parse_required_arg();
                    Some(Node::Frac { num: Box::new(num), den: Box::new(den) })
                }
                "sqrt" => {
                    let deg = if self.peek() == Some(&Tok::Char('[')) {
                        self.next();
                        let mut d_items = Vec::new();
                        while let Some(t) = self.peek() {
                            if *t == Tok::Char(']') { self.next(); break; }
                            if let Some(nd) = self.parse_atom_with_scripts() {
                                d_items.push(nd);
                            } else { break; }
                        }
                        Some(Box::new(Node::Seq(d_items)))
                    } else {
                        None
                    };
                    let body = self.parse_required_arg();
                    Some(Node::Sqrt { deg, body: Box::new(body) })
                }
                "left" => {
                    let beg = self.parse_delim_char();
                    let body = self.parse_seq_until(false, true, false);
                    let mut end = String::new();
                    if matches!(self.peek(), Some(Tok::Cmd(c)) if c == "right") {
                        self.next();
                        end = self.parse_delim_char();
                    }
                    Some(Node::Delim { beg, end, body: Box::new(body) })
                }
                "bigg" | "Big" | "big" | "Bigg" => {
                    let sym = self.parse_delim_char();
                    Some(Node::Run { text: sym, upright: true, bold: false })
                }
                "begin" => {
                    let env = self.parse_text_group_raw();
                    if env.contains("matrix") {
                        let mut rows = Vec::new();
                        let mut cur_row = Vec::new();
                        loop {
                            let cell = self.parse_seq_until(false, false, true);
                            cur_row.push(cell);
                            match self.peek().cloned() {
                                Some(Tok::Amp) => { self.next(); }
                                Some(Tok::NewLine) => {
                                    self.next();
                                    rows.push(cur_row);
                                    cur_row = Vec::new();
                                }
                                Some(Tok::Cmd(c)) if c == "end" => {
                                    self.next();
                                    let _ = self.parse_text_group_raw();
                                    rows.push(cur_row);
                                    break;
                                }
                                _ => {
                                    rows.push(cur_row);
                                    break;
                                }
                            }
                        }
                        let (beg, end) = match env.as_str() {
                            "pmatrix" => ("(", ")"),
                            "vmatrix" => ("|", "|"),
                            "Bmatrix" => ("{", "}"),
                            _ => ("[", "]"),
                        };
                        Some(Node::Delim {
                            beg: beg.into(),
                            end: end.into(),
                            body: Box::new(Node::Matrix { rows }),
                        })
                    } else {
                        Some(Node::Run { text: String::new(), upright: false, bold: false })
                    }
                }
                "text" | "mathrm" | "operatorname" => {
                    let txt = self.parse_text_group_raw();
                    Some(Node::Run { text: txt, upright: true, bold: false })
                }
                "mathbf" | "boldsymbol" => {
                    let txt = self.parse_text_group_raw();
                    Some(Node::Run { text: txt, upright: true, bold: true })
                }
                "mathcal" => {
                    let txt = self.parse_text_group_raw();
                    let mapped: String = txt.chars().map(to_mathcal).collect();
                    Some(Node::Run { text: mapped, upright: false, bold: false })
                }
                "mathbb" => {
                    let txt = self.parse_text_group_raw();
                    let mapped: String = txt.chars().map(to_mathbb).collect();
                    Some(Node::Run { text: mapped, upright: true, bold: false })
                }
                "hat" | "widehat" => {
                    let body = self.parse_required_arg();
                    Some(Node::Accent { chr: "\u{0302}".into(), body: Box::new(body) })
                }
                "bar" | "overline" => {
                    let body = self.parse_required_arg();
                    Some(Node::Accent { chr: "\u{0304}".into(), body: Box::new(body) })
                }
                "tilde" | "widetilde" => {
                    let body = self.parse_required_arg();
                    Some(Node::Accent { chr: "\u{0303}".into(), body: Box::new(body) })
                }
                "vec" => {
                    let body = self.parse_required_arg();
                    Some(Node::Accent { chr: "\u{20D7}".into(), body: Box::new(body) })
                }
                "dot" => {
                    let body = self.parse_required_arg();
                    Some(Node::Accent { chr: "\u{0307}".into(), body: Box::new(body) })
                }
                "softmax" | "max" | "min" | "log" | "ln" | "exp" | "sin" | "cos" | "tan" | "arg" | "clip" | "round" => {
                    Some(Node::Run { text: cmd, upright: true, bold: false })
                }
                _ => {
                    if let Some(sym) = cmd_to_symbol(&cmd) {
                        let upright = matches!(cmd.as_str(), "%" | "," | ";" | "quad" | "qquad" | " ");
                        Some(Node::Run { text: sym.to_string(), upright, bold: false })
                    } else {
                        Some(Node::Run { text: cmd, upright: true, bold: false })
                    }
                }
            },
            _ => None,
        }
    }
}

fn to_mathcal(c: char) -> char {
    match c {
        'L' => 'ℒ', 'M' => 'ℳ', 'S' => '𝒮', 'D' => '𝒟', 'X' => '𝒳', 'F' => 'ℱ',
        'N' => '𝒩', 'O' => '𝒪', 'P' => '𝒫', 'R' => 'ℛ', 'T' => '𝒯', 'Z' => '𝒵',
        _ => c,
    }
}

fn to_mathbb(c: char) -> char {
    match c {
        'R' => 'ℝ', 'N' => 'ℕ', 'Z' => 'ℤ', 'Q' => 'ℚ', 'C' => 'ℂ', 'E' => '𝔼', 'P' => 'ℙ',
        _ => c,
    }
}

fn cmd_to_symbol(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "alpha" => "α", "beta" => "β", "gamma" => "γ", "delta" => "δ",
        "epsilon" => "ϵ", "varepsilon" => "ε", "zeta" => "ζ", "eta" => "η",
        "theta" => "θ", "vartheta" => "ϑ", "iota" => "ι", "kappa" => "κ",
        "lambda" => "λ", "mu" => "μ", "nu" => "ν", "xi" => "ξ",
        "pi" => "π", "rho" => "ρ", "sigma" => "σ", "tau" => "τ",
        "upsilon" => "υ", "phi" => "ϕ", "varphi" => "φ", "chi" => "χ",
        "psi" => "ψ", "omega" => "ω",
        "Gamma" => "Γ", "Delta" => "Δ", "Theta" => "Θ", "Lambda" => "Λ",
        "Xi" => "Ξ", "Pi" => "Π", "Sigma" => "Σ", "Phi" => "Φ", "Psi" => "Ψ", "Omega" => "Ω",
        "times" => "×", "cdot" => "·", "cdots" => "⋯", "ldots" => "…", "dots" => "…",
        "pm" => "±", "mp" => "∓", "div" => "÷", "approx" => "≈", "neq" => "≠", "ne" => "≠",
        "leq" => "≤", "le" => "≤", "geq" => "≥", "ge" => "≥", "equiv" => "≡", "sim" => "∼",
        "in" => "∈", "notin" => "∉", "subset" => "⊂", "subseteq" => "⊆", "cup" => "∪", "cap" => "∩",
        "to" | "rightarrow" => "→", "leftarrow" => "←", "Rightarrow" => "⇒", "iff" => "⇔",
        "partial" => "∂", "nabla" => "∇", "infty" => "∞", "forall" => "∀", "exists" => "∃",
        "top" => "⊤", "perp" => "⊥", "circ" => "∘", "star" => "⋆", "degree" => "°",
        "lfloor" => "⌊", "rfloor" => "⌋", "lceil" => "⌈", "rceil" => "⌉",
        "|" => "‖", "{" => "{", "}" => "}", "%" => "%",
        "," => "\u{2009}", ";" => "\u{2005}", " " => " ", "quad" => "\u{2003}", "qquad" => "\u{2003}\u{2003}",
        _ => return None,
    })
}

fn emit_node(node: &Node, out: &mut String, font_sz_half_pt: u32) {
    match node {
        Node::Seq(items) => {
            for item in items {
                emit_node(item, out, font_sz_half_pt);
            }
        }
        Node::Run { text, upright, bold } => {
            if text.is_empty() { return; }
            out.push_str("<m:r>");
            if *upright || *bold {
                out.push_str("<m:rPr>");
                if *upright && !*bold {
                    out.push_str("<m:nor/>");
                } else if *bold {
                    out.push_str("<m:sty m:val=\"b\"/>");
                }
                out.push_str("</m:rPr>");
            }
            out.push_str(&format!(
                "<w:rPr><w:rFonts w:ascii=\"Cambria Math\" w:hAnsi=\"Cambria Math\"/><w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/></w:rPr>",
                font_sz_half_pt
            ));
            out.push_str("<m:t xml:space=\"preserve\">");
            out.push_str(&xml_escape(text));
            out.push_str("</m:t></m:r>");
        }
        Node::Frac { num, den } => {
            out.push_str("<m:f><m:fPr><m:type m:val=\"bar\"/></m:fPr><m:num>");
            emit_node(num, out, font_sz_half_pt);
            out.push_str("</m:num><m:den>");
            emit_node(den, out, font_sz_half_pt);
            out.push_str("</m:den></m:f>");
        }
        Node::Sqrt { deg, body } => {
            out.push_str("<m:rad>");
            if deg.is_none() {
                out.push_str("<m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/>");
            } else {
                out.push_str("<m:radPr><m:degHide m:val=\"0\"/></m:radPr><m:deg>");
                if let Some(d) = deg {
                    emit_node(d, out, font_sz_half_pt);
                }
                out.push_str("</m:deg>");
            }
            out.push_str("<m:e>");
            emit_node(body, out, font_sz_half_pt);
            out.push_str("</m:e></m:rad>");
        }
        Node::Sub { base, sub } => {
            out.push_str("<m:sSub><m:e>");
            emit_node(base, out, font_sz_half_pt);
            out.push_str("</m:e><m:sub>");
            emit_node(sub, out, font_sz_half_pt);
            out.push_str("</m:sub></m:sSub>");
        }
        Node::Sup { base, sup } => {
            out.push_str("<m:sSup><m:e>");
            emit_node(base, out, font_sz_half_pt);
            out.push_str("</m:e><m:sup>");
            emit_node(sup, out, font_sz_half_pt);
            out.push_str("</m:sup></m:sSup>");
        }
        Node::SubSup { base, sub, sup } => {
            out.push_str("<m:sSubSup><m:e>");
            emit_node(base, out, font_sz_half_pt);
            out.push_str("</m:e><m:sub>");
            emit_node(sub, out, font_sz_half_pt);
            out.push_str("</m:sub><m:sup>");
            emit_node(sup, out, font_sz_half_pt);
            out.push_str("</m:sup></m:sSubSup>");
        }
        Node::Nary { op, lim_und_ovr, sub, sup, body } => {
            out.push_str("<m:nary><m:naryPr>");
            out.push_str(&format!("<m:chr m:val=\"{}\"/>", xml_escape(op)));
            out.push_str(&format!("<m:limLoc m:val=\"{}\"/>", if *lim_und_ovr { "undOvr" } else { "subSup" }));
            if sub.is_none() { out.push_str("<m:subHide m:val=\"1\"/>"); }
            if sup.is_none() { out.push_str("<m:supHide m:val=\"1\"/>"); }
            out.push_str("</m:naryPr><m:sub>");
            if let Some(s) = sub { emit_node(s, out, font_sz_half_pt); }
            out.push_str("</m:sub><m:sup>");
            if let Some(p) = sup { emit_node(p, out, font_sz_half_pt); }
            out.push_str("</m:sup><m:e>");
            emit_node(body, out, font_sz_half_pt);
            out.push_str("</m:e></m:nary>");
        }
        Node::Delim { beg, end, body } => {
            out.push_str("<m:d><m:dPr>");
            out.push_str(&format!("<m:begChr m:val=\"{}\"/>", xml_escape(beg)));
            out.push_str(&format!("<m:endChr m:val=\"{}\"/>", xml_escape(end)));
            out.push_str("</m:dPr><m:e>");
            emit_node(body, out, font_sz_half_pt);
            out.push_str("</m:e></m:d>");
        }
        Node::Accent { chr, body } => {
            out.push_str(&format!("<m:acc><m:accPr><m:chr m:val=\"{}\"/></m:accPr><m:e>", xml_escape(chr)));
            emit_node(body, out, font_sz_half_pt);
            out.push_str("</m:e></m:acc>");
        }
        Node::Matrix { rows } => {
            let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
            out.push_str("<m:m><m:mPr><m:mcs><m:mc><m:mcPr>");
            out.push_str(&format!("<m:count m:val=\"{}\"/><m:mcJc m:val=\"center\"/>", cols));
            out.push_str("</m:mcPr></m:mc></m:mcs></m:mPr>");
            for row in rows {
                out.push_str("<m:mr>");
                for cell in row {
                    out.push_str("<m:e>");
                    emit_node(cell, out, font_sz_half_pt);
                    out.push_str("</m:e>");
                }
                out.push_str("</m:mr>");
            }
            out.push_str("</m:m>");
        }
    }
}

pub fn latex_to_omml_inline(latex: &str, font_sz_half_pt: u32) -> String {
    let toks = tokenize(latex);
    let mut parser = Parser { toks, pos: 0 };
    let ast = parser.parse_seq_until(false, false, false);
    let mut out = String::with_capacity(latex.len() * 6 + 64);
    out.push_str("<m:oMath>");
    emit_node(&ast, &mut out, font_sz_half_pt);
    out.push_str("</m:oMath>");
    out
}

pub fn latex_to_omml_display(latex: &str, font_sz_half_pt: u32) -> String {
    let mut out = String::with_capacity(latex.len() * 6 + 128);
    out.push_str("<m:oMathPara>");
    out.push_str(&latex_to_omml_inline(latex, font_sz_half_pt));
    out.push_str("</m:oMathPara>");
    out
}
