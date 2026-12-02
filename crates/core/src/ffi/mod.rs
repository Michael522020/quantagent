//! C ABI 安全封装层。
//!
//! **这是整个系统唯一允许出现 `unsafe` 的位置**（`CONTRACT.md` §1.3 M-1）。
//! 业务模块只接触本模块导出的安全类型，不接触裸指针。
//!
//! 纪律：
//!   M-1  unsafe 仅限本模块
//!   M-6  每个 C/C++ 返回值都必须校验（长度、范围、错误码）

use std::ffi::{c_double, c_int};

/// 不透明句柄：C++ 侧的 `struct QuantKernel` / `struct QuantBuffer`。
///
/// 具体布局对 Rust 不可见——这正是 ABI 稳定的关键（M-2）。
#[repr(C)]
pub struct QuantKernelOpaque {
    _private: [u8; 0],
}

#[repr(C)]
pub struct QuantBufferOpaque {
    _private: [u8; 0],
}

extern "C" {
    // ---- C++ 层 ----
    fn qk_create() -> *mut QuantKernelOpaque;
    fn qk_destroy(kernel: *mut QuantKernelOpaque);
    fn qk_buffer_create(n: usize) -> *mut QuantBufferOpaque;
    fn qk_buffer_destroy(buf: *mut QuantBufferOpaque);
    // C ABI 契约的一部分（与 native/ 侧保持符号一致），Rust 侧暂未直接调用
    #[allow(dead_code)]
    fn qk_buffer_len(buf: *const QuantBufferOpaque) -> usize;
    fn qk_buffer_data(buf: *mut QuantBufferOpaque) -> *mut c_double;
    fn qk_compute_factors(
        closes: *const c_double,
        volumes: *const c_double,
        highs: *const c_double,
        lows: *const c_double,
        n: usize,
        out: *mut c_double,
    ) -> c_int;
    fn qk_zscore_inplace(values: *mut QuantBufferOpaque) -> c_int;
    fn qk_covariance_upper(
        x: *const c_double,
        n_rows: usize,
        n_cols: usize,
        out: *mut c_double,
    ) -> c_int;
    fn qk_neutralize(factors: *mut c_double, n_f: usize, n_s: usize) -> c_int;
    fn qk_decision_chain(
        closes: *const c_double,
        offsets: *const usize,
        n_sym: usize,
        window: usize,
        signals: *mut c_int,
    ) -> c_int;
    fn qk_selftest() -> c_int;
    fn qk_abi_version() -> c_int;

    // ---- 纯 C 热路径（M-5：由 C 层直接导出） ----
    fn qk_momentum_batch_c(
        closes: *const c_double,
        offsets: *const usize,
        n_sym: usize,
        window: usize,
        out: *mut c_double,
    ) -> usize;
    fn qk_zscore_inplace_c(values: *mut c_double, n: usize) -> c_int;
    fn qk_slope_c(x: *const c_double, y: *const c_double, n: usize, out_slope: *mut c_double) -> c_int;
}

/// 数值层返回的错误码。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KernelError {
    /// 参数错误（空指针、维度不合法）
    InvalidArgument = -1,
    /// 样本不足
    InsufficientData = -2,
    /// 标准差为 0，无法标准化
    ZeroVariance = -3,
    /// native 层自检失败
    SelfTestFailed = -4,
    /// 其他负值
    Unknown = -99,
    /// 分配失败
    AllocationFailed = -100,
}

impl KernelError {
    fn from_code(code: c_int) -> Self {
        match code {
            -1 => KernelError::InvalidArgument,
            -2 => KernelError::InsufficientData,
            -3 => KernelError::ZeroVariance,
            -4 => KernelError::SelfTestFailed,
            _ => KernelError::Unknown,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            KernelError::InvalidArgument => "参数错误",
            KernelError::InsufficientData => "样本不足",
            KernelError::ZeroVariance => "标准差为零",
            KernelError::SelfTestFailed => "native 层自检失败",
            KernelError::Unknown => "数值层未知错误",
            KernelError::AllocationFailed => "内存分配失败",
        }
    }
}

impl std::fmt::Display for KernelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "数值内核错误：{}", self.as_str())
    }
}

impl std::error::Error for KernelError {}

