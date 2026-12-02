import { useEffect, useState } from "react";
import { invoke } from "../ipc";
import { StatusBadge } from "../components/StatusBadge";

interface AgentView {
  role: string;
  view: string;
  confidence: number;
}
interface Decision {
  id: string;
  time: string;
  symbol: string;
  side: string;
  confidence: number;
  agents: AgentView[];
  reasoning: string;
}

/** 决策监控视图：实时推理流、三 Agent 辩论、风控判定（T-5.5 / T-5.12） */
export function DecisionView() {
  const [decisions, setDecisions] = useState<Decision[]>([]);
  useEffect(() => {
    invoke<Decision[]>("get_decisions").then(setDecisions);
  }, []);

  return (
    <div className="view">
      <div className="view-header">
        <h2>决策监控</h2>
        <StatusBadge tone="ai">研判层</StatusBadge>
      </div>

      {decisions.map((d) => (
        <div className="card decision-card" key={d.id}>
          <div className="decision-head">
            <div>
              <span className="mono">{d.id}</span>
              <span className="text-muted"> · {d.time} · {d.symbol}</span>
            </div>
            <StatusBadge tone="info">{d.side}</StatusBadge>
          </div>

          <div className="agent-row">
            {d.agents.map((a) => (
              <div className="agent-chip" key={a.role}>
                <div className="agent-role">{a.role}</div>
                <div className="agent-view">{a.view}</div>
                <div className="num agent-conf">{(a.confidence * 100).toFixed(0)}%</div>
              </div>
            ))}
          </div>

          <div className="reasoning ai-reasoning">{d.reasoning}</div>

          <div className="decision-foot">
            <StatusBadge tone="pass">决策链完整</StatusBadge>
            <span className="text-muted">聚合置信度 <span className="num">{(d.confidence * 100).toFixed(0)}%</span></span>
          </div>
        </div>
      ))}
    </div>
  );
}
