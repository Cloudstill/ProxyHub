# ProxyHub 项目规划（PLAN.md）

> **定位**：面向 AI 编程工具的统一应用级代理管理平台（AI Application Proxy Manager）  
> **核心理念**：位于 AI 应用与代理软件（Clash/Mihomo、v2rayN 等）之间的非侵入式管理层——不修改全局系统代理、不使用 DLL 注入或驱动、不需要管理员权限。

---

## 1. 背景与目标

### 1.1 解决的核心痛点
在使用 Antigravity、Claude Desktop、Codex CLI、Cursor、Gemini CLI、OpenCode 等 AI 开发工具时，常见以下网络问题：
1. **登录与初始化失败**：浏览器完成 OAuth 回调，但桌面客户端因未走本地代理导致 `EOF`、`TLS handshake` 失败或连接超时。
2. **多应用策略冲突**：不同 AI 工具需要不同的代理策略（例如 Antigravity/Gemini 走本地代理、Claude 走独立节点、OpenCode 直连、Cursor 继承系统环境）。
3. **旧进程复用导致配置不生效**：Electron/Chromium 架构应用存在单实例锁，若后台仍有旧进程，直接带新环境变量启动会被旧进程接管，导致代理设置看似无效。
4. **排障成本高**：难以快速定位是本地代理端口未监听、DNS 污染、Fake-IP（`198.18.0.0/15`）冲突、TUN 路由异常还是目标 API TLS 握手问题。
5. **CLI 与 GUI 割裂**：图形界面工具需要快捷启动方式，而命令行工具（Codex CLI、Gemini CLI、OpenCode 等）需要无侵入的终端环境注入方案。

### 1.2 项目原则与边界
- **只做管理层，不做代理内核**：不重复造代理客户端，而是统一编排 AI 应用与现有代理软件的协作。
- **非侵入、零权限要求**：通过进程级环境变量注入（以及可选的应用启动参数 / 非侵入式包装脚本）实现，不打补丁、不注入 DLL、不改官方程序目录。
- **桌面端为主，IDE 扩展为辅**：登录初始化早于 IDE 扩展加载，因此以独立桌面客户端作为核心入口；IDE 扩展作为后续可选的状态展示与快捷配置入口。
- **Windows 优先，架构兼容跨平台**：v0.1 聚焦 Windows 10/11 深度适配，平台相关逻辑通过 Trait 隔离，为后续 macOS / Linux 支持留出扩展边界。

---

## 2. 技术选型与开发环境

### 2.1 技术栈
| 模块 | 选型 | 说明 |
| --- | --- | --- |
| 桌面应用框架 | **Tauri 2** | 轻量、原生系统托盘、安全 IPC、低内存占用 |
| 前端界面 | **Vue 3 + TypeScript + Vite** | 组合式 API，搭配 Tailwind CSS + Pinia |
| 进程管理与环境注入 | **Rust `std::process::Command` + `sysinfo`** | 进程级环境变量注入、运行态与旧进程冲突检测 |
| 网络与 TLS 诊断 | **Rust `reqwest` (`rustls-tls`, `socks`) + `tokio`** | HTTP/SOCKS5 代理探测、TLS 握手、目标端点可达性检测 |
| Windows 平台适配 | **`winreg` + `windows` crate** | 已安装应用发现、系统代理读取、`.lnk` 快捷方式生成 |
| 配置持久化 | **JSON（`serde` + `serde_json`）** | 配置文件存储在用户目录，支持一键导出/导入分享 |
| Clash 联动 | **Mihomo External Controller REST API** | 自动读取代理端口、检测 TUN / Fake-IP 状态、代理组信息 |
| 包管理 | **pnpm + Cargo** | 前端依赖与 Rust 工作区管理 |

### 2.2 本地环境现状（已核验）
- Rust / Cargo：`1.96.0`
- Node.js：`v24.17.0`
- pnpm：`11.21.0`
- Git：`2.54.0`

---

## 3. 核心功能设计

### 3.1 应用发现与统一管理（应用管理页）
1. **内置应用适配清单（App Adapters）**：
   - **GUI 类**：Antigravity、Claude Desktop、Cursor
   - **CLI 类**：Codex CLI、Gemini CLI、OpenCode
   - 支持用户**添加自定义应用**（指定可执行路径、应用类型 GUI/CLI、图标缩写、自定义启动参数）。
2. **自动发现机制（Windows）**：
   - 扫描注册表卸载项（`HKCU` / `HKLM` `Uninstall`）与常见安装目录（`%LOCALAPPDATA%\Programs`、`%APPDATA%`）。
   - 对 CLI 工具通过 `PATH` 查找可执行文件（`.exe` / `.cmd` / `.ps1`）。
   - 自动标记“已检测到 / 未安装 / 手动指定”。
