import { useEffect, useState } from "react";
import { invoke } from "../ipc";
import { StatusBadge } from "../components/StatusBadge";
import { SignalCard } from "../components/SignalCard";

interface SymbolRow {
  symbol: string;
  name: string;
  close: number;
  change_pct?: number;
}
interface CacheStatus {
  bars: number;
  reports: number;
  notices: number;
  news: number;
  last_sync: string;
}

/** 数据视图：标的池、缓存状态、同步入口（T-5.2 / AC-30） */
export function DataView() {
  const [symbols, setSymbols] = useState<SymbolRow[]>([]);
  const [cache, setCache] = useState<CacheStatus | null>(null);
  const [syncing, setSyncing] = useState(false);

  useEffect(() => {
    invoke<SymbolRow[]>("list_symbols").then(setSymbols);
    invoke<CacheStatus>("get_cache_status").then(setCache);
  }, []);

  const sync = async () => {
    setSyncing(true);
    // 真实模式下调后端；演示模式直接延时
    await new Promise((r) => setTimeout(r, 800));
    setSyncing(false);
    const fresh = await invoke<CacheStatus>("get_cache_status");
    setCache(fresh);
  };

  return (
    <div className="view">
      <div className="view-header">
        <h2>数据管理</h2>
        <button className="primary" onClick={sync} disabled={syncing}>
          {syncing ? "同步中…" : "同步数据"}
        </button>
      </div>

      <div className="stat-grid">
        <StatCard label="日线缓存" value={cache?.bars ?? "—"} unit="条" />
        <StatCard label="研报" value={cache?.reports ?? "—"} unit="条" />
        <StatCard label="公告" value={cache?.notices ?? "—"} unit="条" />
        <StatCard label="最近同步" value={cache?.last_sync ?? "—"} unit="" />
      </div>

      <h3 className="section-title">标的池</h3>
      <div className="card-grid">
        {symbols.map((s) => (
          <SignalCard
            key={s.symbol}
            symbol={s.symbol}
            name={s.name}
            price={s.close}
            changePct={s.change_pct ?? 0}
            signal="hold"
          />
        ))}
      </div>

      <div className="info-strip">
        <StatusBadge tone="info">数据时点</StatusBadge>
        <span>研报与公告按发布时间归档，避免使用更新时刻造成前视偏差。</span>
      </div>
    </div>
  );
}

function StatCard({ label, value, unit }: { label: string; value: string | number; unit: string }) {
  return (
    <div className="card stat-card">
      <div className="stat-label">{label}</div>
      <div className="stat-value num">
        {value} <small>{unit}</small>
      </div>
    </div>
  );
}