/// 内核上下文句柄。
pub struct Kernel(*mut QuantKernelOpaque);

// SAFETY: QuantKernel 内部状态由 native 层独占管理，句柄本身不共享可变状态，
// 跨线程移动是安全的（native 层不做线程局部缓存）。
unsafe impl Send for Kernel {}
unsafe impl Sync for Kernel {}

impl Kernel {
    /// 创建内核上下文。失败返回 `None`（native 侧分配失败）。
    pub fn new() -> Option<Self> {
        let p = unsafe { qk_create() };
        if p.is_null() {
            None
        } else {
            Some(Kernel(p))
        }
    }

    /// ABI 版本校验：主链据此拒绝不兼容的二进制。
    pub fn abi_version() -> i32 {
        unsafe { qk_abi_version() }
    }

    /// native 层端到端自检。
    pub fn selftest() -> Result<(), KernelError> {
        let code = unsafe { qk_selftest() };
        if code == 0 {
            Ok(())
        } else {
            Err(KernelError::from_code(code))
        }
    }

    /// 分配缓冲区。
    pub fn buffer(&self, n: usize) -> Option<Buffer> {
        let p = unsafe { qk_buffer_create(n) };
        if p.is_null() {
            None
        } else {
            Some(Buffer(p, n))
        }
    }
}

impl Drop for Kernel {
    fn drop(&mut self) {
        unsafe { qk_destroy(self.0) };
    }
}

/// 连续 f64 缓冲区。
pub struct Buffer(*mut QuantBufferOpaque, usize);

// SAFETY: 缓冲区所有权唯一，其内容只在本地使用。
unsafe impl Send for Buffer {}
unsafe impl Sync for Buffer {}

impl Buffer {
    pub fn len(&self) -> usize {
        self.1
    }

    pub fn is_empty(&self) -> bool {
        self.1 == 0
    }

    /// 只读视图。
    pub fn as_slice(&self) -> &[f64] {
        if self.1 == 0 {
            return &[];
        }
        unsafe { std::slice::from_raw_parts(qk_buffer_data(self.0), self.1) }
    }

    /// 可写视图。
    pub fn as_mut_slice(&mut self) -> &mut [f64] {
        if self.1 == 0 {
            return &mut [];
        }
        unsafe { std::slice::from_raw_parts_mut(qk_buffer_data(self.0), self.1) }
    }

    /// 写入切片（长度必须匹配）。
    pub fn copy_from_slice(&mut self, src: &[f64]) -> Result<(), KernelError> {
        if src.len() != self.1 {
            return Err(KernelError::InvalidArgument);
        }
        self.as_mut_slice().copy_from_slice(src);
        Ok(())
    }

    /// 因子计算（native C++ 层）。
    pub fn compute_factors(
        &self,
        closes: &[f64],
        volumes: &[f64],
        highs: &[f64],
        lows: &[f64],
        out: &mut [f64],
    ) -> Result<usize, KernelError> {
        let n = closes.len();
        if volumes.len() != n || highs.len() != n || lows.len() != n {
            return Err(KernelError::InvalidArgument);
        }
        if out.len() < 13 {
            return Err(KernelError::InvalidArgument);
        }
        let rc = unsafe {
            qk_compute_factors(
                closes.as_ptr(),
                volumes.as_ptr(),
                highs.as_ptr(),
                lows.as_ptr(),
                n,
                out.as_mut_ptr(),
            )
        };
        if rc < 0 {
            Err(KernelError::from_code(rc))
        } else {
            Ok(rc as usize)
        }
    }

    /// 就地 z-score（C++ 层）。
    pub fn zscore(&mut self) -> Result<(), KernelError> {
        let rc = unsafe { qk_zscore_inplace(self.0) };
        if rc == 0 {
            Ok(())
        } else {
            Err(KernelError::from_code(rc))
        }
    }

    /// 就地 z-score（纯 C 层，用于交叉验证）。
    pub fn zscore_c(&mut self) -> Result<(), KernelError> {
        let rc = unsafe { qk_zscore_inplace_c(qk_buffer_data(self.0), self.1) };
        if rc == 0 {
            Ok(())
        } else {
            Err(KernelError::from_code(rc))
        }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe { qk_buffer_destroy(self.0) };
    }
}

