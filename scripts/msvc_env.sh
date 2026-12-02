#!/usr/bin/env bash
# ============================================================
# MSVC 构建环境初始化（Git Bash / MSYS2 bash 用）
# ============================================================
# 用途：等价 vcvars64.bat，导出 cl.exe / nmake / SDK 头文件与库路径，
#      供 build.rs 的 CMake NMake 生成器与 Tauri 的 rc.exe 使用。
# 用法：source scripts/msvc_env.sh   （注意是 source，不是直接执行）
#
# 路径来自诊断报告 docs/research/WindowsSDK缺失诊断报告.md 实测结论：
#   VS 2026 在 E:\Microsoft Visual Studio\18\Community
#   Windows SDK 在 E:\Windows Kits\10
# ============================================================

VC="/e/Microsoft Visual Studio/18/Community/VC/Tools/MSVC/14.52.37025"
SDK="/e/Windows Kits/10"
VER="10.0.26100.0"

if [ ! -d "$VC" ]; then
  echo "错误：未找到 MSVC 工具链 $VC" >&2
  return 1 2>/dev/null || exit 1
fi
if [ ! -d "$SDK/Include/$VER" ]; then
  echo "错误：未找到 Windows SDK $VER" >&2
  return 1 2>/dev/null || exit 1
fi

# Windows 风格路径（供 cl.exe / rc.exe 读取）
VC_WIN="E:\\Microsoft Visual Studio\\18\\Community\\VC\\Tools\\MSVC\\14.52.37025"
SDK_WIN="E:\\Windows Kits\\10"

export PATH="$VC/bin/Hostx64/x64:$SDK/bin/$VER/x64:$PATH"
export INCLUDE="$VC_WIN\\include;$SDK_WIN\\Include\\$VER\\ucrt;$SDK_WIN\\Include\\$VER\\um;$SDK_WIN\\Include\\$VER\\shared;$SDK_WIN\\Include\\$VER\\winrt"
export LIB="$VC_WIN\\lib\\x64;$SDK_WIN\\Lib\\$VER\\ucrt\\x64;$SDK_WIN\\Lib\\$VER\\um\\x64"
export LIBPATH="$VC_WIN\\lib\\x64"

echo "MSVC 环境已初始化：cl.exe $(cl.exe /nologo 2>&1 | head -1)"
