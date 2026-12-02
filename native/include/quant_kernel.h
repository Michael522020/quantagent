/* ============================================================
 * QuantAgent 量化内核 —— 唯一 ABI 边界
 * ============================================================
 * 纪律（CONTRACT.md §1.3 M 系列）：
 *   M-2  只暴露基础类型与不透明句柄，绝不暴露 C++ 类 / STL 容器
 *   M-3  C++ 层禁止异常，错误一律用返回码表达
 *   M-4  热路径禁止动态分配，工作区预分配复用
 *   M-5  纯 C 热路径函数由 C 层直接导出
 * ============================================================ */
#ifndef QUANT_KERNEL_H
#define QUANT_KERNEL_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ---------------- 不透明句柄 ---------------- */

/* 内核上下文：持有预分配工作区（避免热路径 malloc） */
typedef struct QuantKernel QuantKernel;

/* 连续 f64 缓冲区：跨语言传递数据，避免所有权歧义 */
typedef struct QuantBuffer QuantBuffer;

/* ---------------- 生命周期 ---------------- */

/* 创建内核上下文。返回 NULL 表示内存不足。 */
QuantKernel* qk_create(void);
void         qk_destroy(QuantKernel* kernel);

/* 创建长度为 n 的零初始化 f64 缓冲区。返回 NULL 表示失败。 */
QuantBuffer* qk_buffer_create(size_t n);
void         qk_buffer_destroy(QuantBuffer* buf);

/* 缓冲区长度与数据指针。buf 为 NULL 时返回 0 / NULL。 */
size_t   qk_buffer_len(const QuantBuffer* buf);
double*  qk_buffer_data(QuantBuffer* buf);

/* ---------------- 因子计算 ---------------- */

/* 因子输出顺序（与 Rust 侧 FACTOR_LAYOUT 一致）：
 *  0 MA5        1 MA20       2 EMA12      3 EMA26
 *  4 MACD_DIF   5 RSI14      6 KDJ_K      7 BOLL_UP
 *  8 BOLL_LOW   9 MOM20      10 VOL20     11 TURNOVER
 * 12 PLACEHOLDER
 *
 * inputs: closes[n], volumes[n], highs[n], lows[n]
 * outputs: out[13]
 * 返回实际写入的因子个数；负值表示参数错误。
 */
int qk_compute_factors(const double* closes,
                       const double* volumes,
                       const double* highs,
                       const double* lows,
                       size_t n,
                       double* out);

/* ---------------- 横截面处理 ---------------- */

/* 就地 z-score 标准化。n < 2 或标准差为 0 时返回 -1 且不修改。 */
int qk_zscore_inplace(QuantBuffer* values);

/* ---------------- 矩阵运算 ---------------- */

/* 协方差矩阵上三角打包（对称矩阵，列中心化）。
 * 输入 x[n_rows * n_cols]（列优先），输出 out[n_cols*(n_cols+1)/2]。
 * 返回 0 成功，负值参数错误。 */
int qk_covariance_upper(const double* x, size_t n_rows, size_t n_cols, double* out);

/* 因子中性化：以第 0 列为解释变量，对第 1..n_f-1 列做一元中性化（就地）。
 * 返回 0 成功，负值参数错误。 */
int qk_neutralize(double* factors, size_t n_f, size_t n_s);

/* ---------------- 决策链路 ---------------- */

/* 全市场买卖点判定：
 *   closes[offsets[n_sym] .. offsets[n_sym+1]] 逐标的连续存放
 *   window 为回看窗口（须 >= 30）
 *   signals[i] 输出 +1 买 / -1 卖 / 0 观望
 * 返回 0 成功，负值参数错误。 */
int qk_decision_chain(const double* closes,
                      const size_t* offsets,
                      size_t n_sym,
                      size_t window,
                      int* signals);

/* ---------------- 纯 C 热路径（M-5：由 C 层直接导出，Rust 直接调用） ---------------- */

/* 批量动量：多标的连续存放的收盘价，offsets 界定各标的区间。
 * out 需容纳所有标的的 (len - window) 个结果。
 * 返回写入的元素总数；(size_t)-1 表示参数错误。 */
size_t qk_momentum_batch_c(const double* closes,
                           const size_t* offsets,
                           size_t n_sym,
                           size_t window,
                           double* out);

/* 纯 C z-score：就地标准化。返回 0 成功，-1 参数错误，-2 样本不足，-3 标准差为 0。 */
int qk_zscore_inplace_c(double* values, size_t n);

/* 纯 C 线性回归斜率（因子 IC 评估用）。返回 0 成功，负值参数错误。 */
int qk_slope_c(const double* x, const double* y, size_t n, double* out_slope);

/* ---------------- 自检 ---------------- */

/* 端到端自检：验证数值通路正确。返回 0 成功，负值表示失败。 */
int qk_selftest(void);

/* 返回 ABI 版本号，主链据此校验二进制兼容性。 */
int qk_abi_version(void);

#ifdef __cplusplus
}
#endif
#endif /* QUANT_KERNEL_H */
