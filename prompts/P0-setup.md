# P0 · 工程底座

## 目标

搭起 QuantAgent 的 Rust 工程骨架，做到**能编译、能构建出空壳 exe、能把 westock.exe 随包分发**。本阶段不实现任何业务功能。

对应任务：`实施计划.md` T-0.1、T-0.2、T-0.3（8 人日）。

---

## 执行前强制前置检查

1. 确认 `rustup` 已安装且 `cargo --version` 可用。
   - **若未安装**：先安装 Rust 工具链（rustup + MSVC Build Tools），Windows 上 MSVC 链接器不可省略。
   - 若因权限或网络无法安装，**立即停止**并报告，附上具体报错。**不要改用 Python 或其他语言绕过**（违反 D-5）。
2. 确认 WebView2 Runtime 存在（Windows 10/11 通常已内置）。
3. 确认 `westock.exe` 可用：优先用已安装的 `westock --version`；若需随包分发，用上游固定版本 + SHA256 校验。

> 前置缺失时的正确行为是**停下来报告**，不是造一个假的替代品。

---

## 分任务

### T-0.1 工具链就绪

- 安装并验证 Rust 工具链。
- 验证 `cargo new hello && cargo build` 可通过。
- 验证 MSVC 链接器可用（`cargo build` 能链接出二进制，不是停在 link 阶段）。
- **把 `cargo --version` 与 `rustc --version` 的真实输出记录下来**，这是后续所有阶段的基线。

### T-0.2 Cargo workspace 骨架

建立 workspace 根 `Cargo.toml`，含三个 crate：

```text
crates/core    # 量化内核（库）
crates/ui      # Tauri 前端
crates/cli     # 命令行工具
```

`crates/core` 要求：

- `src/lib.rs` 导出各模块的公共类型。
- 建立空的模块骨架：`data/`、`factor/`、`backtest/`、`agent/`、`risk/`、`paper/`、`audit/`、`store/`、`ipc/`，每个先放一个 `mod.rs` 与占位类型。
- 模块边界按 `docs/CONTRACT.md` §1.1 的分层依赖方向，**在骨架阶段就用 `pub(crate)` 收紧可见性**，让违规依赖在编译期暴露。

`crates/ui` 要求：

- Tauri 2 工程能 `tauri build` 产出 `quantagent.exe`。
- 空白窗口能打开，窗口标题用中文「量化智投终端」。
- 前端用 React + TypeScript。

`crates/cli` 要求：

- 一个最小入口，能 `--version` 打印版本。

### T-0.3 westock 打包脚本

编写 `scripts/package_westock.ps1`：

- 从上游固定版本 URL 下载 `westock-windows-amd64.exe`。
- 用上游提供的 SHA256 校验值验证，**不匹配立即中止**。
- 输出到 `crates/ui/resources/westock/` 或约定的分发目录。
- 脚本需幂等：已存在且校验通过则跳过下载。

> 注意：本机 PowerShell 5.1 读无 BOM 的 UTF-8 脚本会乱码导致 `ParserError`。若你写的 `.ps1` 含中文，**必须存为 UTF-8 with BOM**。

---

## 交付要求

严格按 `prompts/_rules.md` 第二节的四段输出：

1. **产出文件** —— 列出全部创建/修改的文件路径，每个后跟一句说明。
2. **自测命令与真实输出** —— 至少包含：
   - `cargo build` 的真实输出
   - `cargo test` 的真实输出
   - `tauri build` 的真实输出（产物大小也要写出来）
   - `package_westock.ps1` 的真实输出
3. **未完成与存疑** —— 明确列出未实现部分与存疑点。
4. **Open Questions** —— 每条含建议、理由、后果。

---

## 验收标准

| AC | 内容 | 验证方式 |
|---|---|---|
| AC-29 | 冷启动 ≤ 3 秒、体积 ≤ 25 MB、无预装运行时 | 本阶段只验证"exe 可构建可启动"，性能指标在 T-5.8 验收 |

**本阶段 Gate（G0）**：

- [ ] `cargo build` 成功
- [ ] `cargo test` 全绿
- [ ] `tauri build` 产出 `quantagent.exe`，双击可打开空白窗口，标题为中文
- [ ] `package_westock.ps1` 执行成功，SHA256 校验通过
- [ ] `cargo --version` 与 `rustc --version` 真实输出已记录在交付中
