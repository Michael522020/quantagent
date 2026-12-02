#!/usr/bin/env bash
# ============================================================
# MSVC 构建环境初始化（Git Bash / MSYS2 bash 用）
# ============================================================
# 用途：等价 vcvars64.bat，导出 cl.exe / nmake / SDK 头文件与库路径，
#      供 build.rs 的 CMake NMake 生成器与 Tauri 的 rc.exe 使用。
# 用法：source scripts/msvc_env.sh   （注意是 source，不是直接执行）
#
# 路径自动探测：先用 vswhere 找 Visual Studio，再用注册表找 Windows SDK。
# 也可用环境变量覆盖：
#   MSVC_VC_DIR     MSVC 工具链目录（含 bin/Hostx64/x64）
#   WINDOWS_SDK_DIR Windows Kits 目录（含 Include/$VER）
#   WINDOWS_SDK_VER SDK 版本号（默认 10.0.26100.0）
# ============================================================

set -e

# ---- 1. 定位 MSVC 工具链 ----
detect_vc() {
  # 优先环境变量
  if [ -n "$MSVC_VC_DIR" ] && [ -d "$MSVC_VC_DIR" ]; then
    echo "$MSVC_VC_DIR"; return 0
  fi
  # vswhere（注意：Windows 路径需转成 /c/... 形式）
  local vswhere="/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe"
  if [ -f "$vswhere" ]; then
    local vs
    vs=$("$vswhere" -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 \
         -property installationPath 2>/dev/null | tr -d '\r' | head -1)
    if [ -n "$vs" ]; then
      # 找到该版本下最新的 MSVC 工具目录
      local vcroot toolver
      vcroot=$(echo "$vs" | tr '\\' '/' | sed 's|^\([A-Za-z]\):|/\L\1|')
      toolver=$(ls -1 "$vcroot/VC/Tools/MSVC" 2>/dev/null | sort -V | tail -1)
      if [ -n "$toolver" ]; then
        echo "$vcroot/VC/Tools/MSVC/$toolver"; return 0
      fi
    fi
  fi
  return 1
}

# ---- 2. 定位 Windows SDK ----
detect_sdk() {
  if [ -n "$WINDOWS_SDK_DIR" ] && [ -d "$WINDOWS_SDK_DIR" ]; then
    echo "$WINDOWS_SDK_DIR"; return 0
  fi
  # 常见安装位置探测（含非默认盘符的常见写法）
  local candidates=(
    "/c/Program Files (x86)/Windows Kits/10"
    "/c/Windows Kits/10"
    "/d/Windows Kits/10"
    "/e/Windows Kits/10"
    "/d/Program Files (x86)/Windows Kits/10"
    "/e/Program Files (x86)/Windows Kits/10"
  )
  local c
  for c in "${candidates[@]}"; do
    # 必须含 Include/<10.x.y.z> 才算有效安装
    if [ -d "$c/Include" ] && ls -1 "$c/Include" 2>/dev/null | grep -qE '^10\.'; then
      echo "$c"; return 0
    fi
  done
  return 1
}

# ---- 3. 定位 SDK 版本 ----
detect_ver() {
  if [ -n "$WINDOWS_SDK_VER" ]; then echo "$WINDOWS_SDK_VER"; return 0; fi
  local sdk="$1"
  ls -1 "$sdk/Include" 2>/dev/null | grep -E '^10\.' | sort -V | tail -1
}

VC=$(detect_vc) || {
  echo "错误：未找到 MSVC 工具链。请安装 Visual Studio 的「使用 C++ 的桌面开发」工作负载，" >&2
  echo "      或设置环境变量 MSVC_VC_DIR 指向 VC/Tools/MSVC/<版本> 目录。" >&2
  return 1 2>/dev/null || exit 1
}

SDK=$(detect_sdk) || {
  echo "错误：未找到 Windows SDK。请安装「适用于 Windows 的 SDK」，" >&2
  echo "      或设置环境变量 WINDOWS_SDK_DIR 指向 Windows Kits 目录。" >&2
  return 1 2>/dev/null || exit 1
}

VER=$(detect_ver "$SDK")
if [ -z "$VER" ]; then
  echo "错误：未在 $SDK/Include 下找到 SDK 版本号。请设置环境变量 WINDOWS_SDK_VER。" >&2
  return 1 2>/dev/null || exit 1
fi

# ---- 4. 导出环境变量 ----
# Git Bash 下 VC/SDK 已是 /c/... 形式；Windows 侧需要 C:\... 形式
win_path() { echo "$1" | sed 's|^/\([a-z]\)/|\1:\\|; s|/|\\|g'; }

VC_WIN=$(win_path "$VC")
SDK_WIN=$(win_path "$SDK")

export PATH="$VC/bin/Hostx64/x64:$SDK/bin/$VER/x64:$PATH"
export INCLUDE="$VC_WIN\\include;$SDK_WIN\\Include\\$VER\\ucrt;$SDK_WIN\\Include\\$VER\\um;$SDK_WIN\\Include\\$VER\\shared;$SDK_WIN\\Include\\$VER\\winrt"
export LIB="$VC_WIN\\lib\\x64;$SDK_WIN\\Lib\\$VER\\ucrt\\x64;$SDK_WIN\\Lib\\$VER\\um\\x64"
export LIBPATH="$VC_WIN\\lib\\x64"

echo "MSVC 环境已初始化："
echo "  VC  = $VC"
echo "  SDK = $SDK (ver $VER)"
echo "  cl  = $(cl.exe /nologo 2>&1 | head -1)"
