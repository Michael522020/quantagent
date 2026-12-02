//! 基准套件 —— 纯 Rust 参照实现
//!
//! **算法与 kernel.cpp 逐行等价**（循环顺序、公式、精度路径一致）。
//! 这是报告可信的前提：测出的是「语言与调用开销」差异，不是算法差异。

pub const N_FACTORS: usize = 13;

#[inline]
fn sma(c: &[f64], n: usize, w: usize) -> f64 {
    let mut s = 0.0;
    for i in (n - w)..n { s += c[i]; }
    s / w as f64
}

#[inline]
fn ema_series(c: &[f64], n: usize, w: usize) -> f64 {
    let k = 2.0 / (w as f64 + 1.0);
    let mut e = c[0];
    for i in 1..n { e = c[i] * k + e * (1.0 - k); }
    e
}

#[inline]
fn rsi(c: &[f64], n: usize, w: usize) -> f64 {
    let mut g = 0.0; let mut l = 0.0;
    for i in (n - w)..n {
        let d = c[i] - c[i - 1];
        if d > 0.0 { g += d; } else { l -= d; }
    }
    if l == 0.0 { return 100.0; }
    100.0 - 100.0 / (1.0 + g / l)
}

#[inline]
fn momentum(c: &[f64], n: usize, w: usize) -> f64 {
    let old = c[n - w - 1]; let cur = c[n - 1];
    if old != 0.0 { cur / old - 1.0 } else { 0.0 }
}

#[inline]
fn volatility(c: &[f64], n: usize, w: usize) -> f64 {
    let mut m = 0.0;
    for i in (n - w)..n { m += c[i] / c[i - 1] - 1.0; }
    m /= w as f64;
    let mut v = 0.0;
    for i in (n - w)..n {
        let d = (c[i] / c[i - 1] - 1.0) - m;
        v += d * d;
    }
    v /= (w - 1) as f64;
    v.sqrt()
}

#[inline]
fn kdj(h: &[f64], l: &[f64], c: &[f64], n: usize, w: usize) -> f64 {
    let mut hi = h[n - w]; let mut lo = l[n - w];
    for i in (n - w + 1)..n {
        if h[i] > hi { hi = h[i]; }
        if l[i] < lo { lo = l[i]; }
    }
    let cl = c[n - 1];
    if hi == lo { 50.0 } else { (cl - lo) / (hi - lo) * 100.0 }
}

#[inline]
fn boll(c: &[f64], n: usize, w: usize) -> (f64, f64) {
    let m = sma(c, n, w);
    let mut v = 0.0;
    for i in (n - w)..n { let d = c[i] - m; v += d * d; }
    v /= w as f64;
    let sd = v.sqrt();
    (m + 2.0 * sd, m - 2.0 * sd)
}

/// 与 C++ `bk_factors` 完全等价
pub fn factors(closes: &[f64], volumes: &[f64], highs: &[f64], lows: &[f64], n: usize) -> [f64; N_FACTORS] {
    let e12 = ema_series(closes, n, 12);
    let e26 = ema_series(closes, n, 26);
    let (bu, bl) = boll(closes, n, 20);
    [
        sma(closes, n, 5),
        sma(closes, n, 20),
        e12,
        e26,
        e12 - e26,
        rsi(closes, n, 14),
        kdj(highs, lows, closes, n, 9),
        bu,
        bl,
        momentum(closes, n, 20),
        volatility(closes, n, 20),
        volumes[n - 1],
        0.0,
    ]
}

/// 与 C++ `bk_zscore` 完全等价
pub fn zscore(v: &mut [f64]) {
    let n = v.len();
    if n < 2 { return; }
    let mut mean = 0.0;
    for x in v.iter() { mean += *x; }
    mean /= n as f64;
    let mut var = 0.0;
    for x in v.iter() { let d = *x - mean; var += d * d; }
    var /= (n - 1) as f64;
    let sd = var.sqrt();
    if sd == 0.0 { return; }
    let inv = 1.0 / sd;
    for x in v.iter_mut() { *x = (*x - mean) * inv; }
}

/// 与 C++ `bk_neutralize` 完全等价
pub fn neutralize(factors: &mut [f64], n_f: usize, n_s: usize) {
    if n_f < 2 || n_s < 2 { return; }
    let xs: Vec<f64> = factors[0..n_s].to_vec();
    let mut mx = 0.0;
    for x in xs.iter() { mx += *x; }
    mx /= n_s as f64;
    let mut vx = 0.0;
    for x in xs.iter() { let d = *x - mx; vx += d * d; }
    vx /= (n_s - 1) as f64;
    if vx == 0.0 { return; }
    for f in 1..n_f {
        let base = f * n_s;
        let y: Vec<f64> = factors[base..base + n_s].to_vec();
        let mut my = 0.0;
        for v in y.iter() { my += *v; }
        my /= n_s as f64;
        let mut cxy = 0.0;
        for s in 0..n_s { cxy += (xs[s] - mx) * (y[s] - my); }
        cxy /= (n_s - 1) as f64;
        let beta = cxy / vx;
        for s in 0..n_s {
            factors[base + s] = y[s] - beta * (xs[s] - mx);
        }
    }
}

/// 与 C++ `bk_cov_upper` 完全等价
pub fn cov_upper(x: &[f64], n_rows: usize, n_cols: usize) -> Vec<f64> {
    let mut means = vec![0.0f64; n_cols];
    for a in 0..n_cols {
        let mut s = 0.0;
        for r in 0..n_rows { s += x[r * n_cols + a]; }
        means[a] = s / n_rows as f64;
    }
    let tri = n_cols * (n_cols + 1) / 2;
    let mut out = vec![0.0f64; tri];
    for a in 0..n_cols {
        for b in a..n_cols {
            let mut cov = 0.0;
            for r in 0..n_rows {
                cov += (x[r * n_cols + a] - means[a]) * (x[r * n_cols + b] - means[b]);
            }
            cov /= (n_rows - 1) as f64;
            out[a * n_cols - a * (a - 1) / 2 + (b - a)] = cov;
        }
    }
    out
}

/// 与 C++ `bk_decision_chain` 完全等价
pub fn decision_chain(closes: &[f64], offsets: &[usize], n_sym: usize, window: usize) -> Vec<i32> {
    let mut signals = vec![0i32; n_sym];
    for s in 0..n_sym {
        let b = offsets[s]; let e = offsets[s + 1];
        let n = e - b;
        if n < 30 { signals[s] = 0; continue; }
        let sl = &closes[b..e];
        let f = factors(sl, sl, sl, sl, n);
        let (ma_fast, ma_slow, dif, r) = (f[0], f[1], f[4], f[5]);
        signals[s] = if ma_fast > ma_slow && dif > 0.0 && r < 70.0 {
            1
        } else if ma_fast < ma_slow && dif < 0.0 && r > 30.0 {
            -1
        } else {
            0
        };
    }
    signals
}
