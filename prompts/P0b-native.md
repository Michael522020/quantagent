# P0B · 混合语言底座（C ABI + C++ 数值层 + Rust 封装）

## 目标

搭建 **Rust 编排 / C 接缝 / C++ 数值** 三层混合架构的工程底座，让 `cargo build` 能自动完成 native 层编译与链接，三语言能在同一进程内协同工作。

对应任务：`实施计划.md` T-0.4（混合构建链）、T-0.5（三语言贯通冒烟）（3 人日）。

> **本提示词必须先做**（它是 P2 数值下沉的前置）。

---

## 执行前强制前置检查

1. 确认 `cargo --version` 可用（rustc 1.100.0）。
2. 确认 C/C++ 编译器可用：`g++ --version` 或 `cl`。
3. **确认两者 ABI 一致**：
   - 若 Rust 用 `x86_64-pc-windows-gnu` → C/C++ 须用 `x86_64-w64-mingw32-gcc`。
   - 若 Rust 用 `x86_64-pc-windows-msvc` → C/C++ 须用 MSVC 的 `cl`。
   - **混链会导致链接失败或隐蔽的内存布局不一致**（`CONTRACT.md` M-10）。
4. 确认 CMake 可用（若无则先装）。
5. **实读 `docs/PRD.md` §18.2**——那里有三层职责划分与 M 系列约束，是本任务的直接依据。
6. **实读 `bench/mixed/` 原型**——那是已验证跑通的最小实现，**照着它做，不要从零发明**。

> 任一前置缺失 → 停止并报告。

---

## 分任务

### T-0.4 混合构建链

> **本机已实测的构建参数（2026-11-25，直接用，别自己试错）**：
>
> ```bash
> # CMake 必须显式指定 MinGW 生成器与编译器，否则会去找 MSVC 的 nmake 而失败
> cmake .. -G "MinGW Makefiles" \
>       -DCMAKE_C_COMPILER=gcc -DCMAKE_CXX_COMPILER=g++ \
>       -DCMAKE_BUILD_TYPE=Release
> ```
>
> - Rust 用 **GNU toolchain**（`stable-x86_64-pc-windows-gnu`），与 MSYS2 的 `x86_64-w64-mingw32-g++` ABI 一致。
> - C++ 运行时须**静态链接**：`-l static=stdc++ -l static=gcc -l static=gcc_eh`。
> - MSVC 在 `E:\Microsoft Visual Studio\18\Community`（不在 C 盘默认路径），本项目 C/C++ 层**不用 MSVC**，但 Tauri 打包会用。

**目录结构**（按 `docs/PRD.md` §19.2）：

```text
native/
├─ CMakeLists.txt
├─ include/
│  └─ quant_kernel.h      # 唯一 ABI 边界（纯 C 头）
├─ shim/
│  └─ shim.c              # C 接缝层：ABI 转发 + 纯 C 热路径
└─ kernel/
   ├─ factor.cpp          # 因子计算
   ├─ cross_section.cpp   # 横截面处理
   └─ matrix.cpp          # 矩阵运算
```

**要求**：

1. **`quant_kernel.h` 必须是纯 C**：只 include `<stddef.h>`/`<stdint.h>`，所有导出包在 `extern "C"` 内，只暴露基础类型与不透明句柄。
2. **`CMakeLists.txt`**：
   - 产出一个静态库 `quantkernel`（`add_library(quantkernel STATIC ...)`）。
   - C++ 编译选项：`-O3 -std=c++20`（MSVC 用 `/O2 /std:c++20`）。
   - **C++ 运行时静态链接**：GCC 侧 `-static-libstdc++ -static-libgcc`；MSVC 侧 `/MT`。
   - 开启 `-Wall -Wextra` 且**警告视为错误**。
3. **`crates/core/build.rs`**：调 CMake 产出静态库，用 `cargo:rustc-link-search` + `cargo:rustc-link-lib=static=quantkernel` 链接。
   - **构建失败必须中止**，不得静默回退到空实现。
4. **工具链 ABI 统一**：在 `.cargo/config.toml` 里显式指定 linker（GNU 用 `x86_64-w64-mingw32-gcc`），避免误用 Git 自带的 `link.exe`（它不理解 MSVC `.obj` 格式，会报 `link: extra operand`）。

### T-0.5 三语言贯通冒烟

**按 `bench/mixed/` 原型实现最小贯通链路**：

1. `crates/core/src/ffi/mod.rs`：
   - `extern "C"` 声明（这是**整个系统唯一允许出现 `unsafe` 的位置**，M-1）。
   - 不透明句柄的安全封装：`Kernel` / `Buffer`，实现 `Drop` 释放 native 资源。
   - **所有返回长度、范围、错误码都必须校验**（M-6）。
2. 至少实现三个函数的贯通：
   - 动量计算（C++ 实现）
   - z-score（C++ 实现 + 纯 C 实现各一份，用于交叉验证）
   - 协方差矩阵上三角（C++ 实现）
3. **一致性测试**：C++ 版与纯 C 版的 z-score 结果，最大偏差必须为 `0.000e+00`（实测可达）。
4. **Rust 参考实现对照**：每个数值函数在 Rust 侧写一份等价参考实现（放 `crates/core/src/**/reference.rs`），单测断言两者逐位一致（偏差 < 1e-12）。

---

## 交付要求

按 `prompts/_rules.md` 第二节的四段输出。第 2 段必须包含：

- `cargo build` 的真实输出（能看到 native 层被自动编译）
- `cargo test -p core --lib ffi` 的真实输出
- **三语言贯通验证的真实输出**：C++ 自检、C++/C 一致性偏差、Rust 参考实现对照偏差
- **FFI 开销实测**：按 `bench/mixed/ffi_cost.rs` 的方法测一次跨语言往返固定成本（预期约 52 ns）
- 产物依赖检查：`dumpbin /dependents` 或 `objdump -p` 确认**没有 libstdc++-6.dll / libgcc_s_seh-1.dll 等运行时 DLL 依赖**（M-9）

---

## 验收标准

| AC | 内容 |
|---|---|
| AC-44 | `cargo build` 自动完成 native 层编译链接；三语言在同一进程内协同工作 |
| AC-45 | C++ 与 C 实现结果一致（偏差 0）；C++ 与 Rust 参考实现一致（偏差 < 1e-12） |
| AC-46 | 产物无 C++ 运行时 DLL 外部依赖 |

**Gate（G0 的一部分）**：

- [ ] `cargo build` 与 `cargo test` 全绿
- [ ] 三语言贯通冒烟通过
- [ ] FFI 开销实测（预期 ~52 ns，远低于 50 ms 预算）
- [ ] 产物无运行时 DLL 依赖
- [ ] `unsafe` 仅出现在 `crates/core/src/ffi/`（用 grep 验证）
- [ ] C++ 层无异常、无热路径动态分配（用 grep 验证）

> 注：AC-44 ~ AC-46 是本提示词引入的新增验收标准，实施计划 Gate 表已同步。