3. **四类独立代理模式**：
   - **本地代理（`local_proxy`）**：使用 ProxyHub 全局默认代理（如 `http://127.0.0.1:7897`）。
   - **自定义代理（`custom`）**：为单个应用指定独立协议与地址（HTTP / SOCKS5）、独立 `NO_PROXY` 及额外环境变量。
   - **系统默认（`system`）**：不覆盖代理环境变量，继承当前系统环境。
   - **直连配置（`direct`）**：显式清空 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY`（含大小写变体），避免受全局环境变量干扰。
4. **安全启动与旧进程冲突检测**：
   - 启动前通过进程名/路径检查目标应用是否已有正在运行的实例。
   - 若检测到旧进程（特别是 Electron 单实例应用），提示用户：**“检测到旧进程正在运行，新代理配置可能不会生效”**，并提供「关闭旧进程并重启」或「仍直接启动」选项。
   - 环境变量注入同时写入大写与小写键名（`HTTP_PROXY` / `http_proxy`、`HTTPS_PROXY` / `https_proxy`、`ALL_PROXY` / `all_proxy`、`NO_PROXY` / `no_proxy`），并支持按应用适配追加参数（如 Electron `--proxy-server`、Node `NODE_USE_ENV_PROXY` 等开关）。
5. **快捷入口生成**：
   - 为 GUI 应用一键生成桌面/开始菜单快捷方式（通过 ProxyHub 或独立包装脚本以指定代理启动）。
   - 为 CLI 应用提供「打开已配置代理的终端」以及「生成非侵入式命令包装脚本（Shim）」。

### 3.2 全局代理设置与 Clash 联动（代理设置页）
1. **默认代理配置**：
   - 配置默认代理地址与端口（如 `127.0.0.1:7897`）、默认 `NO_PROXY` 列表（默认 `localhost,127.0.0.1,::1`）。
   - **一键自动探测本地代理端口**：扫描常见代理端口（`7897`, `7890`, `7891`, `10808`, `10809`, `20171` 等）并读取 Windows 系统代理设置作为候选。
2. **Clash / Mihomo External Controller 联动**：
   - 配置 Controller 地址（如 `http://127.0.0.1:9090`）与可选 Secret。
   - 自动读取 `mixed-port` / `port` / `socks-port`，支持一键同步为默认端口。
   - 读取并展示当前是否启用 **TUN 模式** 与 **DNS Fake-IP（`fake-ip` / `redir-host`）**，在可能与环境变量代理冲突时发出提醒。
3. **配置导出与导入**：
   - 支持一键导出/导入标准 JSON 配置（支持脱敏选项，隐藏代理认证密码与 Controller Secret）。
4. **系统托盘与开机自启**：
   - 最小化到托盘，托盘右键菜单支持快速启动已配置应用、查看默认代理连通性、一键打开诊断。

### 3.3 自动化网络诊断与日志分析（网络诊断页）
1. **分层链路诊断（一键体检）**：
   - **Layer 1 本地代理检查**：代理端口是否监听、HTTP CONNECT / SOCKS5 协议握手是否正常。
   - **Layer 2 路由与 DNS 检查**：DNS 解析结果检测、是否命中 Fake-IP 网段（`198.18.0.0/15`）、是否开启系统代理或 TUN 虚拟网卡。
   - **Layer 3 TLS 与目标 API 连通性**：分别以「直连」与「走代理」对比测试关键域名（如 `googleapis.com`、`api.openai.com`、`api.anthropic.com`、`github.com`）的 TLS 握手耗时与 HTTP 状态码。
   - **Layer 4 应用运行态检查**：检查已配置 AI 工具是否存在未通过 ProxyHub 启动的旧进程。
2. **错误日志智能分析**：
   - 提供错误日志粘贴区，基于规则库识别高频故障特征（如 `unexpected EOF`、`TLS handshake timeout`、`ECONNREFUSED`、`407 Proxy Authentication Required`、`self-signed certificate`、Fake-IP 导致的 TLS SNI 异常等），输出通俗原因解释与可执行修复建议。
3. **故障诊断报告导出**：
   - 自动汇总系统信息、应用代理摘要、各层诊断结果与建议，生成脱敏后的 Markdown / JSON 报告，便于复制提交 Issue 或自查。

---

## 4. 界面信息架构（对齐原型设计）

主界面采用简洁清爽的卡片式布局，顶部状态栏 + 3 个核心标签页：

