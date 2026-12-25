# TypoForge

**A fast, single-binary, pure-Rust Chinese academic Word (OOXML `.docx`) typesetting & auditing CLI**, featuring a zero-external-dependency recursive-descent **LaTeX-to-OMML (`<m:oMath>`)** equation compiler.

[中文文档](./README.md) · [Benchmark Spec](./benchmarks/TASK_SPEC.md) · [Sample Thesis](./examples/thesis/benchmark_thesis.md)

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](./LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)
[![OOXML Audit](https://img.shields.io/badge/OOXML%20Audit-100%2F100-brightgreen.svg)](./benchmarks/TASK_SPEC.md)

---

## Highlights

- **30×–35× Faster than `python-docx`**: ~14 ms cold start, ~8 ms inner build, **128.9 docs/sec** batch throughput, **6.28 MB** peak RSS (19× less RAM than Python).
- **Native Word Equations (`<m:oMath>`)**: Compiles inline (`$...$`) and numbered display (`$$ ... \tag{1-1} $$`) LaTeX—including nested fractions, integrals, sums, radicals, accents, stretching delimiters, and 2D matrices (`bmatrix`/`pmatrix`)—directly into editable Microsoft Word OMML XML.
- **Academic Publishing Layout Out of the Box**:
  - Three-section layout (Cover → Roman-numbered Abstracts & TOC → Arabic-numbered Body & References) with zero blank-page artifacts.
  - Strict CJK/Latin font separation (`w:eastAsia` + `w:ascii`/`w:hAnsi`), GB/T 2-char first-line indent (`firstLineChars="200"`), and automatic `lineRule="auto"` protection so tall equations and figures never clip.
  - Academic three-line tables (`tblHeader` + `cantSplit`), aspect-ratio-preserving PNG figures (`keepNext`), non-splitting shaded code blocks, native `word/footnotes.xml`, and hanging-indent GB/T 7714 references.
- **4 ms OOXML Compliance Auditor**: `typoforge audit <file.docx> --json` scores 12 structural OOXML invariants out of 100.

## Benchmark Summary

Evaluated on a realistic 6-chapter thesis ([examples/thesis/benchmark_thesis.md](./examples/thesis/benchmark_thesis.md)) with 66 equations, 6 three-line tables, 4 220-DPI figures, 2 code listings, 4 footnotes, and 15 references:

| Metric | Rust `typoforge` | Python `python-docx` | Delta |
| :--- | :---: | :---: | :---: |
| Cold-start single build (5-run median) | **14.38 ms** | 506.51 ms | **35.2× faster** |
| 50-doc batch throughput | **387.8 ms (128.9 docs/s)** | 11,804.2 ms (4.2 docs/s) | **30.4× faster** |
| Peak Working Set RAM (50× batch) | **6.28 MB** | 119.51 MB | **19.0× less RAM** |
| OOXML 12-point Audit Score | **100 / 100** | 76 / 100 | **+24 pts** |
| Native Word `<m:oMath>` equations | **66** (incl. 4 matrices) | 0 (text fallback) | Editable OMML |
| Native footnotes (`word/footnotes.xml`) | **4 / 4** | 0 (endnote fallback) | Native |

See real Microsoft Word side-by-side renders in [`docs/images/`](./docs/images/).

## Quick Start

```bash
# Build from source
cargo build --release

# Build a .docx from Markdown
./target/release/typoforge build examples/thesis/benchmark_thesis.md -o thesis.docx

# Batch benchmark (50 docs)
./target/release/typoforge batch examples/thesis/benchmark_thesis.md -o ./batch_out -n 50

# Audit any .docx against the 12 OOXML checks
./target/release/typoforge audit thesis.docx --json
```

## License

MIT — see [LICENSE](./LICENSE).
