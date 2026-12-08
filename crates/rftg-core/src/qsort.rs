//! Deterministic replacement for C `qsort`.
//!
//! Several AI comparators in the original C never return 0, so the result
//! of `qsort` depends on the libc algorithm. For reproducibility the parity
//! harness compiles the C reference with this same algorithm (a straight
//! insertion sort, see `crates/rftg-parity/c/rftg_qsort.c`), and the Rust
//! port uses it wherever the C used `qsort`.

/// Sort `v` with a C-style comparator (`> 0` means `a` sorts after `b`).
pub fn qsort<T: Copy>(v: &mut [T], mut cmp: impl FnMut(&T, &T) -> i32) {
    for i in 1..v.len() {
        let cur = v[i];
        let mut j = i;
        while j > 0 && cmp(&v[j - 1], &cur) > 0 {
            v[j] = v[j - 1];
            j -= 1;
        }
        v[j] = cur;
    }
}
