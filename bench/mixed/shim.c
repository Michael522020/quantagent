/* ============================================================
 * C ABI 转发层 —— 纯 C 实现
 * 职责：提供 ABI 稳定的薄转发 + 承担"零依赖"的纯 C 热路径。
 * 为什么这一层用 C：
 *   1. C ABI 是 Rust / C++ 之间唯一有明文规范保证的互操作约定；
 *      C++ ABI（itanium/MSVC）随编译器版本变化，不可跨工具链移植。
 *   2. 这一层将成为整个系统唯一需要 unsafe 的接缝，把它压到最薄。
 *   3. 纯 C 无异常、无 RTTI、无隐藏符号，可被任何语言静态链接。
 * ============================================================ */
#include "kernel.h"
#include <stdlib.h>
#include <string.h>

/* ---- 句柄的 C 侧表示：用不透明指针，不泄露 C++ 内部布局 ---- */

QuantKernel* qk_create(void);
void         qk_destroy(QuantKernel*);
QuantBuffer* qk_buffer_create(size_t);
void         qk_buffer_destroy(QuantBuffer*);
size_t       qk_buffer_len(const QuantBuffer*);
double*      qk_buffer_data(QuantBuffer*);
int          qk_compute_momentum(const QuantBuffer*, size_t, size_t, QuantBuffer*);
int          qk_zscore_inplace(QuantBuffer*);
int          qk_covariance_upper(const QuantBuffer*, size_t, size_t, QuantBuffer*);
int          qk_selftest(void);

/* ============================================================
 * 纯 C 热路径：动量的批量计算
 * 放在 C 层而非 C++ 层的原因：
 *   - 这段代码需要在 Rust 侧直接复用（避免二次 FFI 跳转）
 *   - 编译器对此循环的优化更直接（无虚表、无异常处理干扰）
 * ============================================================ */
void qk_momentum_batch_c(const double* closes,
                         const size_t* offsets,
                         size_t        n_symbols,
                         size_t        window,
                         double*       out) {
    size_t k = 0;
    for (size_t s = 0; s < n_symbols; ++s) {
        const size_t begin = offsets[s];
        const size_t end   = offsets[s + 1];
        if (end < begin + window + 1) { k += (end >= begin) ? (end - begin) : 0; continue; }
        const size_t cnt = end - begin - window;
        for (size_t i = 0; i < cnt; ++i) {
            const double cur = closes[begin + i + window];
            const double old = closes[begin + i];
            out[k + i] = (old != 0.0) ? (cur / old - 1.0) : 0.0;
        }
        k += cnt;
    }
}

/* 纯 C 的 z-score，供无需 C++ 运行时环境的场景使用 */
int qk_zscore_inplace_c(QuantBuffer* buf) {
    if (!buf) return -1;
    const size_t n = qk_buffer_len(buf);
    if (n < 2) return -1;
    double* v = qk_buffer_data(buf);
    double mean = 0.0;
    for (size_t i = 0; i < n; ++i) mean += v[i];
    mean /= (double)n;
    double var = 0.0;
    for (size_t i = 0; i < n; ++i) { const double d = v[i] - mean; var += d * d; }
    var /= (double)(n - 1);
    if (var <= 0.0) return -1;
    const double inv = 1.0 / (double)__builtin_sqrt(var);
    for (size_t i = 0; i < n; ++i) v[i] = (v[i] - mean) * inv;
    return 0;
}
