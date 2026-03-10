# 🛡️ myProxy

[中文](#-中文) | [English](#-english)

---

## 🇨🇳 中文

一款基于 **Tauri v2** 和 **sing-box** 核心的高端跨平台代理客户端。专为性能、视觉优雅和极致稳定性而设计。

![主界面截图](https://raw.githubusercontent.com/username/myProxy/main/assets/preview.png) *(占位符：请替换为实际链接)*

### ✨ 核心特性

- **🚀 性能优先**：采用 Rust 和 sing-box 构建，确保极低资源占用与高吞吐量。
- **🎨 Amber-OLED UI**：高对比度、高端深色主题，配合流体动画与专业字形（Fira Code/Sans）。
- **📡 全协议支持**：支持 VMess, VLESS, Shadowsocks 和 Trojan 协议。
- **🛡️ 强大路由**：支持远程 SRS/YAML 订阅，内置高优先级 DNS 逻辑。
- **📊 实时监控**：实时流量分析图表与直接调取引擎核心的日志流。
- **📦 零配置存储**：数据自动持久化保存于系统标准 AppData 目录。

### 🛠️ 技术栈

- **核心引擎**：[sing-box](https://github.com/SagerNet/sing-box)
- **框架**：[Tauri v2](https://tauri.app/)
- **前端**：React 19 + TypeScript + Zustand
- **图形**：Lucide Icons + Recharts
- **样式**：Modern CSS3 (Glassmorphism / CSS Variables)

### 🚀 快速上手

#### 前置要求
- [Rust](https://www.rust-lang.org/tools/install)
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
3. 启动开发模式:
   ```bash
   npm run tauri dev
   ```

#### 生成发布版本
生成优化后的安装包 (Windows 下为 EXE/MSI):
```bash
npm run tauri build
```

### 📁 项目结构

```text
myProxy/
├── src-tauri/          # Rust 后端 (Tauri)
│   ├── src/
│   │   ├── commands/   # Tauri API 处理器
│   │   ├── core/       # 引擎逻辑 (sing-box 管理器, 配置生成)
│   │   └── lib.rs      # 应用入口与命令注册
│   └── tauri.conf.json # 构建与权限配置
├── src/                # React 前端
│   ├── components/     # 可复用 UI 组件
│   ├── pages/          # 页面 (仪表盘, 代理, 日志)
│   ├── store/          # Zustand 状态管理 (逻辑与同步)
│   └── styles/         # 全局主题与设计令牌
└── package.json        # 前端脚本与依赖
```

### 🔐 安全与稳定

- **路径脱敏**：自动过滤规则标签，防范目录穿越攻击。
- **内存保护**：1000 行日志硬上限，确保系统内存永不溢出。
- **局部隔离**：核心监听地址默认为 `127.0.0.1`，保障隐私。

---

## 🇺🇸 English

A premium, cross-platform proxy client powered by **Tauri v2** and **sing-box**. Designed for performance, visual elegance, and uncompromising stability.

### ✨ Key Features

- **🚀 Performance-First**: Built with Rust and sing-box for minimal overhead and maximum throughput.
- **🎨 Amber-OLED UI**: High-contrast, premium dark theme with fluid animations and professional typography (Fira Code/Sans).
- **📡 Universal Protocols**: Support for VMess, VLESS, Shadowsocks, and Trojan.
- **🛡️ Robust Routing**: Remote SRS/YAML subscription support with high-priority DNS logic.
- **📊 Live Monitoring**: Real-time traffic analytics and direct-stream engine logs.
- **📦 Zero-Config Storage**: Automatic data persistence in standard system directories.

### 🛠️ Tech Stack

- **Core Engine**: [sing-box](https://github.com/SagerNet/sing-box)
- **Framework**: [Tauri v2](https://tauri.app/)
- **Frontend**: React 19 + TypeScript + Zustand
- **Graphics**: Lucide Icons + Recharts
- **Styling**: Modern CSS3 (Glassmorphism / CSS Variables)

### 🚀 Getting Started

#### Prerequisites
- [Rust](https://www.rust-lang.org/tools/install)
- [Node.js](https://nodejs.org/) (v20+)
- [pnpm](https://pnpm.io/) (Recommended) or npm

#### Development
1. Clone the repository:
   ```bash
   git clone https://github.com/CST/myProxy.git
   cd myProxy
   ```
2. Install dependencies:
   ```bash
   npm install
   ```
3. Run in development mode:
   ```bash
   npm run tauri dev
   ```

#### Production Build
To generate the optimized installer (EXE/MSI on Windows):
```bash
npm run tauri build
```

### 📁 Project Structure

```text
myProxy/
├── src-tauri/          # Rust Backend (Tauri)
├── src/                # React Frontend
└── package.json        # Frontend Scripts & Dependencies
```

### 🔐 Security & Safety

- **Path Sanitization**: Automatic protection against directory traversal in rule tags.
- **Isolated Buffers**: 1000-line log cap to ensure system memory is never exhausted.
- **Local Isolation**: Core listeners default to `127.0.0.1` for maximum privacy.

## 📄 License
This project is licensed under the MIT License.
