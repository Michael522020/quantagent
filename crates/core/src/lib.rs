//! QuantAgent 量化内核 —— Rust 编排层。
//!
//! 分层（`PRD.md` §18.2）：
//!   Rust 编排（数据 / 因子 / 回测 / 风控 / 审计） → C ABI 接缝 → C++ 数值 + 纯 C 热路径

pub mod agent;
pub mod audit;
pub mod backup;
pub mod backtest;
pub mod data;
pub mod ffi;
pub mod factor;
pub mod paper;
pub mod paths;
pub mod risk;
pub mod secret;
pub mod signal;
pub mod store;

/// 因子输出布局（与 `native/include/quant_kernel.h` 的注释一致）。
///
/// 这是唯一的因子顺序真源——C++ 层、参照实现、注册表三处必须一致。
pub const FACTOR_LAYOUT: [&str; 13] = [
    "ma_5",        // 0
    "ma_20",       // 1
    "ema_12",      // 2
    "ema_26",      // 3
    "macd_dif",    // 4
    "rsi_14",      // 5
    "kdj_k",       // 6
    "boll_up",     // 7
    "boll_low",    // 8
    "momentum_20", // 9
    "volatility_20", // 10
    "turnover",    // 11
    "placeholder", // 12
];

/// 计算 13 个因子所需的最少 K 线数。
pub const MIN_BARS: usize = 30;

/// 版本信息。
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abi_version_is_supported() {
        // ABI 版本不一致时必须拒绝，不能静默继续（M-2）
        assert_eq!(ffi::Kernel::abi_version(), 1, "native ABI 版本不匹配");
    }

    #[test]
    fn native_selftest_passes() {
        ffi::Kernel::selftest().expect("native 层自检失败");
    }
}
