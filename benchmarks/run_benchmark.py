"""
Reproducible speed & OOXML compliance benchmark:
Rust `typoforge` vs Python `python-docx` baseline on `examples/thesis/benchmark_thesis.md`.

Usage:
    cargo build --release
    python benchmarks/run_benchmark.py
"""
import json
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MD_PATH = ROOT / "examples" / "thesis" / "benchmark_thesis.md"
OUT_DIR = ROOT / "benchmarks" / "out"
PY_BASELINE = ROOT / "benchmarks" / "baseline_python.py"

BIN_NAME = "typoforge.exe" if sys.platform == "win32" else "typoforge"
RUST_BIN = ROOT / "target" / "release" / BIN_NAME


def run_cmd(cmd):
    t0 = time.perf_counter()
    res = subprocess.run(cmd, capture_output=True, text=True, check=True)
    wall_ms = (time.perf_counter() - t0) * 1000.0
    return wall_ms, res.stdout.strip()


def bench_cold(cmd, runs=5):
    times = []
    last_out = ""
    for _ in range(runs):
        ms, out = run_cmd(cmd)
        times.append(round(ms, 2))
        last_out = out
    return {
        "wall_median_ms": round(statistics.median(times), 2),
        "wall_min_ms": min(times),
        "wall_all_ms": times,
        "last_out": last_out,
    }


def main():
    if not RUST_BIN.exists():
        print(f"Release binary not found at {RUST_BIN}. Run `cargo build --release` first.")
        sys.exit(1)

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    rust_docx = OUT_DIR / "thesis_rust.docx"
    py_docx = OUT_DIR / "thesis_python.docx"

    print("1/4 Running cold-start benchmark (5 runs each)...")
    rust_cold = bench_cold([str(RUST_BIN), "build", str(MD_PATH), "-o", str(rust_docx)])
    py_cold = bench_cold([sys.executable, str(PY_BASELINE), "build", str(MD_PATH), "-o", str(py_docx)])

    print("2/4 Running 50-document batch throughput benchmark...")
    rust_batch_ms, rust_batch_out = run_cmd(
        [str(RUST_BIN), "batch", str(MD_PATH), "-o", str(OUT_DIR / "batch_rust"), "-n", "50"]
    )
    py_batch_ms, py_batch_out = run_cmd(
        [sys.executable, str(PY_BASELINE), "batch", str(MD_PATH), "-o", str(OUT_DIR / "batch_py"), "-n", "50"]
    )

    print("3/4 Running OOXML 12-point audit...")
    _, rust_audit_raw = run_cmd([str(RUST_BIN), "audit", str(rust_docx), "--json"])
    _, py_audit_raw = run_cmd([str(RUST_BIN), "audit", str(py_docx), "--json"])
    rust_audit = json.loads(rust_audit_raw)
    py_audit = json.loads(py_audit_raw)

    print("\n4/4 Summary:")
    print(f"  Rust   cold median: {rust_cold['wall_median_ms']} ms | 50x batch: {rust_batch_ms:.1f} ms | Audit: {rust_audit['score']}/100")
    print(f"  Python cold median: {py_cold['wall_median_ms']} ms | 50x batch: {py_batch_ms:.1f} ms | Audit: {py_audit['score']}/100")
    print(f"  Speedup (cold):  {py_cold['wall_median_ms'] / rust_cold['wall_median_ms']:.1f}x")
    print(f"  Speedup (batch): {py_batch_ms / rust_batch_ms:.1f}x")
    print(f"  Rust batch detail:   {rust_batch_out}")
    print(f"  Python batch detail: {py_batch_out}")


if __name__ == "__main__":
    main()
