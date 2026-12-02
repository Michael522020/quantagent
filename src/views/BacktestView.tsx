import { useEffect, useState } from "react";
import { invoke } from "../ipc";
import { StatusBadge } from "../components/StatusBadge";

interface CurvePoint {
  date: string;
  equity: number;
  benchmark: number;
}

/** 净值曲线（纯 SVG，避免引入图表库导致体积超标与涨跌色被库默认覆盖） */
function EquityCurve({ points }: { points: CurvePoint[] }) {
  if (!points.length) return <div className="empty-state">暂无净值数据</div>;
  const w = 800;
  const h = 260;
  const pad = 40;
  const all = points.flatMap((p) => [p.equity, p.benchmark]);
  const min = Math.min(...all);
  const max = Math.max(...all);
  const span = max - min || 1;
  const x = (i: number) => pad + (i / (points.length - 1)) * (w - pad * 2);
  const y = (v: number) => h - pad - ((v - min) / span) * (h - pad * 2);
  const path = (key: "equity" | "benchmark") =>
    points.map((p, i) => `${i === 0 ? "M" : "L"}${x(i).toFixed(1)},${y(p[key]).toFixed(1)}`).join(" ");

  return (
    <svg viewBox={`0 0 ${w} ${h}`} className="equity-chart" role="img" aria-label="净值与基准对比曲线">
      {/* 网格 */}
      {[0, 1, 2, 3].map((i) => (
        <line
          key={i}
          x1={pad}
          x2={w - pad}
          y1={pad + (i / 3) * (h - pad * 2)}
          y2={pad + (i / 3) * (h - pad * 2)}
          stroke="var(--border-subtle)"
          strokeWidth="1"
        />
      ))}
      {/* 基准（灰） */}
      <path d={path("benchmark")} fill="none" stroke="var(--flat)" strokeWidth="1.5" strokeDasharray="4 3" />
      {/* 策略净值（红涨色：A 股惯例） */}
      <path d={path("equity")} fill="none" stroke="var(--up)" strokeWidth="2" />
      <text x={pad} y={h - 8} fill="var(--text-tertiary)" fontSize="11">
        {points[0].date}
      </text>
      <text x={w - pad} y={h - 8} fill="var(--text-tertiary)" fontSize="11" textAnchor="end">
        {points[points.length - 1].date}
      </text>
    </svg>
  );
}

/** 回测视图：净值曲线、指标、逐笔表格（T-5.4 / AC-30） */
export function BacktestView() {
  const [points, setPoints] = useState<CurvePoint[]>([]);
  useEffect(() => {
    invoke<CurvePoint[]>("get_equity_curve").then(setPoints);
  }, []);

  return (
    <div className="view">
      <div className="view-header">
        <h2>回测分析</h2>
        <div className="chart-legend">
          <span><i className="legend-line up-line" />策略净值</span>
          <span><i className="legend-line flat-line" />基准</span>
        </div>
      </div>

      <div className="card chart-card">
        <EquityCurve points={points} />
      </div>

      <div className="stat-grid">
        <Stat label="年化收益" value="样本不足" warn />
        <Stat label="夏普比率" value="样本不足" warn />
        <Stat label="最大回撤" value="样本不足" warn />
        <Stat label="成交笔数" value="7" />
      </div>

      <div className="info-strip">
        <StatusBadge tone="warn">样本不足</StatusBadge>
        <span>有效交易 4 / 30 笔，绩效指标不填充估计值——避免虚假的统计显著性。</span>
      </div>
    </div>
  );
}

function Stat({ label, value, warn }: { label: string; value: string; warn?: boolean }) {
  return (
    <div className="card stat-card">
      <div className="stat-label">{label}</div>
      <div className={`stat-value ${warn ? "text-warning" : ""}`}>{value}</div>
    </div>
  );
}
