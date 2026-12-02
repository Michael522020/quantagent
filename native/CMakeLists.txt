cmake_minimum_required(VERSION 3.20)

# ============================================================
# QuantAgent 原生层构建
# ============================================================
# 纪律（CONTRACT.md §1.3）：
#   M-9  C++ 运行时静态链接，不得外泄为运行时 DLL 依赖
#   M-10 Rust 与 C/C++ 工具链 ABI 必须统一
# ============================================================

# MSVC 静态 CRT（/MT）必须在 project() 之前设置才生效，
# 否则 target 已按默认 /MD 创建，后续设置无效。
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")

project(quant_native C CXX)

# MSVC 下源码含中文注释（UTF-8），需强制 cl.exe 用 UTF-8 读取，
# 否则触发 C4819；本项目开启 /WX，故 C4819 会致命。
if(MSVC)
  add_compile_options(/utf-8)
endif()

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release CACHE STRING "" FORCE)
endif()

# ---- C++ 数值层 ----
add_library(quantkernel STATIC
  kernel/quant_kernel.cpp
)

# ---- C 接缝层 ----
add_library(quantshim STATIC
  shim/shim.c
)

target_include_directories(quantkernel PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/include)
target_include_directories(quantshim  PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/include)

# ---- 警告视为错误 ----
if(MSVC)
  target_compile_options(quantkernel PRIVATE /W4 /WX)
  target_compile_options(quantshim  PRIVATE /W4 /WX)
else()
  target_compile_options(quantkernel PRIVATE -Wall -Wextra -Werror)
  target_compile_options(quantshim  PRIVATE -Wall -Wextra -Werror)
  # 静态链接 C++ 运行时，避免产物依赖 libstdc++-6.dll（M-9）
  target_link_options(quantkernel PUBLIC -static-libstdc++ -static-libgcc)
  target_link_options(quantshim  PUBLIC -static-libstdc++ -static-libgcc)
endif()

# 合并为一个静态库供 Rust 链接
add_library(quantnative STATIC
  $<TARGET_OBJECTS:quantkernel>
  $<TARGET_OBJECTS:quantshim>
)
target_include_directories(quantnative PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/include)
if(NOT MSVC)
  target_link_options(quantnative PUBLIC -static-libstdc++ -static-libgcc)
endif()

install(TARGETS quantnative ARCHIVE DESTINATION lib)
install(FILES include/quant_kernel.h DESTINATION include)
