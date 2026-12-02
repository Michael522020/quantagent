/* ============================================================
 * QuantAgent 量化内核 —— C ABI 接缝层
 * ============================================================
 * 职责：
 *   1. 提供 ABI 稳定的薄转发（本身不持有 C++ 对象）
 *   2. 承担纯 C 热路径：函数由本层直接导出，Rust 可直接调用，
 *      不必绕经 C++（M-5，避免二次 FFI 跳转）
 *
 * 纪律：纯 C11，无 C++ 特性，无异常，无动态分配。
 * ============================================================ */
#include "quant_kernel.h"

#include <math.h>
#include <string.h>

/* ---- C++ 层导出的符号（由 kernel/quant_kernel.cpp 提供） ---- */
extern QuantKernel* qk_create(void);
extern void         qk_destroy(QuantKernel*);
extern QuantBuffer* qk_buffer_create(size_t);
extern void         qk_buffer_destroy(QuantBuffer*);
extern size_t       qk_buffer_len(const QuantBuffer*);
extern double*      qk_buffer_data(QuantBuffer*);
extern int          qk_compute_factors(const double*, const double*, const double*, const double*, size_t, double*);
extern int          qk_zscore_inplace(QuantBuffer*);
extern int          qk_covariance_upper(const double*, size_t, size_t, double*);
extern int          qk_neutralize(double*, size_t, size_t);
extern int          qk_decision_chain(const double*, const size_t*, size_t, size_t, int*);
extern int          qk_selftest(void);
extern int          qk_abi_version(void);

/* ============================================================
 * 纯 C 热路径
 * ============================================================ */

/* 批量动量：多标的连续存放的收盘价，各标的长度由 offsets 界定。
 * out 必须有足够空间容纳所有标的的 (len - window) 个结果。
 * 返回写入的元素总数，负值表示参数错误。 */
size_t qk_momentum_batch_c(const double* closes,
                           const size_t* offsets,
                           size_t n_sym,
                           size_t window,
                           double* out) {
    if (!closes || !offsets || !out) return (size_t)-1;
    if (n_sym == 0 || window == 0) return 0;

    size_t written = 0;
    for (size_t s = 0; s < n_sym; ++s) {
        const size_t begin = offsets[s];
        const size_t end = offsets[s + 1];
        if (end < begin) continue;
        if (end - begin <= window) continue;   /* 数据不足，跳过 */

        const size_t cnt = end - begin - window;
        for (size_t i = 0; i < cnt; ++i) {
            const double cur = closes[begin + i + window];
            const double old = closes[begin + i];
            out[written + i] = (old != 0.0) ? (cur / old - 1.0) : 0.0;
        }
        written += cnt;
    }
    return written;
}

/* 纯 C z-score：就地标准化，不依赖 C++ 层。
 * 返回 0 成功，-1 参数错误，-2 样本不足，-3 标准差为 0。 */
int qk_zscore_inplace_c(double* values, size_t n) {
    if (!values) return -1;
    if (n < 2) return -2;

    double mean = 0.0;
    for (size_t i = 0; i < n; ++i) mean += values[i];
    mean /= (double)n;

    double var = 0.0;
    for (size_t i = 0; i < n; ++i) { const double d = values[i] - mean; var += d * d; }
    var /= (double)(n - 1);

    if (var <= 0.0) return -3;
    const double inv = 1.0 / sqrt(var);
    for (size_t i = 0; i < n; ++i) values[i] = (values[i] - mean) * inv;
    return 0;
}

/* 纯 C 线性回归斜率（用于 IC / 因子有效性评估）。
 * 返回 0 成功，负值参数错误。 */
int qk_slope_c(const double* x, const double* y, size_t n, double* out_slope) {
    if (!x || !y || !out_slope) return -1;
    if (n < 2) return -2;

    double mx = 0.0, my = 0.0;
    for (size_t i = 0; i < n; ++i) { mx += x[i]; my += y[i]; }
    mx /= (double)n; my /= (double)n;

    double sxy = 0.0, sxx = 0.0;
    for (size_t i = 0; i < n; ++i) {
        const double dx = x[i] - mx;
        sxy += dx * (y[i] - my);
        sxx += dx * dx;
    }
    if (sxx == 0.0) return -3;
    *out_slope = sxy / sxx;
    return 0;
}
