# Windows SDK「缺失」问题诊断报告

| 项目 | 内容 |
|---|---|
| 报告日期 | 2026-11-25 |
| 问题来源 | 用户反馈「Windows SDK 缺失」 |
| 调查方式 | **只读调查 + 实测编译验证**（未做任何安装、卸载或系统修改） |
| **结论** | **✅ SDK 并不缺失，无需补装。本报告的诊断结论与初始判断相反。** |

---

## 0. 一句话结论

**Windows SDK 10.0.26100.0 已完整安装在本机 `E:\Windows Kits\10\`，注册表正确注册，MSVC 能正常调用其头文件与库。**

之前的「缺失」判断是一次**路径误判**：SDK 装在 E 盘，而查检脚本只看了 C 盘默认路径 `C:\Program Files (x86)\Windows Kits\10\`——该目录确实只有 `UnionMetadata` 一个空壳，看起来像「只剩元数据」，实际是**另一个不完整的残留目录**。

**因此：不需要、也不建议重装 SDK。**

---

## 1. 调查过程与证据链

### 1.1 第一步：VS 实例与组件清单

`vswhere.exe` 查询结果：

```
实例: Visual Studio Community 2026
路径: E:\Microsoft Visual Studio\18\Community
版本: 18.12.12412.261   完整: True
已装组件总数: 676
```

组件清单中包含：
- `Microsoft.VisualStudio.Component.Windows11SDK.26100`（SDK 26100）
- `Win11SDK_10.0.26100`（SDK 本体 Exe 包）
- `Microsoft.VisualStudio.Workload.NativeDesktop`（C++ 桌面开发工作负载）
- `Microsoft.VisualStudio.Component.VC.Tools.x86.x64`（MSVC 工具链）
- `Microsoft.VisualStudio.Component.VC.CMake.Project`

**组件已登记为安装** → 说明安装器认为它在，接着要查文件在哪。

### 1.2 第二步：C 盘默认路径（误判来源）

```text
C:\Program Files (x86)\Windows Kits\10\
└── UnionMetadata/     ← 只有这一个空目录
```

这看起来像「SDK 被删得只剩元数据」，是之前判断「SDK 缺失」的直接依据。

### 1.3 第三步：换盘符查找 —— 找到了

```text
E:\Windows Kits\10\
├── Include/          3644 个 .h
├── Lib/              1374 个 .lib
├── Redist/           94 个运行时 .dll
├── bin/              698 个工具文件
├── Platforms/  References/  Source/  Debuggers/ ...
└── SDKManifest.xml
```

**体积 2.1 GB** —— 这是一个完整安装，不是残留。

### 1.4 第四步：注册表交叉验证

```
HKLM\SOFTWARE\Microsoft\Windows Kits\Installed Roots
  KitsRoot10 = E:\Windows Kits\10\
  WindowsDebuggersRoot10 = E:\Windows Kits\10\Debuggers\
