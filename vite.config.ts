import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  // Tauri 用 file:// 协议加载，base 必须是相对路径
  base: "./",
  build: {
    target: "es2020",
    // 关闭 sourcemap 以减小体积（AC-29 ≤ 25MB）
    sourcemap: false,
    minify: "esbuild",
  },
  // Tauri 开发时固定端口，避免后端 IPC 找不到
  server: {
    port: 1420,
    strictPort: true,
  },
});
