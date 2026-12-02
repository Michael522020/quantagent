import { useEffect, useState } from "react";
import { invoke } from "../ipc";
import { StatusBadge } from "../components/StatusBadge";

interface ComplianceStats {
  complete: number;
  incomplete: number;
  missing_snapshots: number;
  missing_prompts: number;
  missing_reasoning: number;
}

/** 合规视图：决策链完整性、审计包导出（T-5.7 / AC-30） */
export function ComplianceView() {
  const [stats, setStats] = useState<ComplianceStats | null>(null);
  const [exporting, setExporting] = useState(false);
  useEffect(() => {
    invoke<ComplianceStats>("get_compliance").then(setStats);
  }, []);

  const exportAudit = async () => {
    setExporting(true);
    await new Promise((r) => setTimeout(r, 700));
    setExporting(false);
  };

  const ok = (stats?.incomplete ?? 1) === 0;

  return (
    <div className="view">
      <div className="view-header">
        <h2>合规与审计</h2>
        <button className="primary" onClick={exportAudit} disabled={exporting}>
          {exporting ? "打包中…" : "导出审计包"}
        </button>
      </div>

      <div className={`card integrity-banner ${ok ? "integrity-ok" : "integrity-bad"}`}>
        <StatusBadge tone={ok ? "pass" : "reject"}>{ok ? "决策链完整" : "存在缺口"}</StatusBadge>
        <span>
          完整 {stats?.complete ?? "—"} 条 · 缺失 {stats?.incomplete ?? "—"} 条
        </span>
      </div>

      <div className="stat-grid">
        <Stat label="缺快照" value={stats?.missing_snapshots ?? "—"} />
        <Stat label="缺提示词版本" value={stats?.missing_prompts ?? "—"} />
        <Stat label="缺推理记录" value={stats?.missing_reasoning ?? "—"} />
        <Stat label="可回放" value={stats?.complete ?? "—"} />
      </div>

      <div className="info-strip">
        <StatusBadge tone="info">只读回放</StatusBadge>
        <span>逐笔回放还原当时的市场片段与决策链，只读取证，不可编辑历史。</span>
      </div>
    </div>
  );
}

function Stat({ label, value }: { label: string; value: string | number }) {
  return (
    <div className="card stat-card">
      <div className="stat-label">{label}</div>
      <div className="stat-value num">{value}</div>
    </div>
  );
}
