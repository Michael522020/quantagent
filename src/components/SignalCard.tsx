
export type Signal = "buy" | "sell" | "hold";

export interface SignalCardProps {
  symbol: string;
  name: string;
  price: number;
  changePct: number;
  signal: Signal;
  confidence?: number;
  reasoning?: string;
  aiPending?: boolean;
}

const signalMeta: Record<Signal, { label: string; glyph: string; cls: string }> = {
  buy: { label: "买入信号", glyph: "▲", cls: "up" },
  sell: { label: "卖出信号", glyph: "▼", cls: "down" },
  hold: { label: "观望", glyph: "—", cls: "flat" },
};

/**
 * 信号卡片。
 *
 * 纪律（AC-51）：
 *   - 涨跌双重编码：颜色 + 符号，色盲用户也能区分
 *   - AI 研判未就绪时显示占位态，不编造内容
 */
export function SignalCard({
  symbol,
  name,
  price,
  changePct,
  signal,
  confidence,
  reasoning,
  aiPending,
}: SignalCardProps) {
  const meta = signalMeta[signal];
  const pctCls = changePct > 0 ? "up" : changePct < 0 ? "down" : "flat";
  const sign = changePct > 0 ? "+" : "";

  return (
    <div className="card signal-card">
      <div className="signal-card-head">
        <div>
          <div className="symbol">{name}</div>
          <div className="symbol-code">{symbol}</div>
        </div>
        <div className={`signal-badge ${meta.cls}`}>
          <span aria-hidden="true">{meta.glyph}</span> {meta.label}
        </div>
      </div>

      <div className="signal-card-price">
        <span className="num price">{price.toFixed(2)}</span>
        <span className={`num change ${pctCls}`}>
          {sign}
          {changePct.toFixed(2)}%
        </span>
      </div>

      {confidence !== undefined && (
        <div className="confidence">
          <span>置信度</span>
          <div className="confidence-bar">
            <div className="confidence-fill" style={{ width: `${confidence * 100}%` }} />
          </div>
          <span className="num">{(confidence * 100).toFixed(0)}%</span>
        </div>
      )}

      <div className="reasoning ai-reasoning">
        {aiPending ? (
          <span className="ai-placeholder">研判生成中…</span>
        ) : reasoning ? (
          reasoning
        ) : (
          <span className="ai-placeholder">暂无研判</span>
        )}
      </div>
    </div>
  );
}
