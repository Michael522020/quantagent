//! 因子模块 —— 编排层。
//!
//! 计算下沉到 C++ 数值层（`crate::ffi`），本模块负责：
//!   1. 组装输入、调用 native
//!   2. 校验返回值（M-6）
//!   3. 与参照实现交叉验证的测试入口

pub mod reference;

use crate::ffi::{self, KernelError};
use crate::{FACTOR_LAYOUT, MIN_BARS};

/// 单个标的的因子值集合。
#[derive(Debug, Clone)]
pub struct FactorValues {
    pub values: [f64; 13],
}

impl FactorValues {
    /// 按名称取因子值。
    pub fn get(&self, name: &str) -> Option<f64> {
        FACTOR_LAYOUT
            .iter()
            .position(|n| *n == name)
            .map(|i| self.values[i])
    }

    /// 返回缺失值（NaN）的因子名列表——用于识别数据不足的标的。
    pub fn missing(&self) -> Vec<&'static str> {
        FACTOR_LAYOUT
            .iter()
            .enumerate()
            .filter(|(i, _)| self.values[*i].is_nan())
            .map(|(_, n)| *n)
            .collect()
    }
}

/// 计算单标的的 13 个因子。
///
/// 数据不足（少于 `MIN_BARS` 根）时返回 `None` 并把因子填为 NaN——
/// **不填 0**（填 0 会把「数据不足」误读成「因子值为零」）。
pub fn compute(
    closes: &[f64],
    volumes: &[f64],
    highs: &[f64],
    lows: &[f64],
) -> Option<FactorValues> {
    let n = closes.len();
    if n < MIN_BARS
        || volumes.len() < n
        || highs.len() < n
        || lows.len() < n
        || closes.iter().any(|v| !v.is_finite())
    {
        return None;
    }

    let kernel = ffi::Kernel::new()?;
    let buf = kernel.buffer(n)?;
    let mut out = [0.0f64; 13];

    buf.compute_factors(closes, volumes, highs, lows, &mut out)
        .ok()?;

    Some(FactorValues { values: out })
}

/// 全市场因子计算：输入各标的的等长序列，返回每个标的的因子值。
///
/// 数据不足的标的在结果中为 `None`（调用方须跳过，不得填 0）。
pub fn compute_universe<S>(
    symbols: &[S],
    series: &[(&[f64], &[f64], &[f64], &[f64])],
) -> Vec<Option<FactorValues>>
where
    S: AsRef<str>,
{
    let _ = symbols;
    series
        .iter()
        .map(|(c, v, h, l)| compute(c, v, h, l))
        .collect()
}

/// z-score 标准化（就地）。调用方须跳过 `None` 值。
pub fn zscore(values: &mut [f64]) -> Result<(), KernelError> {
    ffi::zscore_slice(values)
}

/// 协方差矩阵上三角。
pub fn covariance_upper(x: &[f64], n_rows: usize, n_cols: usize) -> Result<Vec<f64>, KernelError> {
    ffi::covariance_upper(x, n_rows, n_cols)
}

