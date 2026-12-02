/* ============================================================
 * 量化数值内核 —— C ABI 边界层
 * 这一层是 Rust / C / C++ 三方唯一交汇的地方。
 * 原则：只暴露基础类型 + 不透明句柄，绝不暴露 C++ 类/STL 容器。
 * ============================================================ */
#ifndef QUANT_KERNEL_H
#define QUANT_KERNEL_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* 不透明句柄：实现细节留在 C++ 侧，调用方无从依赖其布局 */
typedef struct QuantKernel QuantKernel;

/* 缓冲区句柄：跨语言传递连续 f64 数组，避免所有权歧义 */
typedef struct QuantBuffer QuantBuffer;

QuantKernel*  qk_create(void);
void          qk_destroy(QuantKernel* k);

/* 分配一个 n 元素的 f64 缓冲区（零初始化） */
QuantBuffer*  qk_buffer_create(size_t n);
void          qk_buffer_destroy(QuantBuffer* b);
size_t        qk_buffer_len(const QuantBuffer* b);
double*       qk_buffer_data(QuantBuffer* b);

/* 因子计算：写入 out[out_len]，返回实际写入数；-1 表示参数错误 */
int qk_compute_momentum(const QuantBuffer* closes, size_t n, size_t window,
                         QuantBuffer* out);

/* 横截面 z-score：就地标准化 */
int qk_zscore_inplace(QuantBuffer* values);

/* 协方差矩阵（上三角打包），用于因子中性化 */
int qk_covariance_upper(const QuantBuffer* values, size_t n_rows, size_t n_cols,
                         QuantBuffer* out);

/* 运行时自检：确认三语言协同通路可用 */
int qk_selftest(void);

#ifdef __cplusplus
}
#endif
#endif /* QUANT_KERNEL_H */
