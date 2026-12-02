# 三语言协同原型（Rust + C + C++）

> **用途**：验证「Rust 编排 / C 接缝 / C++ 数值」三层架构在技术上成立，并实测 FFI 开销。
> **实测日期**：2026-11-25。**环境**：Windows x64，rustc 1.100.0（gnu toolchain），g++ 16.1.0（MSYS2 mingw64），NASM 3.02。

## 文件

| 文件 | 语言 | 职责 |
|---|---|---|
| `kernel.h` | C | **唯一 ABI 边界**：只暴露基础类型 + 不透明句柄 |
| `kernel.cpp` | C++ | 数值实现：动量、z-score、协方差上三角、预分配工作区 |
| `shim.c` | C | ABI 转发 + 纯 C 热路径（批量动量、纯 C z-score） |
| `mixed.rs` | Rust | 编排层：`unsafe` 集中区、安全封装、结果校验、交叉验证 |
| `ffi_cost.rs` | Rust | FFI 调用开销实测 |
| `check_abi.cpp` | C++ | ABI 参数传递验证（开发期诊断用） |

## 复现方式

```bash
# 1) 编译 native 层（静态库）
export PATH="/e/msys2/mingw64/bin:$PATH"
g++ -O3 -std=c++20 -c kernel.cpp -o kernel_cpp.o
gcc -O3 -std=c11    -c shim.c    -o shim_c.o
ar rcs libquantkernel.a kernel_cpp.o shim_c.o

# 2) 编译 Rust 侧并链接（注意 Rust 与 C/C++ 必须同为 GNU ABI）
GnuBin="$USERPROFILE/.rustup/toolchains/stable-x86_64-pc-windows-gnu/bin"
"$GnuBin/rustc.exe" -O mixed.rs -L native=. -l static=quantkernel \
    -l static=stdc++ -l static=gcc -l static=gcc_eh -o mixed.exe

./mixed.exe

# 3) FFI 开销实测
"$GnuBin/rustc.exe" -O ffi_cost.rs -L native=. -l static=quantkernel \
    -l static=stdc++ -l static=gcc -l static=gcc_eh -o ffi_cost.exe
./ffi_cost.exe
```

## 实测结果

```
[通路] C++ 层自检通过（Rust -> C ABI -> C++ 数值 -> 返回 Rust）
[C++] 动量计算返回 4 个值: [1.0, 0.5, 0.33333333333333326, 0.25]
[C++] z-score 后: [-1.2649110640673515, -0.6324555320336758, 0.0, 0.6324555320336758, 1.2649110640673515]
[C   ] z-score 后: [-1.2649110640673515, -0.6324555320336758, 0.0, 0.6324555320336758, 1.2649110640673515]
[一致性] C++ 与 C 的 z-score 最大偏差: 0.000e0
[C   ] 批量动量: [0.030000000000000027, 0.02970297029702973, ...]
[C++] 协方差上三角: [1.6666666666666667, 3.3333333333333335, 6.666666666666667]

✅ 三语言协同全链路验证通过：Rust 编排 → C ABI → (C++ 数值 + C 热路径)
```

**FFI 开销**：

```
[FFI 固定成本] 分配+销毁 1 元素缓冲区（含跨语言往返）
  单次 52.0005 ns  (0.052 μs)
[计算成本] 500 元素 z-score（C++ 层内）
  单次 512.33 ns  (0.512 μs)
```

## 关键结论

| 结论 | 数据 | 意义 |
|---|---|---|
| 三语言可在同一进程协同 | 全链路验证通过 | 架构成立 |
| C++ 与 C 实现结果**完全一致** | 偏差 `0.000e+00` | 两层可互为交叉验证 |
| **FFI 往返固定成本 52 ns** | vs L1 预算 50 ms | 分层**不构成性能瓶颈**（差约 100 万倍） |
| unsafe 面积可控 | 集中在 `ffi/` 一处 | 支撑「风控不可绕过」 |

## 开发期踩过的坑（已修复，勿重犯）

1. **Win64 ABI 浮点参数传参**：`(in, out, n, mean, sd)` 中 `mean`/`sd` 应进 `xmm0`/`xmm1`，但前三个参数是整数寄存器，实测直接产出 `inf`。**解法：浮点参数走内存指针**（`r9`），并在 `check_abi.cpp` 里做独立断言验证。
2. **C++ 运行时链接**：C++ 层用 `new`，Rust 侧链接 GNU C 运行时时报 `undefined reference to operator new`。**解法：静态链接 `-l static=stdc++ -l static=gcc -l static=gcc_eh`**，同时满足 M-9（产物无运行时 DLL 依赖）。
3. **Rust 借用检查报错**：原型里 `&mut { out }` 这类写法无法通过借用检查——**这正是 Rust 相对 C/C++ 的价值**，编译器在拦 bug，不要用 `unsafe` 绕过，改用正确的所有权写法。
4. **自检逻辑写错**：动量的定义是「相对窗口起点的涨幅」，`窗口1` 时是 `cur/old-1`（相邻两根比值），不是恒等于 1.0。**数值函数的自检必须手算期望值，不能想当然**。

## 相关文档

- `docs/PRD.md` §18.2 —— 三层架构设计与 M 系列约束
- `docs/CONTRACT.md` §1.3 —— M-1 ~ M-10 铁律
- `prompts/P0b-native.md` —— 实施本原型的 Cursor 提示词
