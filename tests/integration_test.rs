use std::fs;
use std::path::Path;

use typoforge::{audit, docx_writer, omml, parser};

#[test]
fn omml_compiles_fractions_integrals_roots_and_matrices() {
    let frac = omml::latex_to_omml_display(r"\text{SOH}_k = \frac{Q_k}{C_{\text{nom}}} \times 100\%", 22);
    assert!(frac.contains("<m:oMath>"));
    assert!(frac.contains("<m:f>"));
    assert!(frac.contains("<m:sSub>"));

    let integral = omml::latex_to_omml_display(r"\int_{t_0}^{t_1} \eta(T) \cdot I(t)\,dt", 22);
    assert!(integral.contains("<m:nary>"));
    assert!(integral.contains("∫"));

    let root = omml::latex_to_omml_display(r"\sqrt{\sum_{i=1}^{N} (x_i - \bar{x})^2}", 22);
    assert!(root.contains("<m:rad>"));
    assert!(root.contains("<m:nary>"));
    assert!(root.contains("<m:acc>"));

    let matrix = omml::latex_to_omml_display(
        r"\begin{bmatrix} a & b \\ c & d \end{bmatrix} \begin{bmatrix} x \\ y \end{bmatrix}",
        22,
    );
    assert!(matrix.contains("<m:m>"));
    assert!(matrix.contains("<m:d>"));
}

#[test]
fn end_to_end_benchmark_thesis_scores_100() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let md_path = manifest_dir.join("examples/thesis/benchmark_thesis.md");
    let src = fs::read_to_string(&md_path).expect("failed to read benchmark thesis markdown");

    let ast = parser::parse_markdown(&src);
    assert!(!ast.meta.title.is_empty());
    assert!(!ast.blocks.is_empty());
    assert_eq!(ast.footnotes.len(), 4);

    let out_path = std::env::temp_dir().join("typoforge_integration_test.docx");
    let base_dir = md_path.parent().unwrap();
    docx_writer::write_docx(&ast, base_dir, &out_path).expect("write_docx failed");

    let report = audit::audit_docx(&out_path).expect("audit_docx failed");
    let _ = fs::remove_file(&out_path);

    assert_eq!(
        report.total_score, 100,
        "Expected 100/100 OOXML audit score, got {} with checks: {:?}",
        report.total_score, report.checks
    );
}
