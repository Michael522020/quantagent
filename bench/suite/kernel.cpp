/* ============================================================
 * 基准套件 —— C++ 数值实现
 * 算法与 pure.rs 中的 Rust 实现逐行等价（顺序、公式、精度路径一致）。
 * ============================================================ */
#include "kernel.h"
#include <cmath>
#include <cstring>

namespace {

// 因子输出顺序（与 Rust 侧一致）
// 0:MA5 1:MA20 2:EMA12 3:EMA26 4:MACD_DIF 5:RSI14
// 6:KDJ_K 7:BOLL_UP 8:BOLL_LOW 9:MOM20 10:VOL20 11:换手率 12:占位

inline double sma(const double* c, size_t n, size_t w) {
    double s = 0.0;
    for (size_t i = n - w; i < n; ++i) s += c[i];
    return s / (double)w;
}

inline double ema_series(const double* c, size_t n, size_t w) {
    double k = 2.0 / ((double)w + 1.0);
    double e = c[0];
    for (size_t i = 1; i < n; ++i) e = c[i] * k + e * (1.0 - k);
    return e;
}

inline double rsi(const double* c, size_t n, size_t w) {
    double g = 0.0, l = 0.0;
    for (size_t i = n - w; i < n; ++i) {
        double d = c[i] - c[i - 1];
        if (d > 0.0) g += d; else l -= d;
    }
    if (l == 0.0) return 100.0;
    return 100.0 - 100.0 / (1.0 + g / l);
}

inline double momentum(const double* c, size_t n, size_t w) {
    double old = c[n - w - 1], cur = c[n - 1];
    return (old != 0.0) ? (cur / old - 1.0) : 0.0;
}

inline double volatility(const double* c, size_t n, size_t w) {
    double m = 0.0;
    for (size_t i = n - w; i < n; ++i) m += c[i] / c[i - 1] - 1.0;
    m /= (double)w;
    double v = 0.0;
    for (size_t i = n - w; i < n; ++i) {
        double d = (c[i] / c[i - 1] - 1.0) - m;
        v += d * d;
    }
    v /= (double)(w - 1);
    return std::sqrt(v);
}

inline void kdj(const double* h, const double* l, const double* c, size_t n, size_t w, double* out) {
    double hi = h[n - w], lo = l[n - w];
    for (size_t i = n - w + 1; i < n; ++i) {
        if (h[i] > hi) hi = h[i];
        if (l[i] < lo) lo = l[i];
    }
    double cl = c[n - 1];
    out[0] = (hi == lo) ? 50.0 : (cl - lo) / (hi - lo) * 100.0;
}

inline void boll(const double* c, size_t n, size_t w, double* out) {
    double m = sma(c, n, w), v = 0.0;
    for (size_t i = n - w; i < n; ++i) { double d = c[i] - m; v += d * d; }
    v /= (double)w;
    double sd = std::sqrt(v);
    out[0] = m + 2.0 * sd;
    out[1] = m - 2.0 * sd;
}

} // namespace

extern "C" {

void bk_factors(const double* closes, const double* volumes,
                const double* highs, const double* lows,
                size_t n, double* out) {
    const double e12 = ema_series(closes, n, 12);
    const double e26 = ema_series(closes, n, 26);
    out[0] = sma(closes, n, 5);
    out[1] = sma(closes, n, 20);
    out[2] = e12;
    out[3] = e26;
    out[4] = e12 - e26;
    out[5] = rsi(closes, n, 14);
    kdj(highs, lows, closes, n, 9, &out[6]);
    boll(closes, n, 20, &out[7]);
    out[9] = momentum(closes, n, 20);
    out[10] = volatility(closes, n, 20);
    out[11] = volumes[n - 1];
    out[12] = 0.0;
}

void bk_zscore(double* v, size_t n) {
    if (n < 2) return;
    double mean = 0.0;
    for (size_t i = 0; i < n; ++i) mean += v[i];
    mean /= (double)n;
    double var = 0.0;
    for (size_t i = 0; i < n; ++i) { double d = v[i] - mean; var += d * d; }
    var /= (double)(n - 1);
    double sd = std::sqrt(var);
    if (sd == 0.0) return;
    double inv = 1.0 / sd;
    for (size_t i = 0; i < n; ++i) v[i] = (v[i] - mean) * inv;
}

void bk_cov_upper(const double* x, size_t n_rows, size_t n_cols, double* out) {
    // 列中心化 + 协方差
    double* means = (double*)__builtin_alloca(n_cols * sizeof(double));
    for (size_t a = 0; a < n_cols; ++a) {
        double s = 0.0;
        for (size_t r = 0; r < n_rows; ++r) s += x[r * n_cols + a];
        means[a] = s / (double)n_rows;
    }
    for (size_t a = 0; a < n_cols; ++a) {
        for (size_t b = a; b < n_cols; ++b) {
            double cov = 0.0;
            for (size_t r = 0; r < n_rows; ++r) {
                cov += (x[r * n_cols + a] - means[a]) * (x[r * n_cols + b] - means[b]);
            }
            cov /= (double)(n_rows - 1);
            out[a * n_cols - a * (a - 1) / 2 + (b - a)] = cov;
        }
    }
}

void bk_neutralize(double* factors, size_t n_f, size_t n_s) {
    if (n_f < 2 || n_s < 2) return;
    /* 用第 0 列（市值因子）作为解释变量，对第 1..n_f-1 列做一元中性化 */
    double* xs = (double*)__builtin_alloca(n_s * sizeof(double));
    for (size_t s = 0; s < n_s; ++s) xs[s] = factors[s];   /* 列 0 */

    double mx = 0.0;
    for (size_t s = 0; s < n_s; ++s) mx += xs[s];
    mx /= (double)n_s;

    double vx = 0.0;
    for (size_t s = 0; s < n_s; ++s) { double d = xs[s] - mx; vx += d * d; }
    vx /= (double)(n_s - 1);
    if (vx == 0.0) return;

    for (size_t f = 1; f < n_f; ++f) {
        const double* y = factors + f * n_s;
        double my = 0.0;
        for (size_t s = 0; s < n_s; ++s) my += y[s];
        my /= (double)n_s;

        double cxy = 0.0;
        for (size_t s = 0; s < n_s; ++s) cxy += (xs[s] - mx) * (y[s] - my);
        cxy /= (double)(n_s - 1);

        double beta = cxy / vx;
        for (size_t s = 0; s < n_s; ++s) {
            factors[f * n_s + s] = y[s] - beta * (xs[s] - mx);
        }
    }
}

void bk_decision_chain(const double* closes, const size_t* offsets,
                        size_t n_sym, size_t window, int* signals) {
    for (size_t s = 0; s < n_sym; ++s) {
        const size_t b = offsets[s], e = offsets[s + 1];
        const size_t n = e - b;
        if (n < 30) { signals[s] = 0; continue; }
        double f[13];
        /* 仅用收盘价与成交量构造 highs/lows 的近似，保证与 Rust 侧一致 */
        bk_factors(closes + b, closes + b, closes + b, closes + b, n, f);
        double ma_fast = f[0], ma_slow = f[1], dif = f[4], r = f[5];
        if (ma_fast > ma_slow && dif > 0.0 && r < 70.0) signals[s] = 1;
        else if (ma_fast < ma_slow && dif < 0.0 && r > 30.0) signals[s] = -1;
        else signals[s] = 0;
    }
}

} // extern "C"
