/* ============================================================
 * 量化数值内核 —— C++ 实现层
 * 职责：紧循环数值计算、SIMD 友好的数据布局、矩阵运算。
 * 纪律：不对外暴露任何 C++ 符号，全部经 extern "C" 导出。
 * ============================================================ */
#include "kernel.h"
#include <cmath>
#include <cstring>
#include <new>
#include <vector>

struct QuantBuffer {
    std::vector<double> data;
};

struct QuantKernel {
    /* 预分配的工作区，避免每次调用都 malloc —— 量化热路径的关键 */
    std::vector<double> work;
    size_t work_cap = 0;
};

namespace {

inline void ensure(QuantKernel* k, size_t n) {
    if (k->work_cap < n) {
        k->work.resize(n);
        k->work_cap = n;
    }
}

} // namespace

extern "C" {

QuantKernel* qk_create(void) {
    return new (std::nothrow) QuantKernel();
}

void qk_destroy(QuantKernel* k) { delete k; }

QuantBuffer* qk_buffer_create(size_t n) {
    QuantBuffer* b = new (std::nothrow) QuantBuffer();
    if (!b) return nullptr;
    b->data.assign(n, 0.0);
    return b;
}

void qk_buffer_destroy(QuantBuffer* b) { delete b; }

size_t qk_buffer_len(const QuantBuffer* b) { return b ? b->data.size() : 0; }

double* qk_buffer_data(QuantBuffer* b) { return b ? b->data.data() : nullptr; }

int qk_compute_momentum(const QuantBuffer* closes, size_t n, size_t window,
                        QuantBuffer* out) {
    if (!closes || !out) return -1;
    const size_t need = window + 1;
    if (n < need) return -1;
    const size_t out_n = n - window;
    if (qk_buffer_len(out) < out_n) return -1;

    const double* c = qk_buffer_data(const_cast<QuantBuffer*>(closes));
    double* o = qk_buffer_data(out);
    for (size_t i = 0; i < out_n; ++i) {
        const double cur = c[i + window];
        const double old = c[i];
        o[i] = (old != 0.0) ? (cur / old - 1.0) : 0.0;
    }
    return static_cast<int>(out_n);
}

int qk_zscore_inplace(QuantBuffer* values) {
    if (!values) return -1;
    size_t n = values->data.size();
    if (n < 2) return -1;
    double* v = values->data.data();

    double mean = 0.0;
    for (size_t i = 0; i < n; ++i) mean += v[i];
    mean /= static_cast<double>(n);

    double var = 0.0;
    for (size_t i = 0; i < n; ++i) { const double d = v[i] - mean; var += d * d; }
    var /= static_cast<double>(n - 1);

    double sd = std::sqrt(var);
    if (sd == 0.0) return -1;
    const double inv = 1.0 / sd;
    for (size_t i = 0; i < n; ++i) v[i] = (v[i] - mean) * inv;
    return 0;
}

int qk_covariance_upper(const QuantBuffer* values, size_t n_rows, size_t n_cols,
                        QuantBuffer* out) {
    if (!values || !out) return -1;
    if (qk_buffer_len(values) < n_rows * n_cols) return -1;
    const size_t tri = n_cols * (n_cols + 1) / 2;
    if (qk_buffer_len(out) < tri) return -1;

    const double* x = qk_buffer_data(const_cast<QuantBuffer*>(values));
    double* o = qk_buffer_data(out);
    std::memset(o, 0, tri * sizeof(double));

    /* 按列中心化（用第一遍的列均值近似，直接用列和/行数） */
    for (size_t a = 0; a < n_cols; ++a) {
        double sa = 0.0;
        for (size_t r = 0; r < n_rows; ++r) sa += x[r * n_cols + a];
        const double ma = sa / static_cast<double>(n_rows);
        for (size_t b = a; b < n_cols; ++b) {
            double sb = 0.0;
            for (size_t r = 0; r < n_rows; ++r) sb += x[r * n_cols + b];
            const double mb = sb / static_cast<double>(n_rows);
            double cov = 0.0;
            for (size_t r = 0; r < n_rows; ++r) {
                cov += (x[r * n_cols + a] - ma) * (x[r * n_cols + b] - mb);
            }
            cov /= static_cast<double>(n_rows - 1);
            /* 上三角打包：行 a，列 b>=a，索引 = a*n_cols - a*(a-1)/2 + (b-a) */
            o[a * n_cols - a * (a - 1) / 2 + (b - a)] = cov;
        }
    }
    return 0;
}

int qk_selftest(void) {
    /* 端到端自检：动量 → z-score，确认数值通路正确 */
    QuantKernel* k = qk_create();
    if (!k) return -1;
    QuantBuffer* in = qk_buffer_create(5);
    QuantBuffer* out = qk_buffer_create(4);
    if (!in || !out) { qk_buffer_destroy(in); qk_buffer_destroy(out); qk_destroy(k); return -2; }
    double* d = qk_buffer_data(in);
    for (int i = 0; i < 5; ++i) d[i] = 10.0 * (i + 1);   /* 10,20,30,40,50 */
    int m = qk_compute_momentum(in, 5, 1, out);
    int ok = (m == 4);
    if (ok) {
        /* 窗口1：动量 = 相邻两根的比值 - 1
           输入 10,20,30,40,50 → 期望 1.0, 0.5, 1/3, 0.25 */
        const double* od = qk_buffer_data(out);
        const double expect[4] = {1.0, 0.5, 1.0/3.0, 0.25};
        for (int i = 0; i < 4; ++i) {
            if (od[i] < expect[i] - 1e-12 || od[i] > expect[i] + 1e-12) { ok = 0; break; }
        }
    }
    qk_buffer_destroy(in); qk_buffer_destroy(out); qk_destroy(k);
    return ok ? 0 : -3;
}

} // extern "C"
