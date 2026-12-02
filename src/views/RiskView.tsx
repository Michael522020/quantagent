import { useEffect, useState } from "react";
import { invoke } from "../ipc";
import { StatusBadge } from "../components/StatusBadge";

interface RiskRecord {
  time: string;
  rule: string;
  action: string;
  detail: string;
}
interface RiskStats {
  total: number;
  rejected: number;
  trimmed: number;
  passed: number;
  recent: RiskRecord[];
}

/** 风控视图：拦截统计、拒绝记录详情（T-5.6 / AC-30） */
export function RiskView() {
  const [stats, setStats] = useState<RiskStats | null>(null);
  useEffect(() => {
    invoke<RiskStats>("get_risk_stats").then(setStats);
  }, []);

  return (
    <div className="view">
      <div className="view-header">
        <h2>风控闸门</h2>
        <StatusBadge tone="pass">八类闸门常驻，不可关闭</StatusBadge>
      </div>

      <div className="stat-grid">
        <Stat label="判定总数" value={stats?.total ?? "—"} />
        <Stat label="通过" value={stats?.passed ?? "—"} tone="pass" />
        <Stat label="裁剪" value={stats?.trimmed ?? "—"} tone="warn" />
        <Stat label="拒绝" value={stats?.rejected ?? "—"} tone="reject" />
      </div>

      <h3 className="section-title">最近判定</h3>
      <table className="data-table">
        <thead>
          <tr>
            <th>时间</th>
            <th>规则</th>
            <th>处置</th>
            <th>详情</th>
          </tr>
        </thead>
        <tbody>
          {(stats?.recent ?? []).map((r, i) => (
            <tr key={i}>
              <td className="num">{r.time}</td>
              <td>{r.rule}</td>
              <td>
                <StatusBadge tone={r.action === "拒绝" ? "reject" : r.action === "裁剪" ? "warn" : "pass"}>
                  {r.action}
                </StatusBadge>
              </td>
              <td className="text-secondary">{r.detail}</td>
            </tr>
          ))}
        </tbody>
      </table>

      <div className="info-strip">
        <StatusBadge tone="warn">阈值硬顶</StatusBadge>
        <span>单票仓位上限硬顶 50%，配置超限将拒绝启动，不会静默降级。</span>
      </div>
    </div>
  );
}

function Stat({ label, value, tone }: { label: string; value: string | number; tone?: "pass" | "warn" | "reject" }) {
  const cls = tone === "pass" ? "text-down" : tone === "reject" ? "text-up" : tone === "warn" ? "text-warning" : "";
  return (
    <div className="card stat-card">
      <div className="stat-label">{label}</div>
      <div className={`stat-value num ${cls}`}>{value}</div>
    </div>
  );
}
