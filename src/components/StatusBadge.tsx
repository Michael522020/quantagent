
export type StatusTone = "pass" | "warn" | "reject" | "info" | "ai";

/** 状态徽章：颜色 + 文字双重编码，不靠颜色单独传达语义 */
export function StatusBadge({ tone, children }: { tone: StatusTone; children: React.ReactNode }) {
  const cls: Record<StatusTone, string> = {
    pass: "badge-pass",
    warn: "badge-warn",
    reject: "badge-reject",
    info: "badge-info",
    ai: "badge-ai",
  };
  const glyph: Record<StatusTone, string> = {
    pass: "✓",
    warn: "!",
    reject: "×",
    info: "i",
    ai: "✦",
  };
  return (
    <span className={`badge ${cls[tone]}`}>
      <span aria-hidden="true">{glyph[tone]}</span> {children}
    </span>
  );
}
