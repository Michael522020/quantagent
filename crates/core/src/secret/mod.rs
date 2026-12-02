//! 密钥管理。
//!
//! 纪律：
//!   - **密钥由用户在软件运行时输入**，不硬编码、不随安装包分发
//!   - **主备密钥防灾**：主密钥失效（401）或限流（429）时自动切换到备用
//!   - **密钥永不明文落盘**：持久化时用 Windows DPAPI 加密（当前用户绑定）
//!   - **密钥永不进日志**：所有输出路径必须脱敏
//!
//! 槽位设计：一个 provider 下有多个「槽位」，槽位 0 为主、其余为备。
//! 调用时按槽位顺序尝试，失败自动降级。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// 密钥槽位状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlotState {
    /// 可用
    Ready,
    /// 认证失败（401）——该密钥无效，永久跳过
    Invalid,
    /// 限流（429）——临时不可用，可恢复
    RateLimited,
    /// 服务端错误（5xx）——临时不可用
    ServerError,
}

impl SlotState {
    /// 是否还可以尝试。
    pub fn is_usable(&self) -> bool {
        matches!(self, SlotState::Ready | SlotState::RateLimited | SlotState::ServerError)
    }

    /// 是否已永久失效。
    pub fn is_permanent(&self) -> bool {
        matches!(self, SlotState::Invalid)
    }

    pub fn label(&self) -> &'static str {
        match self {
            SlotState::Ready => "可用",
            SlotState::Invalid => "已失效",
            SlotState::RateLimited => "限流中",
            SlotState::ServerError => "服务端错误",
        }
    }
}

/// 一个密钥槽位。
#[derive(Clone)]
pub struct KeySlot {
    /// 槽位标识（如 "主" / "备用1"）
    pub label: String,
    /// 密钥明文（**不参与 Serialize/Deserialize**，避免误落盘）
    secret: String,
    /// 当前状态
    pub state: SlotState,
    /// 连续失败次数
    pub failure_count: u32,
}

impl std::fmt::Debug for KeySlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // **密钥绝不出现在 Debug 输出里**
        f.debug_struct("KeySlot")
            .field("label", &self.label)
            .field("secret", &"***")
            .field("state", &self.state)
            .field("failure_count", &self.failure_count)
            .finish()
    }
}

impl KeySlot {
    pub fn new(label: impl Into<String>, secret: impl Into<String>) -> Self {
        KeySlot {
            label: label.into(),
            secret: secret.into(),
            state: SlotState::Ready,
            failure_count: 0,
        }
    }

    /// 取密钥明文（仅供实际发请求时使用）。
    pub fn secret(&self) -> &str {
        &self.secret
    }

    /// 密钥指纹（用于界面显示与日志脱敏）——只暴露头尾各 4 位。
    pub fn fingerprint(&self) -> String {
        let s = self.secret.as_str();
        if s.len() <= 8 {
            "***".to_string()
        } else {
            format!("{}***{}", &s[..4], &s[s.len() - 4..])
        }
    }
}

/// 某个 provider 的密钥组。
#[derive(Debug, Clone)]
pub struct KeyRing {
    /// provider 名称（如 "deepseek" / "openai"）
    pub provider: String,
    /// 槽位（索引 0 为主）
    pub slots: Vec<KeySlot>,
    /// 当前应使用的槽位索引
    cursor: usize,
}

impl KeyRing {
    pub fn new(provider: impl Into<String>) -> Self {
        KeyRing {
            provider: provider.into(),
            slots: Vec::new(),
            cursor: 0,
        }
    }

    /// 添加一个备用槽位。
    pub fn add_slot(&mut self, label: impl Into<String>, secret: impl Into<String>) {
        self.slots.push(KeySlot::new(label, secret));
    }

    /// 可用槽位数量。
    pub fn usable_count(&self) -> usize {
        self.slots.iter().filter(|s| s.state.is_usable()).count()
    }

    /// 取下一个应当尝试的槽位（自动跳过失效的）。
    ///
    /// 返回 `None` 表示所有密钥都不可用。
    pub fn next_usable(&mut self) -> Option<usize> {
        if self.slots.is_empty() {
            return None;
        }
        let n = self.slots.len();
        for offset in 0..n {
            let idx = (self.cursor + offset) % n;
            if self.slots[idx].state.is_usable() {
                self.cursor = (idx + 1) % n;
                return Some(idx);
            }
        }
        None
    }

    /// 标记某槽位的失败状态。
    pub fn mark_failure(&mut self, idx: usize, state: SlotState) {
        if let Some(s) = self.slots.get_mut(idx) {
            s.state = state;
            s.failure_count += 1;
        }
    }

