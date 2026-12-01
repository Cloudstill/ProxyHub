# ProxyHub

> 面向 AI 编程工具的统一应用级代理管理平台（AI Application Proxy Manager）

ProxyHub 是一个位于 **AI 应用** 与 **本地代理软件（Clash Verge / Mihomo / v2rayN 等）** 之间的轻量桌面管理层，基于 **Tauri 2 + Rust + Vue 3 + TypeScript** 构建。

- **非侵入式**：无需 DLL 注入、无需驱动、无需管理员权限、不修改系统全局代理及官方程序文件。
- **应用级独立策略**：支持为 Antigravity、Claude Desktop、Codex CLI、Cursor、Gemini CLI、OpenCode 以及任意自定义工具独立配置 `本地代理` / `自定义代理` / `系统默认` / `直连配置`。
- **防旧进程冲突**：自动识别单实例 Electron 应用的后台旧进程，避免新代理环境变量失效，提供一键结束并重启。
- **全链路网络诊断**：分层检测代理端口、DNS 与 Fake-IP (`198.18.0.0/15`)、Clash TUN 状态、Google / OpenAI / Anthropic / GitHub API 的 TLS 握手，并内置报错日志智能分析与脱敏 Markdown 报告导出。
- **Clash / Mihomo 联动与快捷入口**：自动读取 External Controller 端口与 TUN/Fake-IP 状态，一键生成桌面代理快捷方式（`.lnk`）与非侵入式 CLI 命令包装脚本（`.cmd` Shim）。

## 本地开发

环境要求：当前稳定版 Rust（使用仓库锁文件）、Node.js 22、pnpm 10（Windows 需安装 WebView2 Runtime 与 MSVC Build Tools）。

```bash
# 安装前端依赖
pnpm install

# 启动 Tauri 桌面开发模式
pnpm tauri dev

# 仅检查前端类型并构建
pnpm build

# 运行 Rust 单元测试（先完成上面的前端构建）
cargo test --locked --manifest-path src-tauri/Cargo.toml

# 运行 Chromium 渲染层回归测试
pnpm exec playwright install chromium
pnpm test:renderer

# 构建用于内部验收的未签名 Windows NSIS 安装包
pnpm tauri build --ci --bundles nsis --no-sign -- --locked
```

渲染层测试会构建新产物，并在 Chromium 中验证代理模式切换、脱敏预览和诊断入口。
其中诊断测试只模拟 Tauri IPC，不访问外部网络，不代表 Windows 客户端实机验证。
CI 另在 Windows 上运行原生 Rust 测试并产出未签名的 NSIS 验收包。发布前请完成 [Windows 发布验收清单](./docs/release-checklist.md)。

更多架构设计与路线图请参见 [PLAN.md](./PLAN.md)。