/// 因子中性化（就地）。
pub fn neutralize(factors: &mut [f64], n_f: usize, n_s: usize) -> Result<(), KernelError> {
    ffi::neutralize(factors, n_f, n_s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 生成确定性的测试行情。
    fn make_series(n: usize) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
        let mut seed = 42u64;
        let mut rnd = move || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) as f64) / ((1u64 << 31) as f64)
        };
        let mut closes = Vec::with_capacity(n);
        let mut volumes = Vec::with_capacity(n);
        let mut highs = Vec::with_capacity(n);
        let mut lows = Vec::with_capacity(n);
        let mut price = 100.0;
        for _ in 0..n {
            let o = price;
            let c = (price * (1.0 + (rnd() - 0.5) * 0.02)).max(0.01);
            let h = o.max(c) * (1.0 + rnd() * 0.005);
            let l = o.min(c) * (1.0 - rnd() * 0.005);
            closes.push(c);
            highs.push(h);
            lows.push(l);
            volumes.push(1000.0 + rnd() * 10000.0);
            price = c;
        }
        (closes, volumes, highs, lows)
    }

    #[test]
    fn native_and_reference_agree() {
        // M-7：Rust 参照实现与 C++ 数值层必须一致
        let (closes, volumes, highs, lows) = make_series(240);

        let native = compute(&closes, &volumes, &highs, &lows).expect("native 计算失败");
        let rust = reference::factors(&closes, &volumes, &highs, &lows, closes.len());

        let max_diff = native
            .values
            .iter()
            .zip(rust.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f64, f64::max);

        assert!(
            max_diff < 1e-12,
            "C++ 与 Rust 参照实现偏差过大：{max_diff:.3e}（因子：{FACTOR_LAYOUT:?}）"
        );
    }

    #[test]
    fn insufficient_data_returns_none() {
        let (closes, volumes, highs, lows) = make_series(20);
        assert!(
            compute(&closes, &volumes, &highs, &lows).is_none(),
            "数据不足时必须返回 None，不能填 0"
        );
    }

    #[test]
    fn zscore_c_and_cpp_agree() {
        let mut values: Vec<f64> = (0..500).map(|i| (i as f64) * 3.7 + 11.0).collect();
        let original = values.clone();

        let mut cpp = values.clone();
        let mut c = values.clone();

        // C++ 路径
        let kernel = ffi::Kernel::new().unwrap();
        let mut buf = kernel.buffer(cpp.len()).unwrap();
        buf.copy_from_slice(&cpp).unwrap();
        buf.zscore().expect("C++ z-score 失败");

        // 纯 C 路径
        ffi::zscore_slice_c(&mut c).expect("纯 C z-score 失败");

        let max_diff = buf
            .as_slice()
            .iter()
            .zip(c.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f64, f64::max);

        assert!(max_diff < 1e-12, "C++ 与纯 C z-score 偏差：{max_diff:.3e}");

        // 均值应为 0
        let mean = buf.as_slice().iter().sum::<f64>() / buf.len() as f64;
        assert!(mean.abs() < 1e-12, "z-score 后均值应为 0，实际 {mean}");

        let _ = original;
    }

    #[test]
    fn selftest_expectations_match_reference() {
        // 与 native 层 qk_selftest 使用同一组期望值，两边都通过才算等价
        let n = 60usize;
        let s = reference::selftest_series(n);
        let f = reference::factors(&s, &s, &s, &s, n);
        let e = reference::SELFTEST_EXPECT;

        assert!((f[0] - e.ma_5).abs() < 1e-12, "MA5 期望不符");
        assert!((f[1] - e.ma_20).abs() < 1e-12, "MA20 期望不符");
        assert!(
            (f[9] - e.momentum_20).abs() < 1e-12,
            "MOM20 期望不符：{} vs {}",
            f[9],
            e.momentum_20
        );
        assert!((f[5] - e.rsi_14).abs() < 1e-12, "RSI 期望不符");
        assert!(f[4] > 0.0, "上升序列的 MACD DIF 应为正");
    }

    #[test]
    fn native_selftest_passes() {
        ffi::Kernel::selftest().expect("native 层自检失败");
    }

    #[test]
    fn covariance_matches_reference() {
        let (closes, volumes, _highs, _lows) = make_series(120);
        let n = closes.len();
        let mut matrix = vec![0.0f64; n * 13];
        for f in 0..13 {
            for i in 0..n {
                matrix[i * 13 + f] = closes[i] * (f as f64 + 1.0) + volumes[i] * 0.01;
            }
        }

        let native = covariance_upper(&matrix, n, 13).expect("native 协方差失败");
        let rust = reference::covariance_upper(&matrix, n, 13);

        let max_diff = native
            .iter()
            .zip(rust.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f64, f64::max);
        assert!(max_diff < 1e-10, "协方差偏差：{max_diff:.3e}");
    }
}
