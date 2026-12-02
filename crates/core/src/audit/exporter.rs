//! 审计包导出：支持断点续导。
//!
//! 纪律：大批量决策导出可能因中断失败，必须能从上次位置继续，
//! 不能每次从头重导（FR-6.4）。

use serde::Serialize;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

/// 导出进度检查点。
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct ExportCheckpoint {
    pub export_id: String,
    /// 已导出的决策 ID（最后一条）
    pub last_decision_id: Option<String>,
    /// 已导出条数
    pub exported: usize,
}

/// 断点续导的导出器。
pub struct AuditExporter<P: Fn(&str) -> Option<String>> {
    export_id: String,
    /// 决策 ID 列表（有序）
    decision_ids: Vec<String>,
    /// 写入一行 JSONL 的回调（返回该行内容）
    serialize: P,
}

impl<P: Fn(&str) -> Option<String>> AuditExporter<P> {
    pub fn new(export_id: impl Into<String>, decision_ids: Vec<String>, serialize: P) -> Self {
        Self {
            export_id: export_id.into(),
            decision_ids,
            serialize,
        }
    }

    /// 读取检查点（上次导出到哪）。
    pub fn load_checkpoint(path: &Path) -> Option<ExportCheckpoint> {
        if !path.exists() {
            return None;
        }
        let file = File::open(path).ok()?;
        let mut lines = BufReader::new(file).lines();
        // 检查点文件只有一行 JSON
        let line = lines.next()?.ok()?;
        serde_json::from_str(&line).ok()
    }

    /// 导出（从检查点续导）。
    ///
    /// 返回本次导出的条数。JSONL 追加写，检查点原子更新。
    pub fn export(&self, output: &Path, checkpoint_path: &Path) -> Result<usize, String> {
        let cp = Self::load_checkpoint(checkpoint_path).unwrap_or(ExportCheckpoint {
            export_id: self.export_id.clone(),
            last_decision_id: None,
            exported: 0,
        });

        // 找到续导起点
        let start = match &cp.last_decision_id {
            Some(last) => self
                .decision_ids
                .iter()
                .position(|id| id == last)
                .map(|i| i + 1)
                .unwrap_or(0),
            None => 0,
        };

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(output)
            .map_err(|e| format!("无法打开导出文件：{e}"))?;

        let mut count = 0usize;
        let mut last_id = cp.last_decision_id.clone();
        for id in &self.decision_ids[start..] {
            if let Some(line) = (self.serialize)(id) {
                writeln!(file, "{line}").map_err(|e| format!("写入失败：{e}"))?;
                count += 1;
                last_id = Some(id.clone());
            }
        }
        file.flush().map_err(|e| format!("刷新失败：{e}"))?;

        // 原子更新检查点（先写临时文件再 rename）
        let new_cp = ExportCheckpoint {
            export_id: self.export_id.clone(),
            last_decision_id: last_id,
            exported: cp.exported + count,
        };
        let tmp = checkpoint_path.with_extension("tmp");
        let mut f = File::create(&tmp).map_err(|e| format!("创建检查点失败：{e}"))?;
        let line = serde_json::to_string(&new_cp).map_err(|e| e.to_string())?;
        writeln!(f, "{line}").map_err(|e| e.to_string())?;
        f.flush().map_err(|e| e.to_string())?;
        drop(f);
        std::fs::rename(&tmp, checkpoint_path).map_err(|e| format!("更新检查点失败：{e}"))?;

        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp_dir(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("qa_export_{name}_{}", std::process::id()))
    }

    #[test]
    fn resume_from_checkpoint() {
        let dir = tmp_dir("resume");
        fs::create_dir_all(&dir).unwrap();
        let out = dir.join("audit.jsonl");
        let cp_path = dir.join("checkpoint.json");
        let ids: Vec<String> = (0..10).map(|i| format!("D-{i:03}")).collect();

        // 第一次导出：serialize 只处理前 4 条
        let e1 = AuditExporter::new("e1", ids.clone(), |id| {
            let n: usize = id[2..].parse().ok()?;
            if n < 4 { Some(format!("{{\"id\":\"{id}\"}}")) } else { None }
        });
        let n1 = e1.export(&out, &cp_path).unwrap();
        assert_eq!(n1, 4);

        // 第二次导出：处理剩余 6 条
        let e2 = AuditExporter::new("e1", ids, |id| {
            let n: usize = id[2..].parse().ok()?;
            if n >= 4 { Some(format!("{{\"id\":\"{id}\"}}")) } else { None }
        });
        let n2 = e2.export(&out, &cp_path).unwrap();
        assert_eq!(n2, 6);

        // 检查点反映总数
        let cp = AuditExporter::<fn(&str) -> Option<String>>::load_checkpoint(&cp_path).unwrap();
        assert_eq!(cp.exported, 10);
        fs::remove_dir_all(&dir).ok();
    }
}
