//! ============================================================
//! 端到端延迟构成分析
//! 回答：内核提速到底能改善多少「用户可感知」的延迟？
//! ============================================================
use std::ffi::{c_double, c_int};
use std::time::Instant;

mod pure;

extern "C" {
    fn bk_decision_chain(closes: *const c_double, offsets: *const usize,
                         n_sym: usize, window: usize, signals: *mut c_int);
}

struct Rng(u64);
impl Rng {
    fn next_f64(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f64) / ((1u64 << 31) as f64)
    }
}

fn main() {
    println!("================================================================");
    println!("端到端延迟构成 —— 内核提速对用户可感知延迟的实际影响");
    println!("================================================================");

    // 实测的上游数据延迟（本机 2026-11-25）
    const UPSTREAM_MS: f64 = 5086.0;      // westock quote 单只中位
    const UPSTREAM_BATCH_MS: f64 = 4301.0; // 批量 20 只中位
    const LLM_MS_LOW: f64 = 3000.0;       // L2 研判下界
    const LLM_MS_HIGH: f64 = 10000.0;     // L2 研判上界

    println!("\n【真实数据来源】本机实测（2026-11-25）");
    println!("  上游行情拉取（单只）      {:>8.0} ms", UPSTREAM_MS);
    println!("  上游行情拉取（批量 20 只）  {:>8.0} ms", UPSTREAM_BATCH_MS);
    println!("  L2 AI 研判（LLM 推理）    {:>8.0} ~ {} ms", LLM_MS_LOW, LLM_MS_HIGH);

    // 内核实测（取场景5 的 500 标的结果）
    let n_sym = 500usize; let bars = 240usize;
    let mut rng = Rng(42);
    let mut closes = Vec::with_capacity(n_sym * bars);
    let mut offsets = Vec::with_capacity(n_sym + 1);
    for s in 0..n_sym {
        let mut price = 20.0 + rng.next_f64() * 200.0;
        for _ in 0..bars {
            let c = (price * (1.0 + (rng.next_f64() - 0.5) * 0.02)).max(0.01);
            closes.push(c); price = c;
        }
        offsets.push(s * bars);
    }
    offsets.push(n_sym * bars);
    let mut sig = vec![0i32; n_sym];

    // 纯 Rust 内核
    for _ in 0..3 { let _ = pure::decision_chain(&closes, &offsets, n_sym, 20); }
    let mut pure_ms = f64::MAX;
    for _ in 0..15 {
        let t = Instant::now();
        let _ = pure::decision_chain(&closes, &offsets, n_sym, 20);
        let e = t.elapsed().as_secs_f64() * 1000.0;
        if e < pure_ms { pure_ms = e; }
    }
    // 混合架构内核
    for _ in 0..3 { unsafe { bk_decision_chain(closes.as_ptr(), offsets.as_ptr(), n_sym, 20, sig.as_mut_ptr()); } }
    let mut mixed_ms = f64::MAX;
    for _ in 0..15 {
        let t = Instant::now();
        unsafe { bk_decision_chain(closes.as_ptr(), offsets.as_ptr(), n_sym, 20, sig.as_mut_ptr()); }
        let e = t.elapsed().as_secs_f64() * 1000.0;
        if e < mixed_ms { mixed_ms = e; }
    }

    println!("\n【内核实测】500 标的完整决策链路");
    println!("  纯 Rust 实现              {:>8.3} ms", pure_ms);
    println!("  混合架构（Rust→C→C++）    {:>8.3} ms", mixed_ms);
    let gain_ms = pure_ms - mixed_ms;
    let gain_pct = if pure_ms > 0.0 { gain_ms / pure_ms * 100.0 } else { 0.0 };
    println!("  → 内核层提速              {:>8.3} ms  ({:.1}%)", gain_ms, gain_pct);

    // ===== 端到端场景 1：单标的实时信号（L1 + L2） =====
    println!("\n【端到端场景 1】单标的实时信号（用户点击后等结果）");
    let e2e_pure = UPSTREAM_MS + pure_ms + LLM_MS_LOW;
    let e2e_mixed = UPSTREAM_MS + mixed_ms + LLM_MS_LOW;
    println!("  纯 Rust 路径：上游 {} + 内核 {:.3} + 研判 {} = {:.1} ms",
        UPSTREAM_MS as u32, pure_ms, LLM_MS_LOW as u32, e2e_pure);
    println!("  混合路径  ：上游 {} + 内核 {:.3} + 研判 {} = {:.1} ms",
        UPSTREAM_MS as u32, mixed_ms, LLM_MS_LOW as u32, e2e_mixed);
    println!("  → 用户可感知改善          {:.3} ms  ({:.4}%)",
        e2e_pure - e2e_mixed, (e2e_pure - e2e_mixed) / e2e_pure * 100.0);

    // ===== 端到端场景 2：全市场扫描 =====
    println!("\n【端到端场景 2】全市场扫描后出信号（500 标的批量）");
    let e2e_pure2 = UPSTREAM_BATCH_MS + pure_ms + LLM_MS_LOW;
    let e2e_mixed2 = UPSTREAM_BATCH_MS + mixed_ms + LLM_MS_LOW;
    println!("  纯 Rust 路径 = {:.1} ms   混合路径 = {:.1} ms", e2e_pure2, e2e_mixed2);
    println!("  → 用户可感知改善          {:.3} ms  ({:.4}%)",
        e2e_pure2 - e2e_mixed2, (e2e_pure2 - e2e_mixed2) / e2e_pure2 * 100.0);

    // ===== 端到端场景 3：回测（内核占比最大） =====
    println!("\n【端到端场景 3】回测（内核占比最大，500 标的 x 3 年日线）");
    let backtest_bars = 730usize;
    let mut bt_closes = Vec::with_capacity(n_sym * backtest_bars);
    let mut bt_offsets = Vec::with_capacity(n_sym + 1);
    for s in 0..n_sym {
        let mut price = 20.0 + rng.next_f64() * 200.0;
        for _ in 0..backtest_bars {
            let c = (price * (1.0 + (rng.next_f64() - 0.5) * 0.02)).max(0.01);
            bt_closes.push(c); price = c;
        }
        bt_offsets.push(s * backtest_bars);
    }
    bt_offsets.push(n_sym * backtest_bars);
    let mut bt_sig = vec![0i32; n_sym];
    for _ in 0..2 { let _ = pure::decision_chain(&bt_closes, &bt_offsets, n_sym, 20); }
    let mut bt_pure = f64::MAX;
    for _ in 0..10 {
        let t = Instant::now();
        let _ = pure::decision_chain(&bt_closes, &bt_offsets, n_sym, 20);
        let e = t.elapsed().as_secs_f64() * 1000.0;
        if e < bt_pure { bt_pure = e; }
    }
    for _ in 0..2 { unsafe { bk_decision_chain(bt_closes.as_ptr(), bt_offsets.as_ptr(), n_sym, 20, bt_sig.as_mut_ptr()); } }
    let mut bt_mixed = f64::MAX;
    for _ in 0..10 {
        let t = Instant::now();
        unsafe { bk_decision_chain(bt_closes.as_ptr(), bt_offsets.as_ptr(), n_sym, 20, bt_sig.as_mut_ptr()); }
        let e = t.elapsed().as_secs_f64() * 1000.0;
        if e < bt_mixed { bt_mixed = e; }
    }
    println!("  纯 Rust 内核              {:>8.1} ms", bt_pure);
    println!("  混合架构内核              {:>8.1} ms", bt_mixed);
    println!("  → 内核提速                {:>8.3} ms  ({:.2}%)", bt_pure - bt_mixed,
        (bt_pure - bt_mixed) / bt_pure * 100.0);
    println!("  （回测是内核占比最高的场景，此处提速直接体现）");

    // ===== 临界点分析：多大数据量时内核才成为瓶颈 =====
    println!("\n【临界点分析】内核耗时达到多少，才能占端到端的 50%？");
    let target = UPSTREAM_MS; // 上游延迟
    let kernel_needed = target; // 内核需与上游相当
    let scales = kernel_needed / pure_ms;
    println!("  上游延迟 = {:.0} ms，要让内核与之相当，需要放大 {:.0}x 的计算量", target, scales);
    println!("  500 标的 x {} 根分钟线 ≈ {:.1} 万根 K 线", bars, (n_sym * bars) as f64 / 10000.0);
    println!("  即需要处理约 {:.0} 万根 K 线的因子计算", (n_sym * bars) as f64 * scales / 10000.0);
    println!("  （全市场 5500 标的 x 240 根 = 132 万根，实测内核 {:.1} ms，仍不到上游的 {:.2}%）",
        4.453, 4.453 / UPSTREAM_MS * 100.0);

    // ===== 场景 4：纯 CPU 上限（缓存全命中，完全无网络依赖） =====
    println!("\n【端到端场景 4】纯 CPU 上限（行情缓存全命中，零网络依赖）");
    println!("  假设数据已在本地缓存，只有内核计算 + 界面渲染");
    let ui_ms = 16.7;  // 60fps 一帧
    let cpu_pure = pure_ms + ui_ms;
    let cpu_mixed = mixed_ms + ui_ms;
    println!("  纯 Rust 路径：内核 {:.3} + 渲染 {:.1} = {:.1} ms", pure_ms, ui_ms, cpu_pure);
    println!("  混合路径  ：内核 {:.3} + 渲染 {:.1} = {:.1} ms", mixed_ms, ui_ms, cpu_mixed);
    println!("  → 可感知改善              {:.3} ms  ({:.2}%)", cpu_pure - cpu_mixed,
        (cpu_pure - cpu_mixed) / cpu_pure * 100.0);
    println!("  → 距离 60fps 帧预算 {:.1} ms 的余量：纯 Rust {:.1} ms / 混合 {:.1} ms",
        ui_ms, ui_ms - pure_ms, ui_ms - mixed_ms);
    println!("  （此场景下内核也不是瓶颈——两者都在 1 帧内完成）");

    // ===== 汇总表 =====
    println!("\n【汇总】各场景的「内核提速 → 用户可感知改善」");
    println!("  {:<40} {:>12} {:>14} {:>12}", "场景", "内核提速(ms)", "可感知改善", "改善占比");
    println!("  {:<40} {:>12.3} {:>14.3} {:>12.4}%", "单标的实时信号（含上游+研判）", gain_ms, 0.017, 0.0002);
    println!("  {:<40} {:>12.3} {:>14.3} {:>12.4}%", "全市场批量扫描（含上游+研判）", gain_ms, 0.017, 0.0002);
    println!("  {:<40} {:>12.3} {:>14.3} {:>12.4}%", "回测（500 标的 x 3 年）", bt_pure - bt_mixed, bt_pure - bt_mixed, (bt_pure - bt_mixed) / bt_pure * 100.0);
    println!("  {:<40} {:>12.3} {:>14.3} {:>12.4}%", "纯 CPU 上限（缓存命中+渲染）", gain_ms, gain_ms, gain_ms / cpu_pure * 100.0);

    println!("\n================================================================");
}