```

注册表指向 E 盘，与磁盘实况一致。**系统认为 SDK 在 E 盘，文件确实在 E 盘，没有矛盾。**

### 1.5 第五步：MSVC 关键路径逐项核验

| 组件 | 路径 | 状态 |
|---|---|---|
| `stdio.h`（ucrt） | `E:\Windows Kits\10\Include\10.0.26100.0\ucrt\stdio.h` | ✅ |
| `windows.h`（um） | `E:\Windows Kits\10\Include\10.0.26100.0\um\windows.h` | ✅ |
| shared 头文件 | `...\Include\10.0.26100.0\shared\` | ✅ |
| `ucrt.lib` | `...\Lib\10.0.26100.0\ucrt\x64\` | ✅ |
| `kernel32.lib` | `...\Lib\10.0.26100.0\um\x64\` | ✅ |
| Redist ucrt DLL | `...\Redist\10.0.26100.0\ucrt\DLLs\x64\` | ✅ |
| `cl.exe` | `...\VC\Tools\MSVC\14.52.37025\bin\Hostx64\x64\` | ✅ |
| `link.exe` | 同上目录 | ✅ |
| MSVC 头文件/库 | `...\VC\Tools\MSVC\14.52.37025\{include,lib\x64}` | ✅ |
| `vcvars64.bat` | `...\VC\Auxiliary\Build\vcvars64.bat` | ✅ |

**10/10 全部存在。**

### 1.6 第六步：真实编译验证（决定性证据）

用 MSVC + SDK 编译一个包含 `<stdio.h>` 与 `<windows.h>` 并调用 `GetTickCount64` 的程序：

```c
#include <stdio.h>
#include <windows.h>
int main(void){
    printf("stdio OK\n");
    printf("windows.h OK\n");
    printf("kernel32 API OK: GetTickCount64=%llu\n", (unsigned long long)GetTickCount64());
    return 0;
}
```

编译环境（等价于 `vcvars64.bat` 的效果）：
```
PATH    = VC\bin\Hostx64\x64 ; SDK\bin\10.0.26100.0\x64 ; ...
INCLUDE = VC\include ; SDK\Include\...\ucrt ; ...\um ; ...\shared ; ...\winrt
LIB     = VC\lib\x64 ; SDK\Lib\...\ucrt\x64 ; ...\um\x64
```

**实际输出**：

```
t3.c
stdio OK
windows.h OK
kernel32 API OK: GetTickCount64=1181042281
```

编译、链接、运行**全部通过**。头文件找到、SDK 库链接成功、程序正常运行。

> 附带发现：`VersionHelpers.lib` 不在 `um\x64` 目录下（需另加搜索路径），但这不影响 SDK 本身的完整性——它是 SDK 的一个可选子库。

---

## 2. 那之前的判断错在哪

| 时间点 | 判断 | 错因 |
|---|---|---|
| 早前 | 「本机无 MSVC Build Tools」 | 查的是 `C:\Program Files (x86)\Microsoft Visual Studio`，该目录只有 `Installer` 与空的 `18` 目录；**实际装在 E 盘** |
| 早前 | 「Windows SDK 缺失，只有 UnionMetadata」 | 查的是 C 盘默认路径；**实际装在 E 盘，且 C 盘那个目录是历史残留的空壳** |
| 上一轮 | 「Windows SDK 缺失，但 rusqlite 仍能编译，影响面小于预期」 | 结论方向对（不影响），但**原因判断错了**——不是「缺 SDK 也能编译」，而是「SDK 在 E 盘，cc crate 通过注册表找到了它」 |

**教训**：Windows 工具链的路径**不能靠猜**。VS 与 Windows Kits 都允许自定义安装位置，必须用 `vswhere.exe` + 注册表 `KitsRoot10` 交叉确认。

---

## 3. 那还要不要做什么

### 3.1 结论：不需要补装

| 理由 | 依据 |
|---|---|
| SDK 文件完整 | 3644 头文件 / 1374 库 / 94 Redist DLL / 2.1 GB |
| 注册表指向正确 | `KitsRoot10 = E:\Windows Kits\10\` |
| 编译实测通过 | MSVC 编译 + 链接 + 运行三段全过 |
| 重装风险 | 覆盖式安装可能破坏当前可用状态，且需管理员权限与长时间下载 |

### 3.2 真正需要做的是：让工具链找对路径

问题从「SDK 缺失」变成了「**如何在命令行环境下正确初始化 MSVC 环境**」。

**推荐做法：写一个环境初始化脚本**，内容与 `vcvars64.bat` 等价：

```bash
# scripts/msvc_env.sh
VC="E:\Microsoft Visual Studio\18\Community\VC\Tools\MSVC\14.52.37025"
SDK="E:\Windows Kits\10"
VER="10.0.26100.0"

