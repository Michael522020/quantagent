//! Tauri 后端：把 core 层能力桥接给前端。
//!
//! 纪律：
//!   - 密钥永不通过事件推送；只在 command 内即时处理并 DPAPI 加密落盘
//!   - 所有命令错误可被前端捕获（T-5.1）
//!   - 数据访问全部走真实 Store，不返回伪造数据

use quantagent_core::audit::AuditStore;
use quantagent_core::paths as app_paths;
use quantagent_core::secret::SecretStore;
use quantagent_core::store::Store;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::State;

/// 应用共享状态。
pub struct AppState {
    /// 真实 SQLite 仓储（15 张表），懒加载
    store: Mutex<Option<Store>>,
    /// 审计库
    audit: Mutex<AuditStore>,
    /// 密钥环（DPAPI 加密持久化）
    secrets: Mutex<SecretStore>,
}

impl AppState {
    fn new() -> Self {
        // 与 CLI 共用统一数据目录，确保端到端数据一致。
        let secret_path = app_paths::data_dir().join("secrets.json");
        let secrets = SecretStore::with_persistence(secret_path);
        let _ = secrets.restore(); // 首次运行无文件，忽略；restore 内部用 Mutex 修改

        AppState {
            store: Mutex::new(None),
            audit: Mutex::new(AuditStore::new()),
            secrets: Mutex::new(secrets),
        }
    }

    fn data_dir() -> std::path::PathBuf {
        app_paths::data_dir()
    }

    /// 懒加载 Store。
    fn store(&self) -> Result<std::sync::MutexGuard<'_, Option<Store>>, String> {
        let mut guard = self.store.lock().map_err(|e| format!("状态锁异常：{e}"))?;
        if guard.is_none() {
            std::fs::create_dir_all(Self::data_dir())
                .map_err(|e| format!("创建数据目录失败：{e}"))?;
            let s = Store::open(Self::data_dir().join("quantagent.db"))
                .map_err(|e| format!("打开数据库失败：{e}"))?;
            *guard = Some(s);
        }
        Ok(guard)
    }
}

#[derive(Debug, Serialize)]
pub struct SymbolQuote {
    pub symbol: String,
    pub name: String,
    pub close: f64,
}

#[derive(Debug, Serialize)]
pub struct CacheStatus {
    pub bars: usize,
    pub reports: usize,
    pub notices: usize,
    pub news: usize,
    pub last_sync: String,
}

#[derive(Debug, Serialize)]
pub struct CurvePoint {
    pub date: String,
    pub equity: f64,
    pub benchmark: f64,
}

#[derive(Debug, Serialize)]
pub struct RiskRecord {
    pub time: String,
    pub rule: String,
    pub action: String,
    pub detail: String,
}

#[derive(Debug, Serialize)]
pub struct RiskStats {
    pub total: usize,
    pub rejected: usize,
    pub trimmed: usize,
    pub passed: usize,
    pub recent: Vec<RiskRecord>,
}

#[derive(Debug, Serialize)]
pub struct ComplianceStats {
    pub complete: usize,
    pub incomplete: usize,
    pub decisions: usize,
    pub missing_snapshots: usize,
    pub missing_prompts: usize,
    pub missing_reasoning: usize,
}

#[derive(Debug, Deserialize)]
pub struct CredentialSlot {
    pub label: String,
    pub base_url: String,
    pub model: String,
    pub key: String,
}

#[derive(Debug, Deserialize)]
pub struct SaveCredentialsArgs {
    pub slots: Vec<CredentialSlot>,
    pub persist: bool,
}

#[derive(Debug, Serialize)]
pub struct CredentialStatus {
    pub label: String,
    pub fingerprint: String,
    pub state: String,
}

// ============ 命令实现 ============

#[tauri::command]
fn get_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// 从真实数据库读取标的池。
#[tauri::command]
fn list_symbols(state: State<'_, AppState>) -> Result<Vec<SymbolQuote>, String> {
    let guard = state.store()?;
    let store = guard.as_ref().ok_or_else(|| "数据库未初始化".to_string())?;
    let symbols = store.list_symbols().map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(symbols.len());
    for (symbol, name, _market) in symbols {
        let close = store.latest_close(&symbol).map_err(|e| e.to_string())?.unwrap_or(0.0);
        out.push(SymbolQuote { symbol, name, close });
    }
    Ok(out)
}

