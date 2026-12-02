//! FFI 固定开销精确测量
//! 方法：单次操作的工作量趋近于 0，测的是「跨语言往返」本身的成本。
//! 用纳秒计时，迭代足够多次取统计量。
use std::ffi::c_double;
use std::time::Instant;

extern "C" {
    fn bk_zscore(v: *mut c_double, n: usize);
}

#[inline(never)]
fn pure_noop(v: &mut [f64]) { std::hint::black_box(v); }

fn main() {
    const ITERS: usize = 5_000_000;
    let mut buf = vec![1.0f64; 2];

    // 预热
    for _ in 0..100_000 { unsafe { bk_zscore(buf.as_mut_ptr(), 2); } }

    // 纯 Rust 空调用基线
    let t0 = Instant::now();
    for _ in 0..ITERS { pure_noop(&mut buf); }
    let base_ns = t0.elapsed().as_nanos() as f64 / ITERS as f64;

    // FFI 调用
    let t1 = Instant::now();
    for _ in 0..ITERS { unsafe { bk_zscore(buf.as_mut_ptr(), 2); } }
    let ffi_ns = t1.elapsed().as_nanos() as f64 / ITERS as f64;

    // 纯 Rust 实际计算（2 元素 z-score）作为对照
    let t2 = Instant::now();
    for _ in 0..ITERS {
        let v = &mut buf;
        let n = v.len();
        let mut mean = 0.0; for x in v.iter() { mean += *x; }
        mean /= n as f64;
        let mut var = 0.0; for x in v.iter() { let d = *x - mean; var += d * d; }
        var /= (n - 1) as f64;
        let sd = var.sqrt();
        if sd != 0.0 { let inv = 1.0 / sd; for x in v.iter_mut() { *x = (*x - mean) * inv; } }
    }
    let pure_ns = t2.elapsed().as_nanos() as f64 / ITERS as f64;

    println!("FFI 固定开销精确测量（{} 次迭代）", ITERS);
    println!("  纯 Rust 空调用基线     {:>8.2} ns/次", base_ns);
    println!("  FFI 调用（2 元素 z-score）{:>8.2} ns/次", ffi_ns);
    println!("  纯 Rust 2 元素 z-score  {:>8.2} ns/次", pure_ns);
    println!("  → FFI 净开销 ≈ {:.2} ns/次", ffi_ns - pure_ns);
    println!();
    println!("换算到实际场景：");
    println!("  500 标的各调 1 次 FFI = {:.3} μs", (ffi_ns - pure_ns) * 500.0 / 1000.0);
    println!("  相对 L1 信号层预算 50 ms = {:.6}%", (ffi_ns - pure_ns) * 500.0 / 50_000_000.0 * 100.0);
    println!("  相对上游数据延迟 5086 ms = {:.8}%", (ffi_ns - pure_ns) * 500.0 / 5_086_000_000.0 * 100.0);
}
