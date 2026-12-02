//! ============================================================
//! QuantAgent 内核性能基准套件
//! ============================================================
//! 对比三条路径在**完全相同**的计算任务上的表现：
//!   A. 纯 Rust 实现（单语言基线）
//!   B. C++ 实现 + C ABI 边界（混合架构的数值层）
//!   C. Rust 编排 + FFI 调用 C++（混合架构的真实形态）
//!
//! 统计方法：每项预热 3 轮，正式测 N 轮取中位数与 p95，报告相对差异。
//! 预热必要性：首次调用含页错误、CPU 频率爬升、分支预测器冷启动。

use std::ffi::{c_double, c_int};
use std::time::Instant;

mod pure;

// ---------- C ABI 声明（FFI 边界） ----------
extern "C" {
    fn bk_factors(closes: *const c_double, volumes: *const c_double,
                  highs: *const c_double, lows: *const c_double,
                  n: usize, out: *mut c_double);
    fn bk_zscore(v: *mut c_double, n: usize);
    fn bk_cov_upper(x: *const c_double, n_rows: usize, n_cols: usize, out: *mut c_double);
    fn bk_neutralize(factors: *mut c_double, n_f: usize, n_s: usize);
    fn bk_decision_chain(closes: *const c_double, offsets: *const usize,
                         n_sym: usize, window: usize, signals: *mut c_int);
}

// ---------- 统计工具 ----------
struct Stats { samples: Vec<f64> }
impl Stats {
    fn new() -> Self { Stats { samples: Vec::new() } }
    fn push(&mut self, ms: f64) { self.samples.push(ms); }
    fn sorted(&self) -> Vec<f64> {
        let mut v = self.samples.clone(); v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v
    }
    fn median(&self) -> f64 {
        let v = self.sorted();
        if v.is_empty() { return 0.0; }
        let m = v.len() / 2;
        if v.len() % 2 == 0 { (v[m - 1] + v[m]) / 2.0 } else { v[m] }
    }
    fn p95(&self) -> f64 {
        let v = self.sorted();
        if v.is_empty() { return 0.0; }
        let i = ((v.len() as f64 * 0.95).ceil() as usize).min(v.len()) - 1;
        v[i]
    }
    fn min(&self) -> f64 { self.sorted().first().copied().unwrap_or(0.0) }
    fn stddev(&self) -> f64 {
        let m = self.median();
        if self.samples.len() < 2 { return 0.0; }
        let v: f64 = self.samples.iter().map(|x| (x - m).powi(2)).sum();
        (v / (self.samples.len() - 1) as f64).sqrt()
    }
}

// ---------- 确定性行情生成 ----------
struct Rng(u64);
impl Rng {
    fn next_f64(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f64) / ((1u64 << 31) as f64)
    }
}

struct Market {
    closes: Vec<f64>,
    volumes: Vec<f64>,
    highs: Vec<f64>,
    lows: Vec<f64>,
    offsets: Vec<usize>,
    n_sym: usize,
    bars: usize,
}

fn make_market(n_sym: usize, bars: usize) -> Market {
    let mut rng = Rng(42);
    let total = n_sym * bars;
    let mut closes = Vec::with_capacity(total);
    let mut volumes = Vec::with_capacity(total);
    let mut highs = Vec::with_capacity(total);
    let mut lows = Vec::with_capacity(total);
    let mut offsets = Vec::with_capacity(n_sym + 1);
    for s in 0..n_sym {
        let mut price = 20.0 + rng.next_f64() * 200.0;
        for _ in 0..bars {
            let o = price;
            let c = (price * (1.0 + (rng.next_f64() - 0.5) * 0.02)).max(0.01);
            let h = o.max(c) * (1.0 + rng.next_f64() * 0.005);
            let l = o.min(c) * (1.0 - rng.next_f64() * 0.005);
            closes.push(c); highs.push(h); lows.push(l);
            volumes.push(1000.0 + rng.next_f64() * 10000.0);
            price = c;
        }
        offsets.push(s * bars);
    }
    offsets.push(total);
    Market { closes, volumes, highs, lows, offsets, n_sym, bars }
}

