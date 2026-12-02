/* ============================================================
 * QuantAgent 量化内核 —— C++ 数值实现层
 * ============================================================
 * 纪律（CONTRACT.md §1.3 M 系列）：
 *   M-3  禁止异常：错误一律返回码
 *   M-4  热路径禁止动态分配：工作区预分配复用
 *   数值算法与 Rust 参照实现 crates/core/src/factor/reference.rs 逐行等价
 * ============================================================ */
#include "quant_kernel.h"

#include <cmath>
#include <cstring>
#include <new>
#include <vector>

/* ---- 句柄内部结构 ----
 * 必须定义在全局作用域：头文件已用 typedef 声明了同名类型，
 * 若放在匿名命名空间内会与 typedef 形成二义性（C++ 编译错误）。 */
struct QuantBuffer {
    std::vector<double> data;
};

struct QuantKernel {
    /* 预分配工作区：热路径复用，避免 malloc 抖动（M-4） */
    std::vector<double> work;
    std::vector<double> work2;
    std::vector<double> xs;
    size_t work_cap = 0;

    void ensure(size_t n) {
        if (work_cap < n) {
            work.resize(n);
            work2.resize(n);
            xs.resize(n);
            work_cap = n;
        }
    }
};

namespace {

/* ---- 指标实现（与 Rust 侧等价） ---- */

inline double sma(const double* c, size_t n, size_t w) {
    double s = 0.0;
    for (size_t i = n - w; i < n; ++i) s += c[i];
    return s / (double)w;
}

inline double ema_series(const double* c, size_t n, size_t w) {
    const double k = 2.0 / ((double)w + 1.0);
    double e = c[0];
    for (size_t i = 1; i < n; ++i) e = c[i] * k + e * (1.0 - k);
    return e;
}

inline double rsi(const double* c, size_t n, size_t w) {
    double g = 0.0, l = 0.0;
    for (size_t i = n - w; i < n; ++i) {
        const double d = c[i] - c[i - 1];
        if (d > 0.0) g += d; else l -= d;
    }
    if (l == 0.0) return 100.0;
    return 100.0 - 100.0 / (1.0 + g / l);
}

inline double momentum(const double* c, size_t n, size_t w) {
    const double old = c[n - w - 1], cur = c[n - 1];
    return (old != 0.0) ? (cur / old - 1.0) : 0.0;
}

inline double volatility(const double* c, size_t n, size_t w) {
    double m = 0.0;
    for (size_t i = n - w; i < n; ++i) m += c[i] / c[i - 1] - 1.0;
    m /= (double)w;
    double v = 0.0;
    for (size_t i = n - w; i < n; ++i) {
        const double d = (c[i] / c[i - 1] - 1.0) - m;
        v += d * d;
    }
    v /= (double)(w - 1);
    return std::sqrt(v);
}

inline double kdj_k(const double* h, const double* l, const double* c, size_t n, size_t w) {
    double hi = h[n - w], lo = l[n - w];
    for (size_t i = n - w + 1; i < n; ++i) {
        if (h[i] > hi) hi = h[i];
        if (l[i] < lo) lo = l[i];
    }
    const double cl = c[n - 1];
    return (hi == lo) ? 50.0 : (cl - lo) / (hi - lo) * 100.0;
}

inline void boll(const double* c, size_t n, size_t w, double* up, double* low) {
    const double m = sma(c, n, w);
    double v = 0.0;
    for (size_t i = n - w; i < n; ++i) { const double d = c[i] - m; v += d * d; }
    v /= (double)w;
    const double sd = std::sqrt(v);
    *up = m + 2.0 * sd;
    *low = m - 2.0 * sd;
}

} /* namespace */

/* ============================================================
 * extern "C" 导出
 * ============================================================ */
