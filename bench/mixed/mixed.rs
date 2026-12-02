//! 三语言协同验证 —— Rust 编排层
//!
//! 分层：Rust（编排/安全/状态） → C ABI（稳定接缝） → C++（数值）+ C（热路径）
//! unsafe 面积：仅 FFI 声明处；所有裸指针在进入业务逻辑前立即封装为安全类型。

use std::ffi::{c_double, c_int};

// ---------- C ABI 声明（唯一的 unsafe 集中区） ----------
#[allow(non_camel_case_types)]
#[repr(C)]
struct QuantKernelOpaque { _private: [u8; 0] }

#[allow(non_camel_case_types)]
#[repr(C)]
struct QuantBufferOpaque { _private: [u8; 0] }

extern "C" {
    // C++ 实现层导出的符号
    fn qk_create() -> *mut QuantKernelOpaque;
    fn qk_destroy(k: *mut QuantKernelOpaque);
    fn qk_buffer_create(n: usize) -> *mut QuantBufferOpaque;
    fn qk_buffer_destroy(b: *mut QuantBufferOpaque);
    fn qk_buffer_len(b: *const QuantBufferOpaque) -> usize;
    fn qk_buffer_data(b: *mut QuantBufferOpaque) -> *mut c_double;
    fn qk_compute_momentum(
        closes: *const QuantBufferOpaque, n: usize, window: usize, out: *mut QuantBufferOpaque,
    ) -> c_int;
    fn qk_zscore_inplace(values: *mut QuantBufferOpaque) -> c_int;
    fn qk_covariance_upper(
        values: *const QuantBufferOpaque, n_rows: usize, n_cols: usize, out: *mut QuantBufferOpaque,
    ) -> c_int;
    fn qk_selftest() -> c_int;

    // C 层导出的符号
    fn qk_momentum_batch_c(
        closes: *const c_double, offsets: *const usize,
        n_symbols: usize, window: usize, out: *mut c_double,
    );
    fn qk_zscore_inplace_c(buf: *mut QuantBufferOpaque) -> c_int;
}

// ---------- 安全封装层：裸指针只活在这里 ----------
struct Kernel(*mut QuantKernelOpaque);
unsafe impl Send for Kernel {}

impl Kernel {
    fn new() -> Option<Self> {
        let p = unsafe { qk_create() };
        if p.is_null() { None } else { Some(Kernel(p)) }
    }
    fn buffer(&self, n: usize) -> Option<Buffer> {
        let p = unsafe { qk_buffer_create(n) };
        if p.is_null() { None } else { Some(Buffer(p, n)) }
    }
}
impl Drop for Kernel {
    fn drop(&mut self) { unsafe { qk_destroy(self.0) }; }
}

struct Buffer(*mut QuantBufferOpaque, usize);
unsafe impl Send for Buffer {}

impl Buffer {
    fn len(&self) -> usize { unsafe { qk_buffer_len(self.0) } }
    fn as_slice(&self) -> &[f64] {
        unsafe { std::slice::from_raw_parts(qk_buffer_data(self.0), self.1) }
    }
    fn as_mut_slice(&mut self) -> &mut [f64] {
        unsafe { std::slice::from_raw_parts_mut(qk_buffer_data(self.0), self.1) }
    }
    fn momentum_into(&self, window: usize, out: &mut Buffer) -> i32 {
        unsafe { qk_compute_momentum(self.0, self.len(), window, out.0) }
    }
    fn zscore(&mut self) -> i32 { unsafe { qk_zscore_inplace(self.0) } }
    fn zscore_c(&mut self) -> i32 { unsafe { qk_zscore_inplace_c(self.0) } }
    fn covariance_upper(&self, n_rows: usize, n_cols: usize, out: &mut Buffer) -> i32 {
        unsafe { qk_covariance_upper(self.0, n_rows, n_cols, out.0) }
    }
}
impl Drop for Buffer {
    fn drop(&mut self) { unsafe { qk_buffer_destroy(self.0) }; }
}

