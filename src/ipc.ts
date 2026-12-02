/**
 * Tauri IPC 桥接层。
 *
 * 在 Tauri 窗口内走真实 invoke；在浏览器 dev 模式返回演示数据，
 * 这样前端可以在没有后端的情况下独立开发与验收。
 */

export const isTauri = (): boolean =>
  typeof (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== "undefined";

/** 调用后端命令。浏览器模式下由 demo 处理器接管。 */
export async function invoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (isTauri()) {
    // 用官方 API，避免与 Tauri 内部的 Window 类型声明冲突
    const { invoke: tauriInvoke } = await import("@tauri-apps/api/core");
    // 类型断言：不同 Tauri 2 小版本的 InvokeArgs 签名有差异
    const invokeFn = tauriInvoke as unknown as (c: string, a: Record<string, unknown>) => Promise<unknown>;
    return (await invokeFn(cmd, args)) as T;
  }
  return demoInvoke<T>(cmd, args);
}

/** 订阅后端事件（浏览器模式下返回空退订函数）。 */
export async function listen<T>(
  event: string,
  handler: (payload: T) => void
): Promise<() => void> {
  if (isTauri()) {
    const { listen } = await import("@tauri-apps/api/event");
    return listen<T>(event, (e) => handler(e.payload));
  }
  // 浏览器模式：不推送
  return () => {};
}

// ---------------- 浏览器演示数据 ----------------

function demoInvoke<T>(cmd: string, _args?: Record<string, unknown>): Promise<T> {
  const demo: Record<string, unknown> = {
    get_version: () => "0.1.0-演示模式",
    list_symbols: () => [
      { symbol: "sh600519", name: "贵州茅台", close: 1423.5, change_pct: 1.28 },
      { symbol: "sz000651", name: "格力电器", close: 42.16, change_pct: -0.61 },
      { symbol: "sh601318", name: "中国平安", close: 55.82, change_pct: 0.34 },
      { symbol: "sz300750", name: "宁德时代", close: 248.9, change_pct: 2.15 },
    ],
    get_cache_status: () => ({
      bars: 1240,
      reports: 41,
      notices: 40,
      news: 0,
      last_sync: "2026-12-01 09:30:00",
    }),
    get_equity_curve: () => {
      const pts = [];
      let v = 1000000;
      for (let i = 0; i < 30; i++) {
        v *= 1 + (Math.sin(i / 3) * 0.004 + 0.0006);
        pts.push({ date: `2026-11-${String(i + 1).padStart(2, "0")}`, equity: v, benchmark: 1000000 * (1 + i * 0.0004) });
      }
      return pts;
    },
    get_risk_stats: () => ({
      total: 128,
      rejected: 17,
      trimmed: 23,
      passed: 88,
      recent: [
        { time: "14:32:08", rule: "单笔金额上限", action: "拒绝", detail: "委托 13.2 万 > 上限 5 万" },
        { time: "14:18:45", rule: "单票仓位", action: "裁剪", detail: "1000 股 → 500 股" },
        { time: "13:55:12", rule: "T+1 约束", action: "拒绝", detail: "可卖 0 < 卖出 100" },
      ],
    }),
    get_decisions: () => [
      {
        id: "D-20261201-001",
        time: "14:35:20",
        symbol: "sh600519",
        side: "观望",
        confidence: 0.42,
        agents: [
          { role: "多头", view: "看涨", confidence: 0.68 },
          { role: "空头", view: "看跌", confidence: 0.51 },
          { role: "风控", view: "观望", confidence: 0.42 },
        ],
        reasoning: "多空置信度差 0.17 < 阈值 0.3，聚合为观望。引用：ma_5 上穿 ma_20，rsi_14 为 58.2。",
      },
    ],
    get_compliance: () => ({
      complete: 41,
      incomplete: 0,
      missing_snapshots: 0,
      missing_prompts: 0,
      missing_reasoning: 0,
    }),
  };
  const fn = demo[cmd];
  return Promise.resolve((typeof fn === "function" ? fn() : fn) as T);
}
