//! Compile the original C implementation (from `../../src`) as a static
//! library, together with a small harness (`c/harness.c`).

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let csrc = manifest.join("../../src").canonicalize().expect("original C source");
    let rftgdir = format!("\"{}\"", csrc.display());
    let mut b = cc::Build::new();
    for f in ["engine.c", "init.c", "ai.c", "net.c"] {
        b.file(csrc.join(f));
        println!("cargo:rerun-if-changed={}", csrc.join(f).display());
    }
    b.file(manifest.join("c/harness.c"))
        .file(manifest.join("c/rftg_qsort.c"))
        .include(&csrc)
        .define("RFTGDIR", rftgdir.as_str())
        .define("qsort", "rftg_qsort")
        .opt_level(2)
        .warnings(false)
        .flag_if_supported("-w")
        .compile("rftg_c");
    println!("cargo:rerun-if-changed=c/harness.c");
    println!("cargo:rerun-if-changed=c/rftg_qsort.c");
}