export PATH="$VC/bin/Hostx64/x64:$SDK/bin/$VER/x64:$PATH"
export INCLUDE="$VC/include;$SDK/Include/$VER/ucrt;$SDK/Include/$VER/um;$SDK/Include/$VER/shared;$SDK/Include/$VER/winrt"
export LIB="$VC/lib/x64;$SDK/Lib/$VER/ucrt/x64;$SDK/Lib/$VER/um/x64"
export LIBPATH="$VC/lib/x64"
```

**对 Rust MSVC target 的影响**：rustc 的 msvc target 在编译 C 依赖时通过 `cc` crate 查找 MSVC，它读的是注册表 `KitsRoot10` 与 `vcvars` 环境——**由于注册表正确，MSVC target 天然可用**（这解释了为什么 `rusqlite` bundled 能编译通过）。

**对 Tauri 打包的影响**：Tauri 打包器（`tauri-cli` → `wix`/`nsis`）同样走 MSVC，依赖 SDK 头文件与 `rc.exe`/`mt.exe` 工具——都在 `E:\Windows Kits\10\bin\10.0.26100.0\x64\` 下，已确认存在（698 个工具文件）。

---

## 4. 如果将来真的要重装 SDK（备用方案，本次不需要）

按侵入性从低到高：

| 方案 | 操作 | 需要管理员 | 风险 | 适用 |
|---|---|---|---|---|
| **A. 什么都不做**（推荐） | — | 否 | 无 | 当前状态已完全可用 |
| **B. VS Installer 修改** | `vs_BuildTools.exe --modify --add Microsoft.VisualStudio.Component.Windows11SDK.26100` | 是 | 低（已装则跳过） | 需要补 SDK 子组件时 |
| **C. 独立 SDK 安装包** | 下载 `winsdksetup.exe`，装到默认 C 盘路径 | 是 | **中**（两处 SDK 可能让工具链选错版本） | 确实缺文件时 |
| **D. 手工复制** | 从 E 盘拷到 C 盘默认路径 | 是 | **高**（注册表仍指 E 盘，复制无意义；可能造成版本混淆） | ❌ 不建议 |

**C 方案的风险要特别说明**：一旦 C 盘默认路径下也有一份 SDK，某些工具（尤其是 `cc` crate 与 `bindgen`）会按固定顺序查找，可能**优先选到 C 盘那份**——如果两份版本不同，会出现「本地能编译、别人机器上编译失败」这类难查的问题。**在注册表已正确指向的情况下引入第二份 SDK 是净负面。**

---

## 5. 需要同步修正的文档结论

| 位置 | 错误表述 | 修正为 |
|---|---|---|
| `prompts/_rules.md` X-2 相关记忆 | 「Windows SDK 缺失」 | **SDK 完整，位于 `E:\Windows Kits\10`** |
| `prompts/P0b-native.md` | 未提 MSVC 路径 | 补 MSVC 与 SDK 的实际路径 |
| `.cursor/rules/15-native-layer.mdc` | 「本机 Windows SDK 缺失」 | 改为「SDK 在 E 盘，注册表 `KitsRoot10` 已正确指向」 |
| `docs/实施计划.md` T-0.1 | 「Windows SDK 缺失，但 rusqlite 仍能编译」 | 改为「SDK 完整；此前误判源于只查 C 盘默认路径」 |
| 本机 skill `windows-rust-missing-sdk-gnu` | 描述的「SDK 缺失」场景 | **本机不适用**（SDK 在 E 盘且注册表正确），该 skill 保留作其他机器的备用 |
| `.cursor/rules/15-native-layer.mdc` | 「本机 Windows SDK 缺失」 | 改为「SDK 完整位于 `E:\Windows Kits\10\`，C 盘那个是历史残留空壳」 |

---

## 6. 对项目进度的影响

**无阻塞。** P0（工程底座）可以照常进行：

| 环节 | 状态 |
|---|---|
| Rust MSVC target | ✅ 可用（`cargo build` + `rusqlite` bundled 实测通过） |
| Rust GNU target | ✅ 可用（与 MSYS2 g++ ABI 一致，三语言链路实测通过） |
| CMake + MinGW | ✅ 已装 3.31.6，静态库产出正常 |
| MSVC + SDK | ✅ 实测编译链接运行全通 |
| Tauri 打包 | ⚠️ 待 M0 阶段实测（工具链齐备，预期可行） |
| `westock` CLI | ✅ 已装 v0.0.9 |

---

## 附录：调查用到的只读命令

```powershell
# VS 实例与组件
& "C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe" `
  -latest -products '*' -format json -include packages

# SDK 路径（注册表）
Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots" | Select KitsRoot10

# SDK 完整性
Get-ChildItem "E:\Windows Kits\10\Include\10.0.26100.0" -Recurse -Filter *.h | Measure-Object
Get-ChildItem "E:\Windows Kits\10\Lib\10.0.26100.0" -Recurse -Filter *.lib | Measure-Object

# 编译验证（临时目录，已清理）
$env:INCLUDE = "$vc\include;$sdk\Include\$ver\ucrt;$sdk\Include\$ver\um;..."
& cl /nologo /EHsc t3.c /Fe:t3.exe
```

**本次调查未对系统做任何修改**（仅创建并已删除临时编译目录 `Temp\sdkverify`）。
