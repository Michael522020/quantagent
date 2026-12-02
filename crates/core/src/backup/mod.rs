//! 备份与恢复。
//!
//! 三类数据的策略不同（PRD FR-6.5）：
//!   - 审计库：热备，必须完整备份（不可重建）
//!   - 账本快照：按日备份（含持仓与成本）
//!   - 行情缓存：可重建，无需备份（由数据源重新拉取）

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackupKind {
    /// 审计库（不可重建，必须热备）
    Audit,
    /// 账本快照
    Ledger,
    /// 行情缓存（可重建，仅记录位置，不备份内容）
    Cache,
}

impl BackupKind {
    pub fn label(&self) -> &'static str {
        match self {
            BackupKind::Audit => "审计库",
            BackupKind::Ledger => "账本快照",
            BackupKind::Cache => "行情缓存",
        }
    }

    /// 是否必须备份内容。
    pub fn must_backup_content(&self) -> bool {
        match self {
            BackupKind::Audit | BackupKind::Ledger => true,
            BackupKind::Cache => false, // 可重建
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupManifest {
    pub version: u32,
    pub created_at: String,
    pub items: Vec<BackupItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupItem {
    pub kind: BackupKind,
    /// 原始文件路径（相对备份根）
    pub path: String,
    /// 字节数（缓存类为 0）
    pub bytes: u64,
}

/// 备份管理器。
pub struct BackupManager {
    root: PathBuf,
}

impl BackupManager {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// 执行备份。
    ///
    /// `sources` 列出各类数据源路径。缓存类只登记不复制。
    pub fn backup(
        &self,
        created_at: impl Into<String>,
        sources: &[(BackupKind, PathBuf)],
    ) -> Result<BackupManifest, String> {
        let stamp = created_at.into().replace([':', ' ', '-'], "");
        let dest_root = self.root.join(&stamp);
        fs::create_dir_all(&dest_root).map_err(|e| format!("创建备份目录失败：{e}"))?;

        let mut items = Vec::new();
        for (kind, src) in sources {
            if !kind.must_backup_content() {
                // 缓存可重建：只登记路径，不复制内容
                items.push(BackupItem {
                    kind: *kind,
                    path: src.to_string_lossy().to_string(),
                    bytes: 0,
                });
                continue;
            }
            if !src.exists() {
                return Err(format!("备份源不存在：{}", src.display()));
            }
            let data = fs::read(src).map_err(|e| format!("读取备份源失败：{e}"))?;
            let filename = src
                .file_name()
                .ok_or_else(|| "备份源无文件名".to_string())?
                .to_string_lossy();
            let dest = dest_root.join(filename.as_ref());
            fs::write(&dest, &data).map_err(|e| format!("写入备份失败：{e}"))?;
            items.push(BackupItem {
                kind: *kind,
                path: filename.to_string(),
                bytes: data.len() as u64,
            });
        }

        let manifest = BackupManifest {
            version: 1,
            created_at: stamp,
            items,
        };
        let manifest_path = dest_root.join("manifest.json");
        let json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
        fs::write(&manifest_path, json).map_err(|e| format!("写入清单失败：{e}"))?;
        Ok(manifest)
    }

    /// 恢复校验：检查备份清单与文件完整性。
    pub fn verify(&self, stamp: &str) -> Result<(), String> {
        let dir = self.root.join(stamp);
        let manifest_path = dir.join("manifest.json");
        let json = fs::read_to_string(&manifest_path).map_err(|e| format!("读取清单失败：{e}"))?;
        let manifest: BackupManifest = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        for item in &manifest.items {
            if !item.kind.must_backup_content() {
                continue; // 缓存可重建，不校验
            }
            let path = dir.join(&item.path);
            let meta = fs::metadata(&path).map_err(|e| format!("备份文件缺失：{e}"))?;
            if meta.len() != item.bytes {
                return Err(format!("备份文件 {} 大小不符", item.path));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("qa_backup_{name}_{}", std::process::id()));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn cache_is_not_backed_up() {
        assert!(!BackupKind::Cache.must_backup_content());
        assert!(BackupKind::Audit.must_backup_content());
        assert!(BackupKind::Ledger.must_backup_content());
    }

    #[test]
    fn backup_and_verify() {
        let dir = tmp_dir("verify");
        let audit = dir.join("audit.json");
        fs::write(&audit, b"{\"decision\":\"D-001\"}").unwrap();

        let mgr = BackupManager::new(dir.join("backups"));
        let manifest = mgr
            .backup("2026-12-01T10:00:00", &[(BackupKind::Audit, audit), (BackupKind::Cache, dir.join("cache.db"))])
            .unwrap();
        assert_eq!(manifest.items.len(), 2);
        // 缓存项 bytes=0
        assert!(manifest.items.iter().any(|i| i.kind == BackupKind::Cache && i.bytes == 0));
        // 校验通过
        assert!(mgr.verify(&manifest.created_at).is_ok());
        fs::remove_dir_all(&dir).ok();
    }
}
