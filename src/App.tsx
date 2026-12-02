import { useEffect, useState, type ComponentType } from "react";
import { DataView } from "./views/DataView";
import { FactorView } from "./views/FactorView";
import { BacktestView } from "./views/BacktestView";
import { DecisionView } from "./views/DecisionView";
import { RiskView } from "./views/RiskView";
import { ComplianceView } from "./views/ComplianceView";
import { SettingsView } from "./views/SettingsView";
import { isTauri, invoke } from "./ipc";

type ViewKey = "data" | "factor" | "backtest" | "decision" | "risk" | "compliance" | "settings";

const NAV: { key: ViewKey; label: string; icon: string }[] = [
  { key: "data", label: "数据", icon: "▤" },
  { key: "factor", label: "因子", icon: "◈" },
  { key: "backtest", label: "回测", icon: "◉" },
  { key: "decision", label: "决策", icon: "✦" },
  { key: "risk", label: "风控", icon: "⛨" },
  { key: "compliance", label: "合规", icon: "✓" },
  { key: "settings", label: "设置", icon: "⚙" },
];

const VIEWS: Record<ViewKey, ComponentType> = {
  data: DataView,
  factor: FactorView,
  backtest: BacktestView,
  decision: DecisionView,
  risk: RiskView,
  compliance: ComplianceView,
  settings: SettingsView,
};

export default function App() {
  const [active, setActive] = useState<ViewKey>("data");
  const [version, setVersion] = useState("—");
  useEffect(() => {
    invoke<string>("get_version").then(setVersion).catch(() => setVersion("0.1.0"));
  }, []);
  const ActiveView = VIEWS[active];

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark">量</div>
          <div>
            <div className="brand-name">量化智投终端</div>
            <div className="brand-ver num">v{version}</div>
          </div>
        </div>
        <nav className="nav">
          {NAV.map((item) => (
            <button
              key={item.key}
              className={`nav-item ${active === item.key ? "active" : ""}`}
              onClick={() => setActive(item.key)}
              aria-current={active === item.key ? "page" : undefined}
            >
              <span aria-hidden="true">{item.icon}</span>
              {item.label}
            </button>
          ))}
        </nav>
        <div className="sidebar-foot">
          <span className={`mode-dot ${isTauri() ? "live" : ""}`} />
          {isTauri() ? "桌面模式" : "演示模式"}
        </div>
      </aside>

      <main className="main">
        <ActiveView />
      </main>
    </div>
  );
}
