# P6B · 金融视觉系统落地

## 目标

落地**金融交易终端风格**的视觉系统：设计令牌（CSS 变量）、图表配色、核心组件（信号卡片、表格、状态徽章、净值曲线）。

对应任务：`实施计划.md` T-5.13（新增，2 人日）。

> **本提示词建议在 P7（数据与因子视图）之前执行** —— 视觉令牌与基础组件是所有视图的共同底座，先建好再画视图，避免每个视图各写一套颜色。

---

## 执行前强制前置检查

1. 确认 `crates/ui` 前端工程可构建（`npm run build` 通过）。
2. 确认 Tauri IPC 骨架可用（P7 的 T-5.1）。
3. **实读 `docs/design/视觉设计规范.md`** —— 那是完整规范，是本任务的唯一依据。
4. **实读 `.cursor/rules/25-financial-visual.mdc`** —— 那是 Cursor 侧的强制规则摘要。

> 任一前置缺失 → 停止并报告。

---

## 分任务

### T-5.13.1 设计令牌（CSS 变量）

在 `crates/ui/src/styles/tokens.css` 定义**全部**颜色、字号、间距、圆角、阴影、动效时长：

```css
:root {
  /* 背景 */
  --bg-base: #0B0E14;
  --bg-surface: #131722;
  --bg-elevated: #1B2130;
  --bg-inset: #0E1219;
  --border-subtle: #232A38;
  --border-strong: #313A4D;

  /* 文本 */
  --text-primary: #E8ECF4;
  --text-secondary: #9AA5B8;
  --text-tertiary: #5C6779;
  --text-inverse: #0B0E14;

  /* 涨跌（A股：涨红跌绿）—— 全局唯一来源 */
  --up: #F5465C;
  --up-bg: #F5465C1A;
  --down: #2EBD85;
  --down-bg: #2EBD851A;
  --flat: #8B94A7;

  /* 功能 */
  --accent: #3D7EFF;
  --accent-hover: #5A91FF;
  --warning: #F79009;
  --danger: #F04438;
  --success: #2EBD85;
  --info: #5E9BFF;
  --ai: #A78BFA;   /* AI/Agent 专属标识色 */

  /* 字号 */
  --fs-display: 28px;
  --fs-title: 18px;
  --fs-body: 13px;
  --fs-compact: 12px;
  --fs-micro: 11px;

  /* 间距 */
  --sp-panel: 12px;
  --sp-inset: 8px;
  --row-h-compact: 28px;
  --row-h-normal: 32px;
}
```

**硬性要求**：

1. **组件内零硬编码色值** —— 一律 `var(--xxx)`。这条要能用 grep 验证。
2. 数字必须等宽：
   ```css
   .num { font-variant-numeric: tabular-nums; font-feature-settings: "tnum"; }
   ```
3. 字体栈：中文 `"Microsoft YaHei UI", "PingFang SC", "Noto Sans SC"`；数字 `"JetBrains Mono", "Cascadia Mono", "Consolas"`。
4. 颜色比例：中性色 ≥ 85%，功能色 ≤ 12%，涨跌色 ≤ 3%。

### T-5.13.2 涨跌方向的工具函数

```ts
// src/utils/format.ts
export const fmtNum = (v: number, digits = 2): string =>
  v.toLocaleString('zh-CN', { minimumFractionDigits: digits, maximumFractionDigits: digits });

export const fmtPct = (v: number, digits = 2): string => {
  const sign = v > 0 ? '+' : v < 0 ? '−' : '';   // 负数用 U+2212 真减号
  return `${sign}${Math.abs(v).toFixed(digits)}%`;
};

export const dirClass = (v: number): 'up' | 'down' | 'flat' =>
  v > 0 ? 'up' : v < 0 ? 'down' : 'flat';
```

**注意**：`fmtPct` 的负号用 `−`（U+2212）不是 ASCII `-`。

### T-5.13.3 图表配色接入

**这是最容易做错的一步** —— lightweight-charts 与 ECharts 默认都是**绿涨红跌**（欧美惯例），必须显式覆盖：