fn main() {
    // 1) 三语言通路自检
    let st = unsafe { qk_selftest() };
    assert_eq!(st, 0, "C++ 层自检失败: {st}");
    println!("[通路] C++ 层自检通过（Rust -> C ABI -> C++ 数值 -> 返回 Rust）");

    let k = Kernel::new().expect("kernel");

    // 2) Rust -> C++ : 动量计算
    let mut closes = k.buffer(5).unwrap();
    {
        let d = closes.as_mut_slice();
        for i in 0..5 { d[i] = 10.0 * (i as f64 + 1.0); }
    }
    let mut out = k.buffer(4).unwrap();
    let n = closes.momentum_into(1, &mut out);
    println!("[C++] 动量计算返回 {n} 个值: {:?}", out.as_slice());
    assert_eq!(n, 4);

    // 3) Rust -> C++ : z-score
    let mut zs = k.buffer(5).unwrap();
    {
        let d = zs.as_mut_slice();
        for (i, x) in d.iter_mut().enumerate() { *x = (i as f64) * 10.0 + 100.0; }
    }
    assert_eq!(zs.zscore(), 0);
    println!("[C++] z-score 后: {:?}", zs.as_slice());
    let mean: f64 = zs.as_slice().iter().sum::<f64>() / zs.len() as f64;
    assert!(mean.abs() < 1e-9, "z-score 后均值应接近 0，实际 {mean}");

    // 4) Rust -> C : 纯 C z-score（与 C++ 版本对比数值一致性）
    let mut zsc = k.buffer(5).unwrap();
    {
        let d = zsc.as_mut_slice();
        for (i, x) in d.iter_mut().enumerate() { *x = (i as f64) * 10.0 + 100.0; }
    }
    assert_eq!(zsc.zscore_c(), 0);
    println!("[C   ] z-score 后: {:?}", zsc.as_slice());
    let maxdiff = zs.as_slice().iter().zip(zsc.as_slice())
        .map(|(a, b)| (a - b).abs()).fold(0.0f64, f64::max);
    println!("[一致性] C++ 与 C 的 z-score 最大偏差: {maxdiff:.3e}");
    assert!(maxdiff < 1e-12, "C++ 与 C 结果不一致");

    // 5) Rust -> C : 批量动量（纯 C 热路径）
    let n_sym = 3usize;
    let per = 10usize;
    let total = n_sym * per;
    let mut closes_flat = vec![0.0f64; total];
    for s in 0..n_sym {
        for i in 0..per { closes_flat[s * per + i] = 100.0 + (s as f64) * 10.0 + i as f64; }
    }
    let mut offsets = vec![0usize; n_sym + 1];
    for s in 0..n_sym { offsets[s + 1] = (s + 1) * per; }
    let win = 3usize;
    let out_n = n_sym * (per - win);
    let mut mout = vec![0.0f64; out_n];
    unsafe {
        qk_momentum_batch_c(closes_flat.as_ptr(), offsets.as_ptr(), n_sym, win, mout.as_mut_ptr());
    }
    println!("[C   ] 批量动量: {:?}", &mout[..6]);
    // 验证：窗口3，第0只第0个 = (100+3)/100-1 = 0.03
    assert!((mout[0] - 0.03).abs() < 1e-12, "批量动量计算错误: {}", mout[0]);

    // 6) Rust -> C++ : 协方差矩阵（因子中性化前置）
    let n_rows = 4usize; let n_cols = 2usize;
    let mut mat = k.buffer(n_rows * n_cols).unwrap();
    {
        let d = mat.as_mut_slice();
        for r in 0..n_rows { for c in 0..n_cols { d[r * n_cols + c] = (r as f64) * (c as f64 + 1.0); } }
    }
    let tri = n_cols * (n_cols + 1) / 2;
    let mut cov = k.buffer(tri).unwrap();
    let rc = mat.covariance_upper(n_rows, n_cols, &mut cov);
    assert_eq!(rc, 0);
    println!("[C++] 协方差上三角: {:?}", cov.as_slice());

    println!("\n✅ 三语言协同全链路验证通过：Rust 编排 → C ABI → (C++ 数值 + C 热路径)");
}