    /// 标记某槽位成功。
    pub fn mark_success(&mut self, idx: usize) {
        if let Some(s) = self.slots.get_mut(idx) {
            s.state = SlotState::Ready;
            s.failure_count = 0;
        }
    }

    /// 状态摘要（供界面显示，**不含密钥明文**）。
    pub fn summary(&self) -> Vec<(String, String, String, SlotState)> {
        self.slots
            .iter()
            .map(|s| {
                (
                    s.label.clone(),
                    s.fingerprint(),
                    s.state.label().to_string(),
                    s.state,
                )
            })
            .collect()
    }
}

/// 密钥存储。
///
/// 支持两种模式：
///   - **仅内存**（默认）：软件退出即失效，最安全
///   - **DPAPI 加密持久化**：仅限当前 Windows 用户可解密
pub struct SecretStore {
    rings: Arc<Mutex<BTreeMap<String, KeyRing>>>,
    persist_path: Option<std::path::PathBuf>,
}

impl Default for SecretStore {
    fn default() -> Self {
        SecretStore::in_memory()
    }
}

impl SecretStore {
    /// 仅内存存储（默认）。
    pub fn in_memory() -> Self {
        SecretStore {
            rings: Arc::new(Mutex::new(BTreeMap::new())),
            persist_path: None,
        }
    }

    /// 启用 DPAPI 加密持久化。
    pub fn with_persistence(path: impl Into<std::path::PathBuf>) -> Self {
        SecretStore {
            rings: Arc::new(Mutex::new(BTreeMap::new())),
            persist_path: Some(path.into()),
        }
    }

    /// 设置主密钥。
    pub fn set_primary(&self, provider: impl Into<String>, secret: impl Into<String>) {
        let mut rings = self.rings.lock().unwrap();
        let ring = rings
            .entry(provider.into())
            .or_insert_with(|| KeyRing::new("llm"));
        ring.slots.clear();
        ring.cursor = 0;
        ring.add_slot("主", secret);
    }

    /// 添加备用密钥（防灾）。
    pub fn add_backup(
        &self,
        provider: impl Into<String>,
        label: impl Into<String>,
        secret: impl Into<String>,
    ) {
        let mut rings = self.rings.lock().unwrap();
        let ring = rings
            .entry(provider.into())
            .or_insert_with(|| KeyRing::new("llm"));
        ring.add_slot(label, secret);
    }

    /// 移除某个 provider 的全部密钥。
    pub fn clear(&self, provider: &str) {
        let mut rings = self.rings.lock().unwrap();
        rings.remove(provider);
    }

    /// 清空全部密钥。
    pub fn clear_all(&self) {
        self.rings.lock().unwrap().clear();
    }

    /// 取下一个可用的（provider, 槽位索引, 密钥）。
    pub fn next_credential(&self, provider: &str) -> Option<(usize, String)> {
        let mut rings = self.rings.lock().unwrap();
        let ring = rings.get_mut(provider)?;
        let idx = ring.next_usable()?;
        let secret = ring.slots[idx].secret().to_string();
        Some((idx, secret))
    }

    /// 标记失败并返回下一个备用。
    ///
    /// 这是**防灾切换的核心**：主密钥 401 后立即换备用。
    pub fn fail_over(&self, provider: &str, idx: usize, state: SlotState) -> Option<(usize, String)> {
        {
            let mut rings = self.rings.lock().unwrap();
            if let Some(ring) = rings.get_mut(provider) {
                ring.mark_failure(idx, state);
            }
        }
        self.next_credential(provider)
    }

    /// 标记成功。
    pub fn mark_success(&self, provider: &str, idx: usize) {
        let mut rings = self.rings.lock().unwrap();
        if let Some(ring) = rings.get_mut(provider) {
            ring.mark_success(idx);
        }
    }

    /// 状态摘要（界面显示用，不含明文）。
    pub fn summary(&self, provider: &str) -> Vec<(String, String, String, SlotState)> {
        let rings = self.rings.lock().unwrap();
        rings
            .get(provider)
            .map(|r| r.summary())
            .unwrap_or_default()
    }

    /// 已配置的 provider 列表。
    pub fn providers(&self) -> Vec<String> {
        self.rings.lock().unwrap().keys().cloned().collect()
    }

    /// 是否有任何可用密钥。
    pub fn has_usable(&self, provider: &str) -> bool {
        self.rings
            .lock()
            .unwrap()
            .get(provider)
            .map(|r| r.usable_count() > 0)
            .unwrap_or(false)
    }