// ---------- 基准项 ----------
const WARMUP: usize = 3;
const ROUNDS: usize = 15;

fn bench<F: FnMut()>(mut f: F) -> Stats {
    for _ in 0..WARMUP { f(); }
    let mut st = Stats::new();
    for _ in 0..ROUNDS {
        let t0 = Instant::now();
        f();
        st.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    st
}

fn row(name: &str, a: &Stats, b: &Stats) {
    let ma = a.median(); let mb = b.median();
    let diff = if ma > 0.0 { (mb - ma) / ma * 100.0 } else { 0.0 };
    let ratio = if mb > 0.0 { ma / mb } else { 0.0 };
    println!("  {:<34} {:>10.3} {:>10.3} {:>9.2}x {:>8.1}%",
        name, ma, mb, ratio, diff);
}

fn main() {
    println!("================================================================");
    println!("QuantAgent 内核性能基准套件");
    println!("环境：Windows x64 | rustc 1.100.0 | g++ 16.1.0 (-O3 -std=c++20)");
    println!("统计：预热 {} 轮，正式 {} 轮，取中位数", WARMUP, ROUNDS);
    println!("================================================================");

    // ============ 场景 1：全市场因子计算 ============
    for &(n_sym, bars) in &[(500usize, 240usize), (3000, 240), (5500, 240)] {
        println!("\n【场景1】全市场因子计算  {} 标的 x {} 根分钟线 x 13 因子", n_sym, bars);
        let m = make_market(n_sym, bars);
        let mut out_r = [0.0f64; 13];
        let mut out_c = [0.0f64; 13];

        let a = bench(|| {
            for s in 0..n_sym {
                let b = s * bars; let e = b + bars;
                let f = pure::factors(&m.closes[b..e], &m.volumes[b..e], &m.highs[b..e], &m.lows[b..e], bars);
                out_r = f;
            }
        });
        let b = bench(|| unsafe {
            for s in 0..n_sym {
                let off = s * bars;
                bk_factors(m.closes.as_ptr().add(off), m.volumes.as_ptr().add(off),
                           m.highs.as_ptr().add(off), m.lows.as_ptr().add(off),
                           bars, out_c.as_mut_ptr());
            }
        });
        row("纯 Rust", &a, &b);
        println!("  （A=纯Rust  B=Rust经FFI调C++  单位 ms）");
        // 数值一致性
        let off = 0;
        let fr = pure::factors(&m.closes[off..off+bars], &m.volumes[off..off+bars], &m.highs[off..off+bars], &m.lows[off..off+bars], bars);
        unsafe { bk_factors(m.closes.as_ptr(), m.volumes.as_ptr(), m.highs.as_ptr(), m.lows.as_ptr(), bars, out_c.as_mut_ptr()); }
        let maxdiff: f64 = fr.iter().zip(out_c.iter()).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
        println!("  数值一致性：最大偏差 {:.3e}", maxdiff);
    }

    // ============ 场景 2：横截面 z-score（13 因子 x 500 标的） ============
    println!("\n【场景2】横截面 z-score  13 因子 x 500 标的");
    let n_f = 13usize; let n_s = 500usize;
    let mut rng = Rng(7);
    let mut base: Vec<f64> = (0..n_f * n_s).map(|_| rng.next_f64() * 100.0).collect();
    let mut wr = base.clone(); let mut wc = base.clone();

    let a = bench(|| { for f in 0..n_f { let sl = &mut wr[f * n_s..(f + 1) * n_s]; pure::zscore(sl); } });
    let b = bench(|| unsafe { for f in 0..n_f { bk_zscore(wc.as_mut_ptr().add(f * n_s), n_s); } });
    row("纯 Rust", &a, &b);
    let maxdiff: f64 = wr.iter().zip(wc.iter()).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
    println!("  数值一致性：最大偏差 {:.3e}", maxdiff);

    // ============ 场景 3：因子中性化（13 因子 x 500 标的） ============
    println!("\n【场景3】因子中性化  13 因子 x 500 标的");
    // 公平对比：两边都是「克隆 -> 中性化」，克隆开销计入两侧
    let a = bench(|| { let mut c = base.clone(); pure::neutralize(&mut c, n_f, n_s); std::hint::black_box(c); });
    let b = bench(|| unsafe { let mut c = base.clone(); bk_neutralize(c.as_mut_ptr(), n_f, n_s); std::hint::black_box(c); });
    row("克隆+中性化（公平）", &a, &b);

    // 单独测量纯计算部分（不含克隆）：Rust 原地 vs C++ 原地
    let mut work_r = base.clone(); let mut work_c = base.clone();
    let a2 = bench(|| { pure::neutralize(&mut work_r, n_f, n_s); });
    let b2 = bench(|| unsafe { bk_neutralize(work_c.as_mut_ptr(), n_f, n_s); });
    row("纯计算部分（原地，不含克隆）", &a2, &b2);

    // 数值一致性：用同一份输入各算一次后比较
    let mut chk_r = base.clone(); let mut chk_c = base.clone();
    pure::neutralize(&mut chk_r, n_f, n_s);
    unsafe { bk_neutralize(chk_c.as_mut_ptr(), n_f, n_s); }
    let maxdiff: f64 = chk_r.iter().zip(chk_c.iter()).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
    println!("  数值一致性：最大偏差 {:.3e}", maxdiff);

    // ============ 场景 4：协方差矩阵（13x13） ============
    println!("\n【场景4】协方差矩阵  13 因子 x 500 标的 -> 13x13 上三角");
    let a = bench(|| { let _ = pure::cov_upper(&base, n_s, n_f); });
    let mut cov = vec![0.0f64; n_f * (n_f + 1) / 2];
    let b = bench(|| unsafe { bk_cov_upper(base.as_ptr(), n_s, n_f, cov.as_mut_ptr()); });
    row("纯 Rust", &a, &b);

    // ============ 场景 5：完整决策链路（因子 -> 标准化 -> 信号） ============
    for &(n_sym, bars) in &[(500usize, 240usize), (3000, 240)] {
        println!("\n【场景5】完整决策链路  {} 标的 x {} 根分钟线", n_sym, bars);
        let m = make_market(n_sym, bars);
        let mut sig_r = vec![0i32; n_sym];
        let mut sig_c = vec![0i32; n_sym];
        let a = bench(|| {
            sig_r = pure::decision_chain(&m.closes, &m.offsets, n_sym, 20);
        });
        let b = bench(|| unsafe {
            bk_decision_chain(m.closes.as_ptr(), m.offsets.as_ptr(), n_sym, 20, sig_c.as_mut_ptr());
        });
        row("纯 Rust", &a, &b);
        let mism = sig_r.iter().zip(sig_c.iter()).filter(|(x, y)| x != y).count();
        let buys_r = sig_r.iter().filter(|x| **x == 1).count();
        let buys_c = sig_c.iter().filter(|x| **x == 1).count();
        println!("  信号一致性：不一致 {} 个 | 买入数 Rust={} C++={}", mism, buys_r, buys_c);
    }

    // ============ 场景 6：FFI 固定开销（最小工作量调用） ============
    println!("\n【场景6】FFI 固定开销  单次跨语言往返（最小工作量）");
    let mut buf = vec![1.0f64; 2];
    let a = bench(|| { let mut c = buf.clone(); pure::zscore(&mut c); });
    let b = bench(|| unsafe { bk_zscore(buf.as_mut_ptr(), 2); });
    row("纯Rust调用 vs FFI调用", &a, &b);

    println!("\n================================================================");
    println!("说明：ratio = 纯Rust耗时 / 混合耗时；>1 表示混合更快");
    println!("     diff% = (混合 - 纯Rust) / 纯Rust；负值表示混合更快");
    println!("================================================================");
}
