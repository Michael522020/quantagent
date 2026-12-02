//! 构建脚本：调用 CMake 产出 native 静态库并链接进 Rust 产物。
//!
//! 纪律（CONTRACT.md §1.3）：
//!   M-9  C++ 运行时静态链接，不得外泄为运行时 DLL 依赖
//!   M-10 Rust 与 C/C++ 工具链 ABI 必须统一
//!
//! **构建失败必须中止**，不得静默回退到空实现——否则会在运行时才发现数值层缺失。

use std::env;
use std::path::PathBuf;
use std::process::Command;

/// 根据目标 ABI 选择 CMake 生成器与 C/C++ 编译器（CONTRACT M-10：工具链必须统一）。
///
/// 关键：生成器必须与 Rust 的 target_env 一致，否则 native 库的 ABI/运行时
/// 与 Rust 产物不匹配（MSVC 链接器无法解析 GNU 的 __gxx_personality_seh0，
/// 或 GNU 链接器不认 MSVC rc.exe 生成的 COFF resource.lib）。
///
/// - MSVC target：NMake Makefiles + cl.exe。不依赖具体 VS 版本（VS 2026 是 v18，
///   CMake 的 "Visual Studio 17 2022" 生成器不识别它），故用 NMake。
/// - GNU target：MinGW Makefiles + gcc/g++，静态链接 libstdc++/libgcc。
#[cfg(windows)]
fn cmake_generator_args() -> Vec<&'static str> {
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "msvc" {
        vec!["-G", "NMake Makefiles"]
    } else {
        vec!["-G", "MinGW Makefiles"]
    }
}

#[cfg(not(windows))]
fn cmake_generator_args() -> Vec<&'static str> {
    Vec::new()
}