    /// 持久化（DPAPI 加密）。
    pub fn persist(&self) -> Result<(), String> {
        let Some(path) = &self.persist_path else {
            return Ok(()); // 未启用持久化
        };
        let rings = self.rings.lock().unwrap();

        #[derive(Serialize, Deserialize)]
        struct Entry {
            label: String,
            /// DPAPI 加密后的密文（base64）
            secret: String,
        }
        #[derive(Serialize, Deserialize, Default)]
        struct Payload {
            providers: BTreeMap<String, Vec<Entry>>,
        }

        let mut payload = Payload::default();
        for (name, ring) in rings.iter() {
            let mut entries = Vec::new();
            for slot in &ring.slots {
                let cipher = dpapi_encrypt(slot.secret())?;
                entries.push(Entry {
                    label: slot.label.clone(),
                    secret: cipher,
                });
            }
            payload.providers.insert(name.clone(), entries);
        }

        let json = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(path, json).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// 从 DPAPI 加密文件恢复。
    pub fn restore(&self) -> Result<(), String> {
        let Some(path) = &self.persist_path else {
            return Ok(());
        };
        if !path.exists() {
            return Ok(());
        }
        let json = std::fs::read_to_string(path).map_err(|e| e.to_string())?;

        #[derive(Serialize, Deserialize)]
        struct Entry {
            label: String,
            secret: String,
        }
        #[derive(Serialize, Deserialize, Default)]
        struct Payload {
            providers: BTreeMap<String, Vec<Entry>>,
        }

        let payload: Payload = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        let mut rings = self.rings.lock().unwrap();
        for (name, entries) in payload.providers {
            let mut ring = KeyRing::new(name.clone());
            for e in entries {
                let plain = dpapi_decrypt(&e.secret)?;
                ring.add_slot(e.label, plain);
            }
            rings.insert(name, ring);
        }
        Ok(())
    }
}

/// Windows DPAPI 绑定。
///
/// 直接链接 `crypt32.lib`，不引入额外依赖。
#[cfg(windows)]
mod dpapi {
    use std::ffi::c_void;

    /// DATA_BLOB 结构。
    #[repr(C)]
    pub struct DataBlob {
        pub cb_data: u32,
        pub pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *mut DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    /// 释放 DPAPI 分配的内存。
    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    /// DPAPI 加密。
    pub fn protect(plain: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
        let in_blob = DataBlob {
            cb_data: plain.len() as u32,
            pb_data: plain.as_ptr() as *mut u8,
        };
        let ent_blob = DataBlob {
            cb_data: entropy.len() as u32,
            pb_data: entropy.as_ptr() as *mut u8,
        };
        let mut out: DataBlob = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };

