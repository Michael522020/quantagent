use std::time::Instant;

// 模拟 A 股日内决策的核心计算负载
const N_SYMBOLS: usize = 500;      // 500 只候选标的
const N_BARS: usize = 240;          // 240 根 1 分钟 K 线
const N_FACTORS: usize = 13;        // 13 个因子（技术9+基本面4）

#[derive(Clone, Copy)]
struct Bar { o: f64, h: f64, l: f64, c: f64, v: f64 }

fn sma(bars: &[Bar], n: usize) -> f64 {
    let s: f64 = bars.iter().rev().take(n).map(|b| b.c).sum();
    s / n as f64
}

fn ema(bars: &[Bar], n: usize) -> f64 {
    let k = 2.0 / (n as f64 + 1.0);
    let mut e = bars[0].c;
    for b in &bars[1..] { e = b.c * k + e * (1.0 - k); }
    e
}

fn rsi(bars: &[Bar], n: usize) -> f64 {
    let mut gain = 0.0; let mut loss = 0.0;
    for i in 1..=n {
        let d = bars[bars.len()-i].c - bars[bars.len()-i-1].c;
        if d > 0.0 { gain += d; } else { loss -= d; }
    }
    if loss == 0.0 { 100.0 } else { 100.0 - 100.0/(1.0 + gain/loss) }
}

/// MACD: EMA12 - EMA26, signal EMA9
fn macd(bars: &[Bar]) -> (f64, f64, f64) {
    let e12 = ema(bars, 12); let e26 = ema(bars, 26);
    let dif = e12 - e26;
    // 用 DIF 近似 DEA（真实实现需完整序列）
    (dif, dif, dif)
}

/// 动量 / 波动率
fn momentum(bars: &[Bar], n: usize) -> f64 {
    let cur = bars[bars.len()-1].c; let old = bars[bars.len()-n].c;
    cur/old - 1.0
}
fn volatility(bars: &[Bar], n: usize) -> f64 {
    let rets: Vec<f64> = (1..=n).map(|i| {
        bars[bars.len()-i].c / bars[bars.len()-i-1].c - 1.0
    }).collect();
    let mean = rets.iter().sum::<f64>() / rets.len() as f64;
    (rets.iter().map(|r| (r-mean).powi(2)).sum::<f64>() / (rets.len()-1) as f64).sqrt()
}

/// KDJ
fn kdj(bars: &[Bar], n: usize) -> (f64, f64, f64) {
    let h = bars.iter().rev().take(n).map(|b| b.h).fold(f64::MIN, f64::max);
    let l = bars.iter().rev().take(n).map(|b| b.l).fold(f64::MAX, f64::min);
    let c = bars[bars.len()-1].c;
    let rsv = if h==l {50.0} else {(c-l)/(h-l)*100.0};
    (rsv, rsv, rsv)
}

/// BOLL
fn boll(bars: &[Bar], n: usize) -> (f64, f64, f64) {
    let m = sma(bars, n);
    let v: f64 = bars.iter().rev().take(n).map(|b| (b.c-m).powi(2)).sum::<f64>()/n as f64;
    let sd = v.sqrt();
    (m, m+2.0*sd, m-2.0*sd)
}

/// 横截面 z-score 标准化
fn zscore(vals: &[f64]) -> Vec<f64> {
    let n = vals.len() as f64;
    let mean = vals.iter().sum::<f64>()/n;
    let var = vals.iter().map(|v| (v-mean).powi(2)).sum::<f64>()/(n-1.0);
    let sd = var.sqrt();
    if sd == 0.0 { vec![0.0; vals.len()] } else { vals.iter().map(|v| (v-mean)/sd).collect() }
}

/// 买入/卖出信号判定（确定性策略）
fn signal(factors: &[f64; N_FACTORS]) -> i32 {
    let ma_fast = factors[0]; let ma_slow = factors[1];
    let macd_dif = factors[4];
    let rsi_v = factors[5];
    if ma_fast > ma_slow && macd_dif > 0.0 && rsi_v < 70.0 { 1 }
    else if ma_fast < ma_slow && macd_dif < 0.0 && rsi_v > 30.0 { -1 }
    else { 0 }
}

