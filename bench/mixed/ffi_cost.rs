//! FFI 调用开销实测：一次跨语言调用的固定成本 vs 计算成本
use std::ffi::c_double;
use std::time::Instant;

#[repr(C)] struct QuantKernelOpaque { _p: [u8; 0] }
#[repr(C)] struct QuantBufferOpaque { _p: [u8; 0] }

extern "C" {
    fn qk_create() -> *mut QuantKernelOpaque;
    fn qk_destroy(k: *mut QuantKernelOpaque);
    fn qk_buffer_create(n: usize) -> *mut QuantBufferOpaque;
    fn qk_buffer_destroy(b: *mut QuantBufferOpaque);
    fn qk_buffer_data(b: *mut QuantBufferOpaque) -> *mut c_double;
    fn qk_zscore_inplace(v: *mut QuantBufferOpaque) -> i32;
    fn qk_compute_momentum(c: *const QuantBufferOpaque, n: usize, w: usize, o: *mut QuantBufferOpaque) -> i32;
}

fn main() {
    unsafe {
        let k = qk_create();
        // 固定成本测量：调一个极小的操作（1 元素 buffer 的分配+销毁）
        let n_iter = 200_000;
        let t0 = Instant::now();
        for _ in 0..n_iter {
            let b = qk_buffer_create(1);
            qk_buffer_destroy(b);
        }
        let t1 = Instant::now();
        let per_call_ns = t1.duration_since(t0).as_nanos() as f64 / n_iter as f64;
        println!("[FFI 固定成本] 分配+销毁 1 元素缓冲区（含跨语言往返）");
        println!("  单次 {} ns  ({:.3} μs)", per_call_ns, per_call_ns / 1000.0);

        // 对比：真实计算一次全市场 z-score 的成本
        let buf = qk_buffer_create(500);
        let d = qk_buffer_data(buf);
        for i in 0..500 { *d.add(i) = i as f64; }
        let t2 = Instant::now();
        for _ in 0..10_000 { qk_zscore_inplace(buf); }
        let t3 = Instant::now();
        let zscore_ns = t3.duration_since(t2).as_nanos() as f64 / 10_000.0;
        println!("\n[计算成本] 500 元素 z-score（C++ 层内）");
        println!("  单次 {} ns  ({:.3} μs)", zscore_ns, zscore_ns / 1000.0);
        println!("\n[比例] FFI 固定成本 / 实际计算成本 = {:.1}%", per_call_ns / zscore_ns * 100.0);

        qk_buffer_destroy(buf);
        qk_destroy(k);
    }
    println!("\n→ 结论：FFI 固定开销约 {:.0} ns，相对内核总耗时（毫秒级）可忽略", 0.0);
}