        let rc = unsafe {
            CryptProtectData(
                &in_blob,
                std::ptr::null(),
                &ent_blob,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if rc == 0 {
            return Err("DPAPI 加密失败".into());
        }
        let bytes = unsafe { std::slice::from_raw_parts(out.pb_data, out.cb_data as usize) }.to_vec();
        unsafe {
            LocalFree(out.pb_data as *mut c_void);
        }
        Ok(bytes)
    }

    /// DPAPI 解密。
    pub fn unprotect(data: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
        // DPAPI 解密会写入描述符，故此处需要可变
        let mut in_blob = DataBlob {
            cb_data: data.len() as u32,
            pb_data: data.as_ptr() as *mut u8,
        };
        let ent_blob = DataBlob {
            cb_data: entropy.len() as u32,
            pb_data: entropy.as_ptr() as *mut u8,
        };
        let mut out: DataBlob = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };

        let rc = unsafe {
            CryptUnprotectData(
                &mut in_blob,
                std::ptr::null_mut(),
                &ent_blob,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if rc == 0 {
            return Err("DPAPI 解密失败（可能不是同一 Windows 用户）".into());
        }
        let bytes = unsafe { std::slice::from_raw_parts(out.pb_data, out.cb_data as usize) }.to_vec();
        unsafe {
            LocalFree(out.pb_data as *mut c_void);
            if !out.pb_data.is_null() {
                // 若分配了描述符，一并释放
                LocalFree(std::ptr::null_mut());
            }
        }
        Ok(bytes)
    }
}

/// DPAPI 加密（仅限当前 Windows 用户）。
///
/// 非 Windows 平台或调用失败时返回错误——**不做降级的伪加密**，
/// 因为「看起来加密了」的假象比明文更危险。
#[cfg(windows)]
fn dpapi_encrypt(plain: &str) -> Result<String, String> {
    use base64::Engine;
    // 固定熵：绑定到应用名，不同应用无法互相解密
    let entropy = b"QuantAgent.SecretStore.v1";
    let cipher = dpapi::protect(plain.as_bytes(), entropy)?;
    Ok(base64::engine::general_purpose::STANDARD.encode(cipher))
}

/// DPAPI 解密。
#[cfg(windows)]
fn dpapi_decrypt(cipher_b64: &str) -> Result<String, String> {
    use base64::Engine;
    let entropy = b"QuantAgent.SecretStore.v1";
    let data = base64::engine::general_purpose::STANDARD
        .decode(cipher_b64)
        .map_err(|e| e.to_string())?;
    let plain = dpapi::unprotect(&data, entropy)?;
    String::from_utf8(plain).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn dpapi_encrypt(_plain: &str) -> Result<String, String> {
    Err("当前平台不支持 DPAPI，密钥仅能保存在内存中".into())
}

#[cfg(not(windows))]
fn dpapi_decrypt(_cipher: &str) -> Result<String, String> {
    Err("当前平台不支持 DPAPI".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_never_appears_in_debug_output() {
        let slot = KeySlot::new("主", "sk-supersecretkey123456");
        let debug = format!("{slot:?}");
        assert!(!debug.contains("supersecret"), "Debug 输出泄露了密钥：{debug}");
        assert!(debug.contains("***"));
    }

    #[test]
    fn fingerprint_shows_only_head_and_tail() {
        let slot = KeySlot::new("主", "sk-abcdefghijklmnop");
        let fp = slot.fingerprint();
        assert!(fp.starts_with("sk-a"));
        assert!(fp.ends_with("mnop"));
        assert!(!fp.contains("efghijkl"));
    }

    #[test]
    fn failover_switches_to_backup_on_invalid() {
        let store = SecretStore::in_memory();
        store.set_primary("deepseek", "sk-primary-key");
        store.add_backup("deepseek", "备用1", "sk-backup-key");

        let (idx, secret) = store.next_credential("deepseek").unwrap();
        assert_eq!(idx, 0);
        assert_eq!(secret, "sk-primary-key");

        // 主密钥 401 → 失效，自动切备用
        let (idx2, secret2) = store
            .fail_over("deepseek", idx, SlotState::Invalid)
            .expect("应切换到备用密钥");
        assert_eq!(idx2, 1);
        assert_eq!(secret2, "sk-backup-key");

        // 主密钥已永久失效，不应再被选中
        let (idx3, _) = store.next_credential("deepseek").unwrap();
        assert_eq!(idx3, 1, "失效的主密钥不应再被选中");
    }

    #[test]
    fn failover_cycles_through_multiple_backups() {
        let store = SecretStore::in_memory();
        store.set_primary("llm", "k0");
        store.add_backup("llm", "备1", "k1");
        store.add_backup("llm", "备2", "k2");

        let (i0, _) = store.next_credential("llm").unwrap();
        let (i1, _) = store.fail_over("llm", i0, SlotState::Invalid).unwrap();
        let (i2, _) = store.fail_over("llm", i1, SlotState::Invalid).unwrap();
        assert_eq!((i0, i1, i2), (0, 1, 2));

        // 全部失效后无可用
        let _ = store.fail_over("llm", i2, SlotState::Invalid);
        assert!(!store.has_usable("llm"));
        assert!(store.next_credential("llm").is_none());
    }

    #[test]
    fn rate_limited_slot_is_still_usable() {
        let store = SecretStore::in_memory();
        store.set_primary("llm", "k0");
        store.add_backup("llm", "备", "k1");

        let (i0, _) = store.next_credential("llm").unwrap();
        // 429 → 限流（临时），仍可重试
        let (i1, _) = store.fail_over("llm", i0, SlotState::RateLimited).unwrap();
        assert_eq!(i1, 1);

        // 限流状态恢复后仍算可用
        let summary = store.summary("llm");
        assert!(summary.iter().any(|(_, _, _, s)| *s == SlotState::RateLimited));
    }

    #[test]
    fn success_resets_failure_count() {
        let store = SecretStore::in_memory();
        store.set_primary("llm", "k0");
        let (idx, _) = store.next_credential("llm").unwrap();
        store.fail_over("llm", idx, SlotState::ServerError);
        store.mark_success("llm", idx);
        let summary = store.summary("llm");
        assert_eq!(summary[0].3, SlotState::Ready);
    }

    #[test]
    fn summary_never_contains_plaintext() {
        let store = SecretStore::in_memory();
        store.set_primary("llm", "sk-plaintextkey");
        let s = format!("{:?}", store.summary("llm"));
        assert!(!s.contains("plaintextkey"), "摘要泄露密钥：{s}");
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_roundtrip() {
        let plain = "sk-test-secret-12345";
        let cipher = dpapi_encrypt(plain).unwrap();
        assert!(!cipher.contains("secret"), "密文泄露明文：{cipher}");
        let back = dpapi_decrypt(&cipher).unwrap();
        assert_eq!(back, plain);
    }
}
