use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use typoforge::{audit, docx_writer, parser};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn usage() {
    println!("typoforge v{VERSION} - Pure-Rust Chinese Academic Word (OOXML .docx) Typesetting CLI");
    println!();
    println!("Usage:");
    println!("  typoforge build <input.md> [-o <output.docx>]");
    println!("  typoforge batch <input.md> -o <output_dir> -n <count>");
    println!("  typoforge audit <file.docx> [--json]");
    println!("  typoforge --version | -V");
    println!("  typoforge --help | -h");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        usage();
        std::process::exit(1);
    }
    match args[1].as_str() {
        "-h" | "--help" | "help" => {
            usage();
        }
        "-V" | "--version" => {
            println!("typoforge {VERSION}");
        }
        "build" => {
            if args.len() < 3 {
                eprintln!("Error: missing <input.md> for `build`");
                usage();
                std::process::exit(1);
            }
            cmd_build(&args[2..]);
        }
        "batch" => {
            if args.len() < 3 {
                eprintln!("Error: missing <input.md> for `batch`");
                usage();
                std::process::exit(1);
            }
            cmd_batch(&args[2..]);
        }
        "audit" => {
            if args.len() < 3 {
                eprintln!("Error: missing <file.docx> for `audit`");
                usage();
                std::process::exit(1);
            }
            cmd_audit(&args[2..]);
        }
        other => {
            eprintln!("Error: unknown subcommand `{other}`");
            usage();
            std::process::exit(1);
        }
    }
}

fn cmd_build(args: &[String]) {
    let input = PathBuf::from(&args[0]);
    let mut output: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        if (args[i] == "-o" || args[i] == "--output") && i + 1 < args.len() {
            output = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else {
            i += 1;
        }
    }
    let out_path = output.unwrap_or_else(|| input.with_extension("docx"));
    let t0 = Instant::now();
    let src = fs::read_to_string(&input).unwrap_or_else(|e| {
        eprintln!("Read error: {e}");
        std::process::exit(1);
    });
    let ast = parser::parse_markdown(&src);
    let base_dir = input.parent().unwrap_or_else(|| Path::new("."));
    if let Err(e) = docx_writer::write_docx(&ast, base_dir, &out_path) {
        eprintln!("Build error: {e}");
        std::process::exit(1);
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    let size = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    println!(
        "OK | out={} | bytes={} | elapsed_ms={:.2}",
        out_path.display(),
        size,
        ms
    );
}

fn cmd_batch(args: &[String]) {
    let input = PathBuf::from(&args[0]);
    let mut out_dir = PathBuf::from("batch_out");
    let mut count = 50usize;
    let mut i = 1;
    while i < args.len() {
        if (args[i] == "-o" || args[i] == "--out-dir") && i + 1 < args.len() {
            out_dir = PathBuf::from(&args[i + 1]);
            i += 2;
        } else if (args[i] == "-n" || args[i] == "--count") && i + 1 < args.len() {
            count = args[i + 1].parse().unwrap_or(50);
            i += 2;
        } else {
            i += 1;
        }
    }
    if let Err(e) = fs::create_dir_all(&out_dir) {
        eprintln!("Failed to create output directory: {e}");
        std::process::exit(1);
    }
    let t0 = Instant::now();
    let base_dir = input.parent().unwrap_or_else(|| Path::new("."));
    for idx in 1..=count {
        let src = fs::read_to_string(&input).unwrap_or_else(|e| {
            eprintln!("Read error: {e}");
            std::process::exit(1);
        });
        let ast = parser::parse_markdown(&src);
        let out_path = out_dir.join(format!("doc_{idx:03}.docx"));
        if let Err(e) = docx_writer::write_docx(&ast, base_dir, &out_path) {
            eprintln!("Build error on doc {idx}: {e}");
            std::process::exit(1);
        }
    }
    let total_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let per_doc = total_ms / (count as f64);
    let docs_per_sec = (count as f64) / (total_ms / 1000.0);
    println!(
        "BATCH_OK | count={count} | total_ms={total_ms:.2} | avg_ms={per_doc:.2} | throughput={docs_per_sec:.1} docs/s"
    );
}

fn cmd_audit(args: &[String]) {
    let target = PathBuf::from(&args[0]);
    let as_json = args.iter().any(|a| a == "--json");
    let t0 = Instant::now();
    let rep = audit::audit_docx(&target).unwrap_or_else(|e| {
        eprintln!("Audit error: {e}");
        std::process::exit(1);
    });
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    if as_json {
        print!(
            "{{\"score\":{},\"elapsed_ms\":{:.2},\"checks\":[",
            rep.total_score, ms
        );
        for (idx, (name, got, max, detail)) in rep.checks.iter().enumerate() {
            if idx > 0 {
                print!(",");
            }
            print!(
                "{{\"name\":\"{}\",\"score\":{},\"max\":{},\"detail\":\"{}\"}}",
                name.replace('"', "'"),
                got,
                max,
                detail.replace('"', "'")
            );
        }
        println!("]}}");
    } else {
        println!(
            "AUDIT | file={} | score={}/100 | elapsed_ms={:.2}",
            target.display(),
            rep.total_score,
            ms
        );
        for (name, got, max, detail) in &rep.checks {
            println!("  [{got:>2}/{max:<2}] {name} -> {detail}");
        }
    }
}