1. **顶部栏（Header & Overview）**
   - 品牌标识：`ProxyHub` · `AI Application Proxy Manager` · 版本号标签
   - 核心指标卡片（3 张）：`已配置应用`、`独立代理`、`默认端口`（带在线/离线状态点）
2. **Tab 1：应用管理**
   - 工具栏：自动扫描、添加自定义应用、导出配置 JSON
   - 应用卡片列表：图标徽章、应用名称、当前代理目标（如 `127.0.0.1:7897` / `独立代理配置` / `继承系统环境` / `不设置应用代理`）、模式标签、运行状态/旧进程冲突提示、快捷操作（启动 / 重启 / 配置 / 测试）
   - 侧边抽屉/弹窗：应用详情编辑（路径、模式、独立代理地址、自定义环境变量、启动参数、创建快捷方式）
3. **Tab 2：代理设置**
   - 默认代理与自动端口探测面板
   - Clash / Mihomo 联动配置与状态面板（端口同步、TUN/Fake-IP 状态）
   - 通用设置（系统托盘、启动行为、配置导入/导出）
4. **Tab 3：网络诊断**
   - 目标应用/代理配置选择器 +「开始诊断」按钮
   - 分层诊断结果卡片（通过 / 警告 / 失败 + 耗时 + 建议）
   - 错误日志粘贴分析面板 +「导出诊断报告」按钮

---

## 5. 目录结构与核心数据模型

### 5.1 推荐仓库目录结构
```text
ProxyHub/
├── PLAN.md                      # 项目规划文档
├── README.md                    # 项目说明文档
├── package.json                 # 前端脚本与依赖（pnpm）
├── tsconfig.json
├── vite.config.ts
├── src/                         # Vue 3 + TypeScript 前端
│   ├── main.ts
│   ├── App.vue
│   ├── api/                     # Tauri invoke 类型安全封装
│   ├── stores/                  # Pinia 状态管理（apps / settings / diagnostics）
│   ├── types/                   # 与 Rust 对齐的 TypeScript 类型定义
│   ├── views/
│   │   ├── AppsView.vue         # 应用管理页
│   │   ├── ProxySettingsView.vue# 代理设置页
│   │   └── DiagnosticsView.vue  # 网络诊断页
│   └── components/              # 统计卡片、应用卡片、编辑抽屉、诊断结果项等
└── src-tauri/                   # Tauri 2 + Rust 后端
    ├── Cargo.toml
    ├── tauri.conf.json
    └── src/
        ├── main.rs
        ├── lib.rs               # Tauri 命令注册与托盘初始化
        ├── config/              # 配置模型、读写与导入导出
        ├── adapters/            # 内置 AI 应用适配器（Antigravity/Claude/Codex/Cursor/Gemini/OpenCode）
        ├── discovery/           # Windows 注册表 / PATH / 常见目录扫描
        ├── launcher/            # 环境变量构建、进程启动、旧进程检测、快捷方式与 CLI 包装
        ├── diagnostics/         # 端口扫描、DNS/Fake-IP/TUN/TLS 检测、日志分析器、报告生成
        ├── clash/               # Mihomo External Controller API 客户端
        └── commands/            # 对前端暴露的 Tauri Commands
```

### 5.2 核心配置 Schema 示例（`config.json`）
```json
{
  "schemaVersion": 1,
  "globalProxy": {
    "protocol": "http",
    "host": "127.0.0.1",
    "port": 7897,
    "noProxy": ["localhost", "127.0.0.1", "::1"]
  },
  "clash": {
    "enabled": false,
    "controllerUrl": "http://127.0.0.1:9090",
    "secret": ""
  },
  "apps": [
    {
      "id": "antigravity",
      "name": "Antigravity",
      "kind": "gui",
      "iconText": "A",
      "executablePath": "C:\\Users\\...\\Antigravity.exe",
      "proxyMode": "local_proxy",
      "customProxy": null,
      "extraArgs": [],
      "extraEnv": {},
      "processNames": ["Antigravity.exe"],
      "singleInstanceWarning": true
    }
  ]
}
```

---

## 6. 分阶段开发里程碑

### Phase 0：项目脚手架与基础架构（预计 0.5–1 天）
- [ ] 初始化 Tauri 2 + Vue 3 + TypeScript + Vite + Tailwind CSS 项目结构
- [ ] 定义前后端一致的数据模型（`AppProfile`、`GlobalProxyConfig`、`DiagnosticReport` 等）
- [ ] 实现本地 JSON 配置持久化与默认内置应用模板初始化
- [ ] 配置基础代码规范与验证脚本（`pnpm typecheck`、`cargo check`、`cargo test`）