```ts
// src/components/charts/kline.ts
const css = getComputedStyle(document.documentElement);
const up = css.getPropertyValue('--up').trim();
const down = css.getPropertyValue('--down').trim();

const chart = createChart(el, {
  layout: { background: { color: css.getPropertyValue('--bg-surface') }, textColor: css.getPropertyValue('--text-secondary') },
  grid: { vertLines: { color: css.getPropertyValue('--border-subtle') }, horzLines: { color: css.getPropertyValue('--border-subtle') } },
});
const series = chart.addCandlestickSeries({
  upColor: up, downColor: down,
  borderUpColor: up, borderDownColor: down,
  wickUpColor: up, wickDownColor: down,
});
```

同时注意：
- **只能接本地数据**，不得接入 lightweight-charts 的在线服务（行情数据合规，见 `PRD.md` §16.5 CP-5）。
- ECharts 的 `itemStyle.color` / `color0` 同样要覆盖为红涨绿跌。
- K 线的成交量副图用同色 50% 透明度。

### T-5.13.4 核心组件

| 组件 | 文件 | 要点 |
|---|---|---|
| **信号卡片** | `src/components/SignalCard.tsx` | 方向徽章（色块 + **文字**双重编码）；目标仓位 / 置信度 / 触发因子；**研判未就绪显示「研判生成中…」**；AI 文本左侧 `--ai` 色竖条；新鲜度超阈值（默认 30 秒）转 `--warning` 并显示秒数 |
| **数据表格** | `src/components/DataTable.tsx` | 表头 `--bg-inset`；**不用斑马纹**（用行 hover）；数字右对齐 + 等宽；排序箭头选中态 `--accent`；空状态 = 原因 + 动作按钮 |
| **净值曲线** | `src/components/EquityChart.tsx` | 主线 `--accent` 2px；基准 `--text-tertiary` 1px 虚线；回撤区 `--up-bg` 填充并标注最大回撤点；悬浮提示用等宽数字 |
| **状态徽章** | `src/components/StatusBadge.tsx` | 统一「底色 12% 透明 + 同色文字」；处理中带旋转指示 |
| **空状态** | `src/components/EmptyState.tsx` | 图标 + 原因 + 可执行动作，**不留空白** |
| **迷你图** | `src/components/Sparkline.tsx` | 高 20px，无坐标轴，1.5px 线，趋势色用涨跌色 |

### T-5.13.5 布局骨架

```
顶栏 40px │ 侧栏 56px │ 主工作区 │ 右上下文栏 280px（可折叠） │ 状态栏 24px
```

- 侧栏为图标导航（16px 图标），六个视图入口。
- 顶栏含：产品名 / 策略选择 / **数据新鲜度指示** / 账户摘要 / 全局状态。
- 状态栏含：各数据源状态点 / 最后同步时间 / 关键指标 / 日志入口。

### T-5.13.6 可访问性

- 焦点态：2px `--accent` 外框，所有交互可 Tab 到达。
- **涨跌第二重编码**：不能只靠颜色（色觉障碍）。
- 图表提供 `aria-label` 文字摘要（K 线须能读出「当前价 X，涨跌幅 Y」）。
- 尊重 `prefers-reduced-motion`，关闭非必要动画。
- 正文对比度 ≥ 4.5:1。

---

## 交付要求

按 `prompts/_rules.md` 第二节的四段输出。第 2 段必须包含：

- `npm run build` 的真实输出
- **grep 验证「组件内零硬编码色值」**：贴出真实 grep 命令与输出（应为空或仅命中 tokens.css）
- **grep 验证「零英文用户可见文案」**
- **涨跌配色验证**：贴出 K 线配置的实际取值代码 + 一处涨/跌样式的渲染截图或 DOM 快照
- 实际渲染的信号卡片截图（含「研判生成中…」占位态）

---

## 验收标准

| AC | 内容 |
|---|---|
| AC-49 | 涨跌色全部走 CSS 变量且组件内零硬编码；图表库默认涨跌色已覆盖为红涨绿跌；所有数字等宽右对齐；颜色定义集中在 `:root` |
| AC-50 | 方向有双重编码；研判未就绪显示「研判生成中…」；AI 内容有独立标识色；涨跌有第二重编码；焦点态可见 |
| AC-51 | 零英文用户可见文案；零收益承诺表述 |

**Gate（G5 的一部分）**：

- [ ] AC-49 ~ AC-51 全通过
- [ ] grep 验证：组件内零硬编码色值
- [ ] grep 验证：零英文用户可见文案
- [ ] 图表涨跌色确认已覆盖为红涨绿跌
- [ ] 信号卡片含研判占位态与新鲜度角标
