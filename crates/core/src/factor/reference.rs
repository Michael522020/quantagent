//! Rust 参照实现 —— 与 C++ 数值层**逐行等价**。
//!
//! 用途（`CONTRACT.md` §1.3 M-7）：每个数值函数都要有一份 Rust 参照实现，
//! 单测断言两者结果一致（偏差 < 1e-12）。
//!
//! 这不是重复劳动——它是防止 C++ 优化改变浮点语义的唯一可靠手段。

/// 与 `native/kernel/quant_kernel.cpp` 的 `sma` 等价。
fn sma(c: &[f64], n: usize, w: usize) -> f64 {
    let mut s = 0.0;
    for i in (n - w)..n {
        s += c[i];
    }
    s / w as f64
}

/// 与 `ema_series` 等价。
fn ema_series(c: &[f64], n: usize, w: usize) -> f64 {
    let k = 2.0 / (w as f64 + 1.0);
    let mut e = c[0];
    for i in 1..n {
        e = c[i] * k + e * (1.0 - k);
    }
    e
}

/// 与 `rsi` 等价。
pub fn rsi(c: &[f64], n: usize, w: usize) -> f64 {
    let mut g = 0.0;
    let mut l = 0.0;
    for i in (n - w)..n {
        let d = c[i] - c[i - 1];
        if d > 0.0 {
            g += d;
        } else {
            l -= d;
        }
    }
    if l == 0.0 {
        return 100.0;
    }
    100.0 - 100.0 / (1.0 + g / l)
}

/// 与 `momentum` 等价。
fn momentum(c: &[f64], n: usize, w: usize) -> f64 {
    let old = c[n - w - 1];
    let cur = c[n - 1];
    if old != 0.0 {
        cur / old - 1.0
    } else {
        0.0
    }
}

/// 与 `volatility` 等价。
fn volatility(c: &[f64], n: usize, w: usize) -> f64 {
    let mut m = 0.0;
    for i in (n - w)..n {
        m += c[i] / c[i - 1] - 1.0;
    }
    m /= w as f64;
    let mut v = 0.0;
    for i in (n - w)..n {
        let d = (c[i] / c[i - 1] - 1.0) - m;
        v += d * d;
    }
    v /= (w - 1) as f64;
    v.sqrt()
}

/// 与 `kdj_k` 等价。
fn kdj_k(h: &[f64], l: &[f64], c: &[f64], n: usize, w: usize) -> f64 {
    let mut hi = h[n - w];
    let mut lo = l[n - w];
    for i in (n - w + 1)..n {
        if h[i] > hi {
            hi = h[i];
        }
        if l[i] < lo {
            lo = l[i];
        }
    }
    let cl = c[n - 1];
    if hi == lo {
        50.0
    } else {
        (cl - lo) / (hi - lo) * 100.0
    }
}

/// 与 `boll` 等价，返回 (上轨, 下轨)。
fn boll(c: &[f64], n: usize, w: usize) -> (f64, f64) {
    let m = sma(c, n, w);
    let mut v = 0.0;
    for i in (n - w)..n {
        let d = c[i] - m;
        v += d * d;
    }
    v /= w as f64;
    let sd = v.sqrt();
    (m + 2.0 * sd, m - 2.0 * sd)
}

/// 13 个因子的参照实现。
pub fn factors(
    closes: &[f64],
    volumes: &[f64],
    highs: &[f64],
    lows: &[f64],
    n: usize,
) -> [f64; 13] {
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
        kdj_k(highs, lows, closes, n, 9),
        bu,
        bl,
        momentum(closes, n, 20),
        volatility(closes, n, 20),
        volumes[n - 1],
        0.0,
    ]
}

/// z-score 参照实现（就地）。
pub fn zscore(v: &mut [f64]) -> Result<(), String> {
    let n = v.len();
    if n < 2 {
        return Err("样本不足".into());
    }
    let mut mean = 0.0;
    for x in v.iter() {
        mean += *x;
    }
    mean /= n as f64;
    let mut var = 0.0;
    for x in v.iter() {
        let d = *x - mean;
        var += d * d;
    }
    var /= (n - 1) as f64;
    let sd = var.sqrt();
    if sd == 0.0 {
        return Err("标准差为零".into());
    }
    let inv = 1.0 / sd;
    for x in v.iter_mut() {
        *x = (*x - mean) * inv;
    }
    Ok(())
}

/// 协方差矩阵上三角参照实现。
pub fn covariance_upper(x: &[f64], n_rows: usize, n_cols: usize) -> Vec<f64> {
    let mut means = vec![0.0f64; n_cols];
    for a in 0..n_cols {
        let mut s = 0.0;
        for r in 0..n_rows {
            s += x[r * n_cols + a];
        }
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
            // 上三角打包索引：行 a，列 b>=a。
            // 注意 a=0 时 a*(a-1) 会下溢，必须先转成有符号再算。
            let row_start = (a * n_cols - (a * a.saturating_sub(1)) / 2) as usize;
            out[row_start + (b - a)] = cov;
        }
    }
    out
}

/// 因子中性化参照实现（就地）。
pub fn neutralize(factors: &mut [f64], n_f: usize, n_s: usize) -> Result<(), String> {
    if n_f < 2 || n_s < 2 {
        return Err("维度不足".into());
    }
    let xs: Vec<f64> = factors[0..n_s].to_vec();
    let mut mx = 0.0;
    for x in xs.iter() {
        mx += *x;
    }
    mx /= n_s as f64;
    let mut vx = 0.0;
    for x in xs.iter() {
        let d = *x - mx;
        vx += d * d;
    }
    vx /= (n_s - 1) as f64;
    if vx == 0.0 {
        return Err("解释变量方差为零".into());
    }
    for f in 1..n_f {
        let base = f * n_s;
        let y: Vec<f64> = factors[base..base + n_s].to_vec();
        let mut my = 0.0;
        for v in y.iter() {
            my += *v;
        }
        my /= n_s as f64;
        let mut cxy = 0.0;
        for s in 0..n_s {
            cxy += (xs[s] - mx) * (y[s] - my);
        }
        cxy /= (n_s - 1) as f64;
        let beta = cxy / vx;
        for s in 0..n_s {
            factors[base + s] = y[s] - beta * (xs[s] - mx);
        }
    }
    Ok(())
}

/// 买卖点判定参照实现。
pub fn decision_signal(f: &[f64; 13]) -> i32 {
    let (ma_fast, ma_slow, dif, r) = (f[0], f[1], f[4], f[5]);
    if ma_fast > ma_slow && dif > 0.0 && r < 70.0 {
        1
    } else if ma_fast < ma_slow && dif < 0.0 && r > 30.0 {
        -1
    } else {
        0
    }
}

/// 参照自检的期望值（等差数列 10..69，60 根）。
///
/// 与 native 层 `qk_selftest` 使用**同一组期望值**——两边都通过，
/// 才能证明 C++ 与 Rust 实现等价。
pub const SELFTEST_EXPECT: SelftestExpect = SelftestExpect {
    ma_5: 67.0,
    ma_20: 59.5,
    momentum_20: 69.0 / 49.0 - 1.0,
    rsi_14: 100.0,
};

/// 自检期望值结构。
pub struct SelftestExpect {
    pub ma_5: f64,
    pub ma_20: f64,
    pub momentum_20: f64,
    pub rsi_14: f64,
}

/// 构造自检用的等差数列（与 native 层一致）。
pub fn selftest_series(n: usize) -> Vec<f64> {
    (0..n).map(|i| 10.0 + i as f64).collect()
}