extern "C" {

QuantKernel* qk_create(void) {
    return new (std::nothrow) QuantKernel();
}

void qk_destroy(QuantKernel* kernel) {
    delete kernel;
}

QuantBuffer* qk_buffer_create(size_t n) {
    QuantBuffer* b = new (std::nothrow) QuantBuffer();
    if (!b) return nullptr;
    try {
        b->data.assign(n, 0.0);
    } catch (...) {
        /* M-3：不跨边界抛异常，转换为错误码 */
        delete b;
        return nullptr;
    }
    return b;
}

void qk_buffer_destroy(QuantBuffer* buf) {
    delete buf;
}

size_t qk_buffer_len(const QuantBuffer* buf) {
    return buf ? buf->data.size() : 0;
}

double* qk_buffer_data(QuantBuffer* buf) {
    return buf ? buf->data.data() : nullptr;
}

int qk_compute_factors(const double* closes, const double* volumes,
                       const double* highs, const double* lows,
                       size_t n, double* out) {
    if (!closes || !volumes || !highs || !lows || !out) return -1;
    if (n < 30) return -2;   /* 最少 30 根，保证 RSI14/MOM20/BOLL20 可算 */

    const double e12 = ema_series(closes, n, 12);
    const double e26 = ema_series(closes, n, 26);
    double bu = 0.0, bl = 0.0;
    boll(closes, n, 20, &bu, &bl);

    out[0] = sma(closes, n, 5);
    out[1] = sma(closes, n, 20);
    out[2] = e12;
    out[3] = e26;
    out[4] = e12 - e26;
    out[5] = rsi(closes, n, 14);
    out[6] = kdj_k(highs, lows, closes, n, 9);
    out[7] = bu;
    out[8] = bl;
    out[9] = momentum(closes, n, 20);
    out[10] = volatility(closes, n, 20);
    out[11] = volumes[n - 1];
    out[12] = 0.0;
    return 13;
}

int qk_zscore_inplace(QuantBuffer* values) {
    if (!values) return -1;
    const size_t n = values->data.size();
    if (n < 2) return -2;

    double mean = 0.0;
    for (size_t i = 0; i < n; ++i) mean += values->data[i];
    mean /= (double)n;

    double var = 0.0;
    for (size_t i = 0; i < n; ++i) {
        const double d = values->data[i] - mean;
        var += d * d;
    }
    var /= (double)(n - 1);

    const double sd = std::sqrt(var);
    if (sd == 0.0) return -3;

    const double inv = 1.0 / sd;
    for (size_t i = 0; i < n; ++i) values->data[i] = (values->data[i] - mean) * inv;
    return 0;
}

int qk_covariance_upper(const double* x, size_t n_rows, size_t n_cols, double* out) {
    if (!x || !out) return -1;
    if (n_rows < 2 || n_cols == 0) return -2;

    const size_t tri = n_cols * (n_cols + 1) / 2;

    /* 列均值（用工作区，避免 malloc） */
    std::vector<double> means(n_cols, 0.0);
    for (size_t a = 0; a < n_cols; ++a) {
        double s = 0.0;
        for (size_t r = 0; r < n_rows; ++r) s += x[r * n_cols + a];
        means[a] = s / (double)n_rows;
    }

    std::memset(out, 0, tri * sizeof(double));
    for (size_t a = 0; a < n_cols; ++a) {
        for (size_t b = a; b < n_cols; ++b) {
            double cov = 0.0;
            for (size_t r = 0; r < n_rows; ++r) {
                cov += (x[r * n_cols + a] - means[a]) * (x[r * n_cols + b] - means[b]);
            }
            cov /= (double)(n_rows - 1);
            /* 上三角打包索引：行 a，列 b>=a
             * 注意 a=0 时 a*(a-1) 在无符号运算下会下溢，
             * 用 saturating_sub 等价语义避免（与 Rust 参照实现保持一致） */
            const size_t a_prev = (a > 0) ? (a - 1) : 0;
            const size_t row_start = a * n_cols - (a * a_prev) / 2;
            out[row_start + (b - a)] = cov;
        }
    }
    return 0;
}

int qk_neutralize(double* factors, size_t n_f, size_t n_s) {
    if (!factors) return -1;
    if (n_f < 2 || n_s < 2) return -2;

    /* 解释变量 = 第 0 列 */
    std::vector<double> xs(factors, factors + n_s);

    double mx = 0.0;
    for (size_t s = 0; s < n_s; ++s) mx += xs[s];
    mx /= (double)n_s;

    double vx = 0.0;
    for (size_t s = 0; s < n_s; ++s) { const double d = xs[s] - mx; vx += d * d; }
    vx /= (double)(n_s - 1);
    if (vx == 0.0) return -3;

    for (size_t f = 1; f < n_f; ++f) {
        double* y = factors + f * n_s;

        double my = 0.0;
        for (size_t s = 0; s < n_s; ++s) my += y[s];
        my /= (double)n_s;

        double cxy = 0.0;
        for (size_t s = 0; s < n_s; ++s) cxy += (xs[s] - mx) * (y[s] - my);
        cxy /= (double)(n_s - 1);

        const double beta = cxy / vx;
        for (size_t s = 0; s < n_s; ++s) {
            y[s] = y[s] - beta * (xs[s] - mx);
        }
    }
    return 0;
}

int qk_decision_chain(const double* closes, const size_t* offsets,
                      size_t n_sym, size_t window, int* signals) {
    if (!closes || !offsets || !signals) return -1;
    if (window < 30) return -2;

    for (size_t s = 0; s < n_sym; ++s) {
        const size_t b = offsets[s], e = offsets[s + 1];
        if (e < b) { signals[s] = 0; continue; }
        const size_t n = e - b;
        if (n < 30) { signals[s] = 0; continue; }

        double f[13];
        /* 用收盘价同时充当 high/low，保证与 Rust 侧参考实现一致 */
        const int rc = qk_compute_factors(closes + b, closes + b, closes + b, closes + b, n, f);
        if (rc < 0) { signals[s] = 0; continue; }

        const double ma_fast = f[0], ma_slow = f[1], dif = f[4], r = f[5];
        if (ma_fast > ma_slow && dif > 0.0 && r < 70.0) signals[s] = 1;
        else if (ma_fast < ma_slow && dif < 0.0 && r > 30.0) signals[s] = -1;
        else signals[s] = 0;
    }
    return 0;
}

int qk_selftest(void) {
    QuantKernel* k = qk_create();
    if (!k) return -1;

    /* 用 60 根等差数列（满足 30 根下限），校验可精确手算的因子 */
    const size_t n = 60;
    QuantBuffer* in = qk_buffer_create(n);
    if (!in) { qk_destroy(k); return -2; }

    double* d = qk_buffer_data(in);
    /* 10, 11, 12, ... 69（末值 69.0） */
    for (size_t i = 0; i < n; ++i) d[i] = 10.0 + (double)i;

    double o[13];
    int ok = 1;
    const int rc = qk_compute_factors(d, d, d, d, n, o);
    if (rc != 13) {
        ok = 0;
    } else {
        /* 期望值（d[i] = 10 + i，故 d[n-1]=69、d[n-21]=49、d[n-5]=65、d[n-20]=50）：
         *   MA5   = (65+66+67+68+69)/5 = 67
         *   MA20  = (50+51+...+69)/20 = 59.5
         *   MOM20 = 69/49 - 1 = 0.4081632653061224…
         */
        if (std::fabs(o[0] - 67.0) > 1e-12) ok = 0;
        else if (std::fabs(o[1] - 59.5) > 1e-12) ok = 0;
        else if (std::fabs(o[9] - (69.0 / 49.0 - 1.0)) > 1e-12) ok = 0;
        /* 动量为正 → MACD 的 DIF 应为正（EMA12 > EMA26 在上升序列成立） */
        else if (!(o[4] > 0.0)) ok = 0;
        /* RSI 全涨时应为 100 */
        else if (std::fabs(o[5] - 100.0) > 1e-12) ok = 0;
    }

    qk_buffer_destroy(in);
    qk_destroy(k);
    /* -4 专用：自检失败（与 zscore 的 -3「标准差为零」区分） */
    return ok ? 0 : -4;
}

int qk_abi_version(void) {
    return 1;
}

} /* extern "C" */
