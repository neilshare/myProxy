# myProxy - Windows 网络代理客户端

`myProxy` 是一款基于 Tauri v2 和 React 构建的高性能 Windows 网络代理客户端。它集成 `sing-box` 核心，提供极简且现代化的用户界面，支持多种代理模式和高级系统集成。

---

## 核心功能

- **多模式支持**:
  - **系统代理 (System Proxy)**: 自动配置 Windows 系统 HTTP/HTTPS 代理。
  - **TUN 模式**: 基于虚拟网卡的全局代理，支持所有应用程序（需管理员权限）。
  - **直连模式 (Direct)**: 一键关闭代理，恢复原生网络。
- **现代化 UI/UX**:
  - 沉浸式深色模式界面，采用玻璃拟物化设计。
  - 基于 `recharts` 的实时流量图表。
  - 响应式导航，包含 概览、代理、规则、日志、流量 和 设置 页面。
- **高级系统集成**:
  - **系统托盘快捷操作**: 无需打开窗口，直接右键托盘图标即可快速切换代理模式。
  - **开机自启动**: 支持在设置中开启静默开机自启动。
  - **实时延迟测试**: 使用 Rust 原生探测技术，动态检测节点的真实 TCP 连通性。
  - **自动 UAC 权限**: 内置管理员权限申请逻辑，确保 TUN 模式驱动正常安装与运行。
- **灵活的配置管理**:
  - 支持主流订阅格式解析 (Clash YAML, V2Ray Base64, sing-box JSON)。
  - 自定义分流规则，包含域名关键字、后缀、GeoSite 和 GeoIP。
  - 内建 DNS 优化，支持 DoH/DoT 及 CN 流量分流。

## 技术栈

- **后端**: Rust + [Tauri v2](https://v2.tauri.app/)
  - 使用 `sidecar` 模式集成 [sing-box](https://github.com/SagerNet/sing-box) 核心。
  - `winreg` 注册表操作实现系统级设置。
- **前端**: React 19 + TypeScript + Vite
  - **状态管理**: Zustand (持久化存储用户偏好)。
  - **UI 库**: Lucide Icons + Tailwind-like CSS Modules.
  - **国际化**: i18next (支持中英文)。

## 开发与编译

### 环境准备
- [Rust](https://www.rust-lang.org/tools/install) (stable)
- [Node.js](https://nodejs.org/) (v18+)
- `sing-box.exe` (需放入 `src-tauri/bin/` 目录)

### 运行开发环境
```bash
npm install
npm run tauri dev
```

### 构建生产包
```bash
npm run tauri build
```
构建产物位于 `src-tauri/target/release/bundle/`。

---

# myProxy - Windows Network Proxy Client

`myProxy` is a high-performance Windows network proxy client built with Tauri v2 and React. Integrating the `sing-box` core, it provides a minimalist and modern user interface with support for multiple proxy modes and deep system integration.

## Key Features

- **Multi-Mode Support**:
  - **System Proxy**: Automatically configures Windows system HTTP/HTTPS proxy settings.
  - **TUN Mode**: Global proxying based on a virtual network interface, supporting all applications (requires admin privileges).
  - **Direct Mode**: Instantly disable proxies and restore native networking.
- **Modern UI/UX**:
  - Immersive dark mode interface with glassmorphism design.
  - Real-time traffic visualization powered by `recharts`.
  - Responsive navigation including Dashboard, Proxies, Rules, Logs, Traffic, and Settings.
- **Advanced System Integration**:
  - **System Tray Shortcuts**: Quickly switch proxy modes via right-click on the tray icon without opening the main window.
  - **Auto-Start**: Support for silent auto-start on system boot, configurable in settings.
  - **Real-Time Latency Testing**: Rust-native probing technology for accurate TCP connection testing.
  - **Automatic UAC Elevation**: Built-in logic to request administrator privileges for seamless TUN driver management.
- **Flexible Configuration Management**:
  - Support for popular subscription formats (Clash YAML, V2Ray Base64, sing-box JSON).
  - Customizable routing rules including domain keywords, suffixes, GeoSite, and GeoIP.
  - Built-in DNS optimization with support for DoH/DoT and CN traffic routing.

## Tech Stack

- **Backend**: Rust + [Tauri v2](https://v2.tauri.app/)
  - Integrates [sing-box](https://github.com/SagerNet/sing-box) core via the `sidecar` pattern.
  - `winreg` for system-level registry manipulations.
- **Frontend**: React 19 + TypeScript + Vite
  - **State Management**: Zustand (with persistent storage for user preferences).
  - **UI Components**: Lucide Icons + custom polished CSS.
  - **I18n**: i18next (English & Chinese support).

## Development & Build

### Prerequisites
- [Rust](https://www.rust-lang.org/tools/install) (stable)
- [Node.js](https://nodejs.org/) (v18+)
- `sing-box.exe` (placed in the `src-tauri/bin/` directory)

### Running in Dev Mode
```bash
npm install
npm run tauri dev
```

### Building for Production
```bash
npm run tauri build
```
The build outputs are located in `src-tauri/target/release/bundle/`.

---

**Author**: Neil Z