### Phase 1：MVP 核心闭环——发现、配置与安全启动（预计 2–3 天）
- [ ] 实现 Windows 应用自动发现（注册表 + 常见目录 + `PATH`）与手动路径选择
- [ ] 实现 4 种代理模式环境变量生成器（含大小写环境变量与 `direct` 模式清理）
- [ ] 实现进程启动器与旧进程冲突检测（支持一键终止旧进程并重新拉起）
- [ ] 完成 **应用管理页** 与 **代理设置页（基础版）** UI，还原原型核心体验
- [ ] 实现配置 JSON 一键导出与导入
- [ ] 端到端实测：使用 ProxyHub 启动 Antigravity / CLI 工具并验证环境变量生效

### Phase 2：网络诊断引擎与故障日志分析（预计 2–3 天）
- [ ] 实现本地常见代理端口探测与 Windows 系统代理读取
- [ ] 实现分层网络诊断：代理握手、DNS & Fake-IP 检测、TUN 网卡检测、TLS 与主流 AI API 端点可达性对比
- [ ] 实现规则驱动的错误日志分析器（覆盖 EOF、TLS 握手失败、连接拒绝、代理鉴权、Fake-IP 等典型错误）
- [ ] 完成 **网络诊断页** UI 与脱敏诊断报告导出（Markdown / JSON）

### Phase 3：Clash 联动、CLI 体验增强与系统托盘（预计 2 天）
- [ ] 接入 Mihomo External Controller API（自动同步端口、TUN/Fake-IP 状态检测）
- [ ] 实现 GUI 应用桌面快捷方式生成（`.lnk`）
- [ ] 实现 CLI 应用一键打开预配代理终端 & 可选 Shim 包装脚本生成
- [ ] 完善系统托盘菜单与最小化常驻、开机自启选项

### Phase 4：打包发布与后续生态（按需推进）
- [ ] Windows 安装包构建（NSIS / MSI）与便携版发布
- [ ] 编写完整 `README.md`、使用文档与 GitHub Release 工作流
- [ ] （可选）macOS 适配层实现
- [ ] （可选）轻量级 VS Code / Open VSX 伴侣扩展（读取 ProxyHub 状态与一键触发诊断/重启）

---

## 7. 关键技术风险与应对策略

| 风险点 | 影响 | 应对方案 |
| --- | --- | --- |
| Electron / Chromium 应用忽略 `HTTP_PROXY` 或复用旧实例 | 配置代理后登录仍失败 | 启动前检测运行中进程并引导干净重启；同时为特定应用提供 `--proxy-server` 参数开关 |
| 部分 Go/Node/Python 工具只认小写或大写环境变量 | 代理配置部分失效 | 注入时同时写入 `HTTP_PROXY`/`http_proxy`、`HTTPS_PROXY`/`https_proxy`、`ALL_PROXY`/`all_proxy`、`NO_PROXY`/`no_proxy`；`direct` 模式同时移除 |
| Clash TUN + 环境变量代理双重叠加或 Fake-IP 冲突 | 出现间歇性 TLS/EOF 异常 | 在诊断引擎与 Clash 联动中明确检测 TUN 和 `198.18.0.0/15` 并发出针对性建议 |
| CLI 工具并非通过 GUI 按钮启动 | 用户在普通终端输入 `codex` / `gemini` 时未命中配置 | 同时支持「从 ProxyHub 打开预设终端」和「生成独立包装命令/PowerShell 函数片段」 |
| 诊断报告或导出配置泄露敏感信息 | 密码或 Clash Secret 意外分享 | 导出前默认对代理用户名/密码、Controller Secret 及本机绝对用户名路径做脱敏处理 |

---

## 8. 启动开发前待确认事项

在进入 Phase 0 初始化代码前，请确认以下 4 个决策点：
1. **首版平台范围**：是否先专注 **Windows 10/11** 完成 v0.1 全流程，macOS 留待 Phase 4？
2. **CLI 工具的代理注入方式**：对于 Codex CLI / Gemini CLI / OpenCode，你更倾向哪种默认体验？
   - 方案 A：从 ProxyHub 一键打开已注入环境变量的终端窗口（零改动系统）
   - 方案 B：同时支持生成独立的快捷包装脚本/Shim 目录（可在任意终端直接调用）
3. **前端样式方案**：是否接受 **Vue 3 + TypeScript + Tailwind CSS**（轻量且最容易做出高颜值、贴近原型的卡片式桌面 UI）？
4. **首版发布目标（v0.1.0）**：是否先按 **Phase 0 → Phase 1 → Phase 2** 顺序交付（即先做出“应用管理 + 代理设置 + 网络诊断”完整可用版），再迭代 Phase 3 的 Clash 联动与托盘增强？