/// 协方差矩阵上三角（C++ 层）。
pub fn covariance_upper(x: &[f64], n_rows: usize, n_cols: usize) -> Result<Vec<f64>, KernelError> {
    if x.len() < n_rows * n_cols {
        return Err(KernelError::InvalidArgument);
    }
    let tri = n_cols * (n_cols + 1) / 2;
    let mut out = vec![0.0f64; tri];
    let rc = unsafe { qk_covariance_upper(x.as_ptr(), n_rows, n_cols, out.as_mut_ptr()) };
    if rc == 0 {
        Ok(out)
    } else {
        Err(KernelError::from_code(rc))
    }
}

/// 因子中性化（C++ 层，就地）。
pub fn neutralize(factors: &mut [f64], n_f: usize, n_s: usize) -> Result<(), KernelError> {
    if factors.len() < n_f * n_s {
        return Err(KernelError::InvalidArgument);
    }
    let rc = unsafe { qk_neutralize(factors.as_mut_ptr(), n_f, n_s) };
    if rc == 0 {
        Ok(())
    } else {
        Err(KernelError::from_code(rc))
    }
}

/// 全市场买卖点判定（C++ 层）。
pub fn decision_chain(
    closes: &[f64],
    offsets: &[usize],
    n_sym: usize,
    window: usize,
    signals: &mut [i32],
) -> Result<(), KernelError> {
    if signals.len() < n_sym || offsets.len() < n_sym + 1 {
        return Err(KernelError::InvalidArgument);
    }
    let rc = unsafe {
        qk_decision_chain(
            closes.as_ptr(),
            offsets.as_ptr(),
            n_sym,
            window,
            signals.as_mut_ptr(),
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(KernelError::from_code(rc))
    }
}

/// 批量动量（纯 C 热路径，M-5）。
pub fn momentum_batch(
    closes: &[f64],
    offsets: &[usize],
    n_sym: usize,
    window: usize,
    out: &mut [f64],
) -> Result<usize, KernelError> {
    if offsets.len() < n_sym + 1 {
        return Err(KernelError::InvalidArgument);
    }
    let written = unsafe {
        qk_momentum_batch_c(
            closes.as_ptr(),
            offsets.as_ptr(),
            n_sym,
            window,
            out.as_mut_ptr(),
        )
    };
    if written == usize::MAX {
        Err(KernelError::InvalidArgument)
    } else {
        Ok(written)
    }
}

/// 线性回归斜率（纯 C 热路径，IC 评估用）。
pub fn slope(x: &[f64], y: &[f64]) -> Result<f64, KernelError> {
    if x.len() != y.len() {
        return Err(KernelError::InvalidArgument);
    }
    let mut out = 0.0f64;
    let rc = unsafe { qk_slope_c(x.as_ptr(), y.as_ptr(), x.len(), &mut out) };
    if rc == 0 {
        Ok(out)
    } else {
        Err(KernelError::from_code(rc))
    }
}

/// z-score 标准化（C++ 路径，直接操作 Rust 切片）。
///
/// 走 C++ 层而非纯 C 层，是为了让「主路径」与 native 数值层一致；
/// 纯 C 路径仅用于交叉验证。
pub fn zscore_slice(values: &mut [f64]) -> Result<(), KernelError> {
    if values.is_empty() {
        return Err(KernelError::InsufficientData);
    }
    let kernel = Kernel::new().ok_or(KernelError::AllocationFailed)?;
    let mut buf = kernel.buffer(values.len()).ok_or(KernelError::AllocationFailed)?;
    buf.copy_from_slice(values).map_err(|_| KernelError::InvalidArgument)?;
    buf.zscore()?;
    values.copy_from_slice(buf.as_slice());
    Ok(())
}

/// z-score 标准化（纯 C 路径，用于与 C++ 路径交叉验证）。
pub fn zscore_slice_c(values: &mut [f64]) -> Result<(), KernelError> {
    if values.is_empty() {
        return Err(KernelError::InsufficientData);
    }
    let rc = unsafe { qk_zscore_inplace_c(values.as_mut_ptr(), values.len()) };
    if rc == 0 {
        Ok(())
    } else {
        Err(KernelError::from_code(rc))
    }
}