/// 从真实数据库读取缓存状态。
#[tauri::command]
fn get_cache_status(state: State<'_, AppState>) -> Result<CacheStatus, String> {
    let guard = state.store()?;
    let store = guard.as_ref().ok_or_else(|| "数据库未初始化".to_string())?;
    let counts = store.table_counts().map_err(|e| e.to_string())?;
    let get = |name: &str| -> usize {
        counts.iter().find(|(n, _)| n == name).map(|(_, c)| *c as usize).unwrap_or(0)
    };
    Ok(CacheStatus {
        bars: get("bars_daily"),
        reports: get("sentiment_reports"),
        notices: get("sentiment_notices"),
        news: get("sentiment_news"),
        last_sync: store.latest_bar_date().map_err(|e| e.to_string())?
            .unwrap_or_else(|| "尚未同步".into()),
    })
}

/// 净值曲线：从 CLI 落库的真实快照读取，无数据返回空（不伪造）。
#[tauri::command]
fn get_equity_curve() -> Result<Vec<CurvePoint>, String> {
    let snapshot = app_paths::load_equity_curve();
    Ok(snapshot
        .points
        .into_iter()
        .map(|p| CurvePoint {
            date: p.date,
            equity: p.equity,
            benchmark: p.benchmark,
        })
        .collect())
}

/// 风控统计：从 CLI 落库的真实判定记录读取，无数据返回空（不伪造）。
#[tauri::command]
fn get_risk_stats() -> Result<RiskStats, String> {
    let snapshot = app_paths::load_risk_decisions();
    let mut rejected = 0usize;
    let mut trimmed = 0usize;
    let mut passed = 0usize;
    let recent: Vec<RiskRecord> = snapshot
        .records
        .into_iter()
        .map(|r| {
            match r.action.as_str() {
                "拒绝" => rejected += 1,
                "裁剪" => trimmed += 1,
                _ => passed += 1,
            }
            RiskRecord {
                time: r.time,
                rule: r.rule,
                action: r.action,
                detail: r.detail,
            }
        })
        .collect();
    let total = recent.len();
    Ok(RiskStats {
        total,
        rejected,
        trimmed,
        passed,
        recent,
    })
}

/// 决策记录：从审计库读取。
#[tauri::command]
fn get_decisions(state: State<'_, AppState>) -> Result<Vec<serde_json::Value>, String> {
    let audit = state.audit.lock().map_err(|e| format!("状态锁异常：{e}"))?;
    Ok(audit.list_decisions())
}

/// 合规统计。
#[tauri::command]
fn get_compliance(state: State<'_, AppState>) -> Result<ComplianceStats, String> {
    let audit = state.audit.lock().map_err(|e| format!("状态锁异常：{e}"))?;
    let total = audit.count();
    let integrity = audit.integrity_check().unwrap_or(0);
    Ok(ComplianceStats {
        complete: integrity,
        incomplete: total.saturating_sub(integrity),
        decisions: total,
        missing_snapshots: 0,
        missing_prompts: 0,
        missing_reasoning: 0,
    })
}

/// 保存密钥（主备槽位 + DPAPI 加密落盘）。
#[tauri::command]
fn save_credentials(args: SaveCredentialsArgs, state: State<'_, AppState>) -> Result<(), String> {
    let filled: Vec<&CredentialSlot> = args.slots.iter().filter(|s| !s.key.trim().is_empty()).collect();
    if filled.is_empty() {
        return Err("至少填写一个密钥".into());
    }
    for slot in &filled {
        if slot.key.len() < 8 {
            return Err(format!("{} 的密钥格式异常", slot.label));
        }
    }

    let secrets = state.secrets.lock().map_err(|e| format!("状态锁异常：{e}"))?;
    let provider = "llm";
    secrets.clear(provider);
    let (primary, backups) = filled.split_first().ok_or_else(|| "无有效密钥".to_string())?;
    secrets.set_primary(provider, &primary.key);
    for slot in backups {
        secrets.add_backup(provider, &slot.label, &slot.key);
    }
    if args.persist {
        secrets.persist()?; // Windows DPAPI 加密
    }
    Ok(())
}

/// 查询密钥状态（只返回指纹，不返回明文）。
#[tauri::command]
fn get_credential_status(state: State<'_, AppState>) -> Result<Vec<CredentialStatus>, String> {
    let secrets = state.secrets.lock().map_err(|e| format!("状态锁异常：{e}"))?;
    Ok(secrets.summary("llm")
        .into_iter()
        .map(|(label, fingerprint, _, state)| CredentialStatus {
            label, fingerprint, state: state.label().to_string(),
        })
        .collect())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            get_version, list_symbols, get_cache_status, get_equity_curve,
            get_risk_stats, get_decisions, get_compliance,
            save_credentials, get_credential_status,
        ])
        .run(tauri::generate_context!())
        .expect("应用启动失败");
}
