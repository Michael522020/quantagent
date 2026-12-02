import { useEffect, useState } from "react";
import { StatusBadge } from "../components/StatusBadge";
import { invoke } from "../ipc";

interface CredentialStatus {
  label: string;
  fingerprint: string;
  state: string;
}

interface Slot {
  id: string;
  label: string;
  key: string;
  baseUrl: string;
  model: string;
}

const emptySlot = (id: string, label: string): Slot => ({
  id,
  label,
  key: "",
  baseUrl: "https://api.openai.com/v1",
  model: "gpt-4o-mini",
});

/**
 * 密钥设置视图。
 *
 * 纪律（用户新增需求）：
 *   - 密钥在软件运行后由用户输入，**不硬编码、不入库明文**
 *   - 主备双槽位：主密钥失效（401/429/5xx）自动切换备用
 *   - 持久化走 Windows DPAPI（仅当前用户可解密），可关闭
 */
export function SettingsView() {
  const [slots, setSlots] = useState<Slot[]>([
    emptySlot("primary", "主密钥"),
    emptySlot("backup", "备用密钥"),
  ]);
  const [persist, setPersist] = useState(true);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState("");
  const [stored, setStored] = useState<CredentialStatus[]>([]);

  useEffect(() => {
    invoke<CredentialStatus[]>("get_credential_status")
      .then(setStored)
      .catch(() => setStored([]));
  }, []);

  const update = (id: string, field: keyof Slot, value: string) => {
    setSlots((prev) => prev.map((s) => (s.id === id ? { ...s, [field]: value } : s)));
    setSaved(false);
    setError("");
  };

  const save = async () => {
    setError("");
    try {
      await invoke("save_credentials", {
        slots: slots.map((s) => ({
          label: s.label,
          base_url: s.baseUrl,
          model: s.model,
          key: s.key,
        })),
        persist,
      });
      setSaved(true);
      const fresh = await invoke<CredentialStatus[]>("get_credential_status");
      setStored(fresh);
    } catch (e) {
      setError(String(e));
      setSaved(false);
    }
  };

  return (
    <div className="view">
      <div className="view-header">
        <h2>研判服务设置</h2>
        <StatusBadge tone="ai">密钥本地保管</StatusBadge>
      </div>

      <div className="info-strip">
        <StatusBadge tone="info">安全说明</StatusBadge>
        <span>密钥仅在运行时由您输入，不写入代码或普通配置；勾选加密后由系统当前账户密钥保护。</span>
      </div>

      {slots.map((slot) => (
        <div className="card key-slot" key={slot.id}>
          <div className="slot-head">
            <h3>{slot.label}</h3>
            <StatusBadge tone={slot.key ? "pass" : "warn"}>
              {slot.key ? "已填写" : "未填写"}
            </StatusBadge>
          </div>
          <label>
            接口地址
            <input value={slot.baseUrl} onChange={(e) => update(slot.id, "baseUrl", e.target.value)} />
          </label>
          <label>
            模型名称
            <input value={slot.model} onChange={(e) => update(slot.id, "model", e.target.value)} />
          </label>
          <label>
            密钥
            <input
              type="password"
              placeholder="请输入密钥"
              value={slot.key}
              onChange={(e) => update(slot.id, "key", e.target.value)}
              autoComplete="off"
            />
          </label>
        </div>
      ))}

      {stored.length > 0 && (
        <div className="card stored-keys">
          <h3>本机已保存的密钥</h3>
          {stored.map((s, i) => (
            <div className="stored-row" key={i}>
              <span>{s.label}</span>
              <span className="mono text-secondary">{s.fingerprint}</span>
              <StatusBadge tone={s.state === "可用" ? "pass" : "warn"}>{s.state}</StatusBadge>
            </div>
          ))}
        </div>
      )}

      <label className="checkbox-row">
        <input type="checkbox" checked={persist} onChange={(e) => setPersist(e.target.checked)} />
        加密保存密钥（仅本机当前账户可解密）
      </label>

      {error && <div className="error-strip">{error}</div>}

      <div className="save-row">
        <button className="primary" onClick={save}>保存设置</button>
        {saved && <StatusBadge tone="pass">已保存到本机</StatusBadge>}
      </div>

      <div className="info-strip">
        <StatusBadge tone="info">防灾机制</StatusBadge>
        <span>主密钥遇到鉴权失败、限流或服务错误时自动切换备用密钥，研判不会因单一密钥失效而中断。</span>
      </div>
    </div>
  );
}
