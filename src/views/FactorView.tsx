import { useState } from "react";
import { StatusBadge } from "../components/StatusBadge";

interface FactorRow {
  name: string;
  category: string;
  value: string;
  computable: boolean;
}

const factors: FactorRow[] = [
  { name: "ma_5", category: "技术", value: "1421.30", computable: true },
  { name: "ma_20", category: "技术", value: "1408.75", computable: true },
  { name: "rsi_14", category: "技术", value: "58.2", computable: true },
  { name: "volatility_20", category: "技术", value: "0.0214", computable: true },
  { name: "momentum_20", category: "技术", value: "0.0312", computable: true },
  { name: "研报评级", category: "舆情", value: "无数据", computable: false },
  { name: "公告事件", category: "舆情", value: "无数据", computable: false },
];

/** 因子视图：参数面板、因子预览、缺失标记（T-5.3 / AC-30） */
export function FactorView() {
  const [fast, setFast] = useState(5);
  const [slow, setSlow] = useState(20);
  const [symbol, setSymbol] = useState("sh600519");

  return (
    <div className="view">
      <div className="view-header">
        <h2>因子工作台</h2>
        <StatusBadge tone="ai">参数修改后即时预览</StatusBadge>
      </div>

      <div className="card param-panel">
        <label>
          标的
          <input value={symbol} onChange={(e) => setSymbol(e.target.value)} />
        </label>
        <label>
          快线周期
          <input
            className="num"
            type="number"
            value={fast}
            onChange={(e) => setFast(Number(e.target.value))}
          />
        </label>
        <label>
          慢线周期
          <input
            className="num"
            type="number"
            value={slow}
            onChange={(e) => setSlow(Number(e.target.value))}
          />
        </label>
      </div>

      <table className="data-table">
        <thead>
          <tr>
            <th>因子</th>
            <th>类别</th>
            <th className="num">当前值</th>
            <th>状态</th>
          </tr>
        </thead>
        <tbody>
          {factors.map((f) => (
            <tr key={f.name}>
              <td className="mono">{f.name}</td>
              <td>{f.category}</td>
              <td className={`num ${f.computable ? "" : "text-muted"}`}>{f.value}</td>
              <td>
                {f.computable ? (
                  <StatusBadge tone="pass">可用</StatusBadge>
                ) : (
                  <StatusBadge tone="warn">缺失</StatusBadge>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>

      <div className="info-strip">
        <StatusBadge tone="info">纪律</StatusBadge>
        <span>舆情因子缺失时跳过，不填 0——避免把「无数据」误当作「中性信号」。</span>
      </div>
    </div>
  );
}
