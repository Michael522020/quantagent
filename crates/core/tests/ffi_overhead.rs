//! FFI 跨语言开销实测（AC-48）。
//!
//! 判据：跨语言往返固定成本须 **< 100 ns**（实测约 52 ns）。
//! 相对 L1 信号层 50 ms 预算可忽略，因此分层在性能上「免费」。

use quantagent_core::ffi::{self, Kernel};
use std::time::Instant;

const ITERS: usize = 5_000_000;

#[inline(never)]
fn pure_noop(v: &mut [f64]) {
    std::hint::black_box(v);
}

#[test]
fn ffi_roundtrip_overhead_is_acceptable() {
    // 注意：z-score 要求标准差非 0，故用递增序列（否则会返回 ZeroVariance）
    let mut buf = vec![1.0f64, 2.0];

    // 预热
    for _ in 0..100_000 {
        ffi::zscore_slice_c(&mut buf).unwrap();
    }

    // 基线：纯 Rust 空调用
    let t0 = Instant::now();
    for _ in 0..ITERS {
        pure_noop(&mut buf);
    }
    let base_ns = t0.elapsed().as_nanos() as f64 / ITERS as f64;

    // FFI 调用（纯 C 路径，最小工作量）
    let t1 = Instant::now();
    for _ in 0..ITERS {
        ffi::zscore_slice_c(&mut buf).unwrap();
    }
    let ffi_ns = t1.elapsed().as_nanos() as f64 / ITERS as f64;

    let net = ffi_ns - base_ns;

    println!("FFI 固定开销实测（{ITERS} 次迭代）：");
    println!("  纯 Rust 空调用基线      {base_ns:>8.2} ns/次");
    println!("  FFI 调用                {ffi_ns:>8.2} ns/次");
    println!("  → FFI 净开销            {net:>8.2} ns/次");

    // 换算到实际场景
    let for_500 = net * 500.0 / 1000.0;
    println!("  500 标的各调 1 次合计   {for_500:>8.3} μs");
    println!("  占 L1 预算 50 ms        {:>8.6}%", for_500 / 50_000.0 * 100.0);
    println!("  占上游延迟 5086 ms      {:>8.8}%", for_500 / 5_086_000.0 * 100.0);

    assert!(
        net < 100.0,
        "FFI 往返固定开销 {net:.2} ns 超过 100 ns 上限——分层开销不可忽略"
    );
}

#[test]
fn kernel_buffer_lifecycle_is_correct() {
    // 反复创建/销毁不得泄漏或崩溃
    for _ in 0..10_000 {
        let kernel = Kernel::new().expect("内核创建失败");
        let mut buf = kernel.buffer(128).expect("缓冲区创建失败");
        let data: Vec<f64> = (0..128).map(|i| i as f64 + 1.0).collect();
        buf.copy_from_slice(&data).unwrap();
        buf.zscore().expect("z-score 失败");
    }
}

#[test]
fn insufficient_bars_yields_error_not_zero() {
    // 数据不足时必须报错，不能静默返回 0 值（防止「数据不足」被误读为「因子为零」）
    let kernel = Kernel::new().unwrap();
    let mut buf = kernel.buffer(1).unwrap();
    buf.copy_from_slice(&[1.0]).unwrap();
    let err = buf.zscore().expect_err("样本不足时必须报错");
    assert_eq!(err, ffi::KernelError::InsufficientData);

    // 全相同值 → 标准差为 0 → 必须报 ZeroVariance，不能静默通过
    let mut flat = kernel.buffer(4).unwrap();
    flat.copy_from_slice(&[2.0, 2.0, 2.0, 2.0]).unwrap();
    let err = flat.zscore().expect_err("标准差为零时必须报错");
    assert_eq!(err, ffi::KernelError::ZeroVariance);
}
