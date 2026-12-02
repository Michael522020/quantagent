/* ============================================================
 * 基准套件 ABI —— 纯 C 边界
 * 每个函数都有等价的 Rust 纯实现（pure.rs），算法完全一致，
 * 以确保测出的是「语言与调用开销」差异，而非算法差异。
 * ============================================================ */
#ifndef BENCH_KERNEL_H
#define BENCH_KERNEL_H
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

/* 单标的 240 根分钟线的 13 个因子一次算完
 * 输入：closes[240], volumes[240], high[240], low[240]
 * 输出：out[13]（顺序见 BENCH_FACTOR_* 宏）
 */
void bk_factors(const double* closes, const double* volumes,
                 const double* highs, const double* lows,
                 size_t n, double* out);

/* 横截面 z-score（就地） */
void bk_zscore(double* v, size_t n);

/* 因子中性化：y = x - beta * (市值因子)，beta 由协方差/方差比给出
 * 输入：factors[n_f * n_s]（列优先，每列一个因子）、n_s 个标的、n_f 个因子
 * 输出：adjusted[n_f * n_s]（就地修改 factors 副本）
 */
void bk_neutralize(double* factors, size_t n_f, size_t n_s);

/* 协方差矩阵上三角（对称，列中心化） */
void bk_cov_upper(const double* x, size_t n_rows, size_t n_cols, double* out);

/* 完整的全市场决策链路：因子 -> zscore -> 信号判定
 * 输入：closes[total_bars], offsets[n_sym+1], n_sym, window
 * 输出：signals[n_sym]（+1 买 / -1 卖 / 0 观望）
 */
void bk_decision_chain(const double* closes, const size_t* offsets,
                       size_t n_sym, size_t window, int* signals);

#ifdef __cplusplus
}
#endif
#endif