fn main() {
    // 生成确定性伪随机行情（固定种子，模拟真实数据）
    let mut seed: u64 = 42;
    let mut rnd = move || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as f64 / (1u64<<31) as f64 };;
    let mut universe: Vec<Vec<Bar>> = Vec::with_capacity(N_SYMBOLS);
    for _ in 0..N_SYMBOLS {
        let mut bars = Vec::with_capacity(N_BARS);
        let mut price = 20.0 + rnd()*200.0;
        for _ in 0..N_BARS {
            let o = price;
            let c = (price * (1.0 + (rnd()-0.5)*0.02)).max(0.01);
            let h = o.max(c) * (1.0 + rnd()*0.005);
            let l = o.min(c) * (1.0 - rnd()*0.005);
            bars.push(Bar{o,h,l,c,v:1000.0+rnd()*10000.0});
            price = c;
        }
        universe.push(bars);
    }

    // ---- 基准 1：全市场因子计算 ----
    let t0 = Instant::now();
    let mut factor_matrix: Vec<[f64; N_FACTORS]> = Vec::with_capacity(N_SYMBOLS);
    for bars in &universe {
        let f: [f64; N_FACTORS] = [
            sma(bars, 5), sma(bars, 20), ema(bars, 12), ema(bars, 26),
            macd(bars).0, rsi(bars, 14), kdj(bars, 9).0, boll(bars, 20).1,
            boll(bars, 20).2, momentum(bars, 20), volatility(bars, 20),
            0.15, 0.22,   // 两个基本面占位
        ];
        factor_matrix.push(f);
    }
    let factor_us = t0.elapsed().as_micros();
    println!("[1] 全市场因子计算 ({} 标的 x {} 因子, {} 根1分钟K线)", N_SYMBOLS, N_FACTORS, N_BARS);
    println!("    总耗时 {} us  ({:.2} us/标的)", factor_us, factor_us as f64/N_SYMBOLS as f64);

    // ---- 基准 2：横截面标准化 ----
    let t1 = Instant::now();
    for j in 0..N_FACTORS {
        let col: Vec<f64> = factor_matrix.iter().map(|f| f[j]).collect();
        let _ = zscore(&col);
    }
    let z_us = t1.elapsed().as_micros();
    println!("[2] 横截面 z-score ({} 因子 x {} 标的)", N_FACTORS, N_SYMBOLS);
    println!("    总耗时 {} us  ({:.1} us/因子)", z_us, z_us as f64/N_FACTORS as f64);

    // ---- 基准 3：全市场信号判定 ----
    let t2 = Instant::now();
    let mut buy = 0; let mut sell = 0;
    for f in &factor_matrix {
        match signal(f) { 1 => buy+=1, -1 => sell+=1, _=>{} }
    }
    let sig_us = t2.elapsed().as_micros();
    println!("[3] 全市场买卖点判定 ({} 标的)", N_SYMBOLS);
    println!("    总耗时 {} us  ({:.2} us/标的)  买入 {} 卖出 {}", sig_us, sig_us as f64/N_SYMBOLS as f64, buy, sell);

    // ---- 基准 4：单标的完整决策链路（因子+信号+风控） ----
    let t3 = Instant::now();
    let iters = 1000;
    for _ in 0..iters {
        for bars in universe.iter().take(100) {
            let f: [f64; N_FACTORS] = [
                sma(bars,5), sma(bars,20), ema(bars,12), ema(bars,26),
                macd(bars).0, rsi(bars,14), kdj(bars,9).0, boll(bars,20).1,
                boll(bars,20).2, momentum(bars,20), volatility(bars,20), 0.15, 0.22,
            ];
            let _ = signal(&f);
        }
    }
    let chain_us = t3.elapsed().as_micros();
    println!("[4] 单轮决策链路 (100 标的 x {} 轮)", iters);
    println!("    总耗时 {} us  ({:.1} us/轮, {:.2} us/标的)", chain_us, chain_us as f64/iters as f64, chain_us as f64/(iters*100) as f64);

    // ---- 基准 5：风控闸门（模拟八类规则中的仓位与金额检查） ----
    let t4 = Instant::now();
    let gates = 1_000_000u64;
    let mut acc = 0.0;
    for i in 0..gates {
        let w = (i % 1000) as f64 / 1000.0;
        let trimmed = if w > 0.20 { 0.20 } else { w };
        let ok = trimmed * 50000.0 <= 50000.0 && trimmed >= 0.0;
        acc += if ok { trimmed } else { 0.0 };
    }
    let gate_us = t4.elapsed().as_micros();
    println!("[5] 风控闸门 ({} 次判定)", gates);
    println!("    总耗时 {} ms  ({:.3} us/次)  校验和 {:.2}", gate_us/1000, gate_us as f64/gates as f64, acc);

    // ---- 基准 6：JSON 解析吞吐（模拟 westock 输出解析） ----
    let payload = {
        let mut s = String::with_capacity(2_000_000);
        for i in 0..20_000 {
            s.push_str(&format!(
                "{{\"symbol\":\"sh60{:04}\",\"date\":\"2026-11-25\",\"open\":{}.5,\"high\":{}.88,\"low\":{}.12,\"close\":{}.66,\"volume\":{},\"amount\":{}}},",
                i%6000, 100.0+i as f64*0.01, 100.0+i as f64*0.01, 100.0+i as f64*0.01, 100.0+i as f64*0.01, 10000+i, 1500000+i));
        }
        s
    };
    let bytes = payload.len();
    let t5 = Instant::now();
    // 轻量扫描：模拟 Rust 手写 JSON 解析的核心成本（找字段）
    let mut cnt = 0u32;
    let b = payload.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'"' {
            cnt += 1;
            while i < b.len() && b[i] != b'"' { i += 1; }
        }
        i += 1;
    }
    let parse_us = t5.elapsed().as_micros();
    println!("[6] JSON 扫描吞吐 ({} KB, {} 字符串)", bytes/1024, cnt);
    println!("    总耗时 {} us  ({:.0} MB/s)", parse_us, bytes as f64/1024.0/1024.0/(parse_us as f64/1e6));
}