/// 探测 GNU 工具链的库搜索目录。
///
/// Rust 的 GNU 链接器默认搜索路径**不包含** MSYS2 的 `mingw64/lib`，
/// 静态链接 libstdc++ 时必须显式告知，否则报
/// `could not find native static library 'stdc++'`。
///
/// 注意两类静态库位置不同：
///   - libstdc++.a  → `<prefix>/lib/`
///   - libgcc.a     → `<prefix>/lib/gcc/x86_64-w64-mingw32/<ver>/`
/// 两者都要加。
fn gnu_lib_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    // 1) 从 PATH 里的 g++ 位置推断（<prefix>/bin/g++ → <prefix>/lib）
    if let Ok(path) = env::var("PATH") {
        for dir in path.split(';') {
            if dir.is_empty() {
                continue;
            }
            let p = PathBuf::from(dir);
            if p.join("g++.exe").exists() || p.join("g++").exists() {
                if let Some(root) = p.parent() {
                    let lib = root.join("lib");
                    if lib.join("libstdc++.a").exists() {
                        dirs.push(lib.clone());
                        // GCC 内部库目录（含 libgcc.a / libgcc_eh.a）
                        // 实际层级：<prefix>/lib/gcc/<target>/<version>/
                        let gcc_root = lib.join("gcc");
                        if let Ok(targets) = std::fs::read_dir(&gcc_root) {
                            for t in targets.flatten() {
                                let td = t.path();
                                if !td.is_dir() {
                                    continue;
                                }
                                if let Ok(vers) = std::fs::read_dir(&td) {
                                    for v in vers.flatten() {
                                        let vd = v.path();
                                        if vd.join("libgcc.a").exists() {
                                            dirs.push(vd);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 2) 常见安装位置兜底
    for candidate in ["E:/msys2/mingw64/lib", "C:/msys64/mingw64/lib", "C:/Program Files/msys64/mingw64/lib"] {
        let p = PathBuf::from(candidate);
        if p.join("libstdc++.a").exists() {
            dirs.push(p);
        }
    }

    // 去重
    dirs.sort();
    dirs.dedup();
    dirs
}

/// 定位 CMake 可执行文件。
///
/// 优先级：
///   1. 环境变量 `CMAKE_BIN`（用户显式指定）
///   2. PATH 中的 `cmake`（各机器最常见的情况）
///   3. 常见安装目录探测（CMake 未加入 PATH 时兜底）
///
/// 之所以不在 `.cargo/config.toml` 里固化绝对路径：仓库是公开的，
/// 写死本机路径会让 CI 与其他开发机必然失败（os error 3 / 找不到路径）。
fn locate_cmake() -> String {
    // 1) 显式指定
    if let Ok(p) = env::var("CMAKE_BIN") {
        if PathBuf::from(&p).exists() {
            return p;
        }
        panic!(
            "CMAKE_BIN 指向的路径不存在：{p}\n\
             请修正该环境变量，或将其设为 PATH 中 cmake 的完整路径"
        );
    }

    // 2) PATH 中的 cmake
    if let Ok(path) = env::var("PATH") {
        for dir in path.split(';') {
            if dir.is_empty() {
                continue;
            }
            let cand = PathBuf::from(dir).join("cmake.exe");
            if cand.exists() {
                return cand.display().to_string();
            }
        }
    }

    // 3) 常见安装位置兜底（含便携版目录写法）
    let candidates = [
        r"C:\Program Files\CMake\bin\cmake.exe",
        r"C:\Program Files (x86)\CMake\bin\cmake.exe",
        r"C:\tools\cmake\bin\cmake.exe",
        r"D:\tools\CMake\bin\cmake.exe",
    ];
    for c in candidates {
        if PathBuf::from(c).exists() {
            return c.to_string();
        }
    }
    // 便携版：<任意盘>/tools/cmake-3.*/bin/cmake.exe
    for drive in ["C", "D", "E"] {
        let tools = PathBuf::from(format!("{drive}:/tools"));
        if let Ok(entries) = std::fs::read_dir(&tools) {
            for e in entries.flatten() {
                let cand = e.path().join("bin").join("cmake.exe");
                if cand.exists() {
                    return cand.display().to_string();
                }
            }
        }
    }

    panic!(
        "未找到 cmake。请安装 CMake 3.24+ 并加入 PATH，\n\
         或设置环境变量 CMAKE_BIN 指向 cmake.exe 的完整路径"
    );
}

/// 定位 nmake.exe（MSVC NMake 生成器所需）。
///
/// 与 locate_cmake 同思路：PATH 优先，其次常见安装目录。
/// 找不到时返回 None —— 交由 CMake 自行探测，不直接失败
/// （某些环境用 Visual Studio 生成器而非 NMake）。
#[cfg(windows)]
fn locate_nmake() -> Option<PathBuf> {
    if let Ok(p) = env::var("CMAKE_MAKE_PROGRAM") {
        let p = PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    if let Ok(path) = env::var("PATH") {
        for dir in path.split(';') {
            if dir.is_empty() {
                continue;
            }
            let cand = PathBuf::from(dir).join("nmake.exe");
            if cand.exists() {
                return Some(cand);
            }
        }
    }
    // Visual Studio 安装目录下的 nmake（vcvars64 会把它加入 PATH，
    // 但若 PATH 未正确传入，仍可在此兜底）。
    // 安装布局有两种常见形态：
    //   <盘>/Program Files/Microsoft Visual Studio/<版本>/<版本号>/...
    //   <盘>/Microsoft Visual Studio/<版本>/<版本号>/...        （自定义安装根）
    for drive in ["C", "D", "E"] {
        let roots = [
            PathBuf::from(format!("{drive}:/Program Files/Microsoft Visual Studio")),
            PathBuf::from(format!("{drive}:/Microsoft Visual Studio")),
        ];
        for vs_root in roots {
            if !vs_root.is_dir() {
                continue;
            }
            if let Ok(vers) = std::fs::read_dir(&vs_root) {
                for v in vers.flatten() {
                    // 版本目录 → 版本号目录（如 18）→ 版本号（Community/Enterprise/…）
                    let version_dir = v.path();
                    if !version_dir.is_dir() {
                        continue;
                    }
                    if let Ok(editions) = std::fs::read_dir(&version_dir) {
                        for e in editions.flatten() {
                            let tools = e.path().join("VC/Tools/MSVC");
                            if !tools.is_dir() {
                                continue;
                            }
                            if let Ok(tvs) = std::fs::read_dir(&tools) {
                                for tv in tvs.flatten() {
                                    let cand = tv.path().join("bin/Hostx64/x64/nmake.exe");
                                    if cand.exists() {
                                        return Some(cand);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let native_dir = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("无法定位 native/ 目录")
        .join("native");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let build_dir = out_dir.join("native-build");

    let cmake = locate_cmake();

    // 1) 配置
    // --fresh：强制清空 CMake 缓存重新配置，避免 build.rs 源码/生成器逻辑
    //          改变后（尤其 MSVC/GNU 切换）复用到旧的 CXX_FLAGS（如缺少 /utf-8）。
    //          CMake 3.24+ 支持，本项目固定 3.31.6。
    let mut cfg = Command::new(&cmake);
    cfg.arg("--fresh")
        .arg("-S")
        .arg(&native_dir)
        .arg("-B")
        .arg(&build_dir)
        .arg("-DCMAKE_BUILD_TYPE=Release")
        .args(cmake_generator_args());

    #[cfg(windows)]
    {
        // GNU 分支需明确指定编译器，避免 CMake 猜到 MSVC 的 cl.exe。
        // MSVC 分支让 NMake 用 PATH 中的 cl.exe（由 MSVC 环境脚本注入）。
        let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
        if target_env != "msvc" {
            if env::var("CMAKE_C_COMPILER").is_err() {
                cfg.arg("-DCMAKE_C_COMPILER=gcc");
            }
            if env::var("CMAKE_CXX_COMPILER").is_err() {
                cfg.arg("-DCMAKE_CXX_COMPILER=g++");
            }
        } else {
            // NMake 生成器需要找到 nmake.exe。CMake 默认从 PATH 探测，
            // 但当 PATH 中存在多个 CMake / 工具链、或 nmake 位于带空格的路径下时，
            // 探测会失败（"Running 'nmake' '-?' failed with: no such file or directory"）。
            // 显式指定可消除这一不确定性。
            if env::var("CMAKE_MAKE_PROGRAM").is_err() {
                if let Some(nmake) = locate_nmake() {
                    cfg.arg(format!("-DCMAKE_MAKE_PROGRAM={}", nmake.display()));
                }
            }
        }
    }

    let status = cfg
        .status()
        .unwrap_or_else(|e| panic!("无法执行 cmake（{cmake}）：{e}\n请确认 CMake 已安装且在 PATH 中"));

    assert!(
        status.success(),
        "CMake 配置失败（native/ 目录：{native_dir:?}）——构建中止，不得回退"
    );

    // 2) 构建
    let status = Command::new(&cmake)
        .arg("--build")
        .arg(&build_dir)
        .arg("--config")
        .arg("Release")
        .status()
        .unwrap_or_else(|e| panic!("无法执行 cmake --build：{e}"));

    assert!(status.success(), "CMake 构建 native 层失败——构建中止，不得回退");

    // 3) 链接
    println!("cargo:rustc-link-search=native={}", build_dir.display());
    println!("cargo:rustc-link-lib=static=quantnative");

    // 静态化 C++ 运行时（M-9）：产物不得依赖 libstdc++-6.dll / libgcc_s_seh-1.dll
    //
    // 判据：**目标 ABI**，而不是操作系统。
    //   - target_env = "gnu"  → 用 MinGW/GCC，需要 libstdc++/libgcc
    //   - target_env = "msvc" → 用 MSVC，CRT 已由 MSVC 提供，不需要 libstdc++
    //
    // 注意：Windows 上的 GNU toolchain 同样需要 libstdc++，
    // 所以不能用 `#[cfg(not(windows))]` 判断。
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "gnu" {
        // Rust 的 GNU 链接器默认搜索路径不含 MSYS2 的 lib 目录，
        // 必须显式添加，否则找不到 libstdc++.a
        for dir in gnu_lib_dirs() {
            println!("cargo:rustc-link-search=native={}", dir.display());
        }
        println!("cargo:rustc-link-lib=static=stdc++");
        println!("cargo:rustc-link-lib=static=gcc");
        println!("cargo:rustc-link-lib=static=gcc_eh");
    } else {
        println!("cargo:rustc-link-lib=dylib=msvcrt");
    }

    // 让 Cargo 在 native 源码变化时重新触发构建
    println!("cargo:rerun-if-changed={}", native_dir.join("include").display());
    println!("cargo:rerun-if-changed={}", native_dir.join("shim").display());
    println!("cargo:rerun-if-changed={}", native_dir.join("kernel").display());
    println!("cargo:rerun-if-changed={}", native_dir.join("CMakeLists.txt").display());
}
