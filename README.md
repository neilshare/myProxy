# 🛡️ myProxy

[中文](#-中文) | [English](#-english)

---

## 🇨🇳 中文

一款基于 **Tauri v2** 和 **sing-box** 核心的高端跨平台本地网络代理客户端。专为极致性能、视觉优雅和稳定透明的路由流转而设计。

### ✨ 核心特性

- **🚀 性能优先**：采用 Rust 与现代终端代理内核（sing-box）构建，确保极低资源占用与万兆级吞吐量。
- **🎨 Amber-OLED 现代界面**：提供高对比度、深浅色自适应主题，配合毛玻璃动效与平滑动画。
- **🛡️ 强大的代理底层**：支持 `VMess`, `VLESS`, `Shadowsocks`, `Trojan` 协议解析，并对 Base64 不规范的订阅提供容错处理。
- **🌍 智能路由与全局模式**：
  - 支持完整的域名、IP 规则分流配置（支持中国大陆 IP/Domain 自动直连与广告拦截）。
  - **一键全局代理**：动态无缝接管外部网络出口。
- **📡 多模式接管**：
  - **TUN 虚拟网卡模式**：网络层级接管，支持自动 UAC 权限提升。
  - **系统代理模式**：调用 Windows 原生网络选项接口，实现真正意义上的全系统浏览器即时代理（无延迟重载）。
- **📊 监控与诊断**：
  - 内置真实 TCP/ICMP 测速。
  - 沉浸式图表监控下行与上行流量速率。
  - 本地日志持久化，双端保留运行异常用于快速审阅（存储于 `~/.myproxy/logs/`）。
- **📦 零感部署**：
  - 自动静默拉取必要的 `geoip.db` / `geosite.db`。
  - 轻松加入开机自启（带 Windows 注册表挂载）。
  - 数据与核心独立便携化，适应多维分发需求。

### 🛠️ 技术栈

- **核心引擎**：[sing-box](https://github.com/SagerNet/sing-box)
- **前端框架**：[React 19](https://react.dev/) + [Vite](https://vitejs.dev/) + [TypeScript](https://www.typescriptlang.org/)
- **桌面框架**：[Tauri v2](https://tauri.app/) (Rust)
- **状态管理**：Zustand
- **图标与可视化**：Lucide React + Recharts

### 🚀 快速上手

#### 前置要求
- [Rust](https://www.rust-lang.org/tools/install) (1.70+)
- [Node.js](https://nodejs.org/) (v20+)
- [pnpm](https://pnpm.io/) (推荐) 或 npm

#### 开发调试
1. 克隆仓库:
   ```bash
   git clone https://github.com/CST/myProxy.git
   cd myProxy
   ```
2. 安装依赖:
   ```bash
   npm install
   ```
3. 启动开发模式 (热重载集成环境):
   ```bash
   npm run tauri dev
   ```

#### 生产构建
生成优化并包含 Sing-Box 内核绑定的独立安装包：
```bash
npm run tauri build
```

### 🔐 安全与隐私规范
- **配置隔离**：不会上传和分析任何隐私证书与密码。
- **日志自我限制**：日志流转默认设置限制文件大小及日志轮换，防范存储暴涨。
- **自动剥离危险接口**：引擎监听端口防渗透。

---

## 🇺🇸 English

A premium, cross-platform proxy client powered by **Tauri v2** and **sing-box**. Designed for extreme performance, visual elegance, and uncompromising networking stability.

### ✨ Key Features

- **🚀 Performance-First**: Built identically fast using Rust and sing-box backend to ensure maximum throughput with minimal CPU/RAM footprints.
- **🎨 Amber-OLED UI**: High-contrast modern interface with fluid aesthetics, supporting native dark/light modes.
- **🛡️ Universal Protocols**: High-robust parsing for `VMess`, `VLESS`, `Shadowsocks`, and `Trojan` shares. Handles malformed base64 sub-links safely.
- **🌍 Smart Routing & Global Proxy**: 
  - Advanced domestic IP/Domain bypassing out-of-the-box.
  - **True Global Proxy switch** to instantly hot-reload routing topologies.
- **📡 Multi-Mode Bypassing**:
  - **TUN Interface**: Driver-level bridging with automated UI UAC elevation scenarios.
  - **System Proxy**: WinINET hooks combined with native registry broadcasts for immediate global browser proxying (no delays).
- **📊 Real-time Monitoring & Logging**: 
  - Embedded real TCP latencies tracking.
  - Granular bandwidth charts & real-time core log polling in-app (`~/.myproxy/logs/`).
- **📦 Zero-Friction Setup**:
  - Auto-fetches `geoip.db` / `geosite.db` gracefully on missing states.
  - Standard Windows Registry hooks for Autostart.
  - Clean separation into portable configuration stores.

### 🛠️ Tech Stack

- **Core Engine**: [sing-box](https://github.com/SagerNet/sing-box)
- **Frontend Stack**: [React 19](https://react.dev/) + [Vite](https://vitejs.dev/) + TypeScript
- **Desktop Framework**: [Tauri v2](https://tauri.app/)
- **Data Stores**: Zustand
- **Charting**: Recharts

### 🚀 Getting Started

#### Prerequisites
- [Rust](https://www.rust-lang.org/tools/install) (1.70+)
- [Node.js](https://nodejs.org/) (v20+)
- [pnpm](https://pnpm.io/) (Recommended)

#### Development Environment
1. Clone the repo:
   ```bash
   git clone https://github.com/CST/myProxy.git
   cd myProxy
   ```
2. Install frontend packages:
   ```bash
   npm install
   ```
3. Boot hybrid dev-server (Vite + Cargo):
   ```bash
   npm run tauri dev
   ```

#### Production Build
Compile natively coupled NSIS installers (with built-in binaries):
```bash
npm run tauri build
```

### 🔐 Security & Safety
- **Strict Network Isolation**: By default, proxy core bind strictly to local loopbacks (`127.0.0.1`).
- **Memory & Storage Safety**: Rotational file logging boundaries imposed locally.

## 📄 License
This project is licensed under the MIT License.
