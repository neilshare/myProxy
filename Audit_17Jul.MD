# myProxy 最新代码审计与重构复审报告

**报告日期：** 2026-07-17

**复审日期：** 2026-07-17

**审查范围：** 全仓库，重点复核系统代理所有权、进程生命周期、提权边界、远程下载和前端状态一致性

**技术栈：** Tauri v2、React 19、TypeScript、Rust、Zustand、sing-box

**审查基线：** `81b8bf2`

**最新代码：** `d092828` + 当前工作区 1.0.0 修复（原地修改，未提交）

**关联行动计划：** [ActionPlan_17Jul.MD](ActionPlan_17Jul.MD)

## 1. 结论摘要

本次对最新代码进行了高风险复审、完整修复和修复后独立复审。原报告列出的 Critical、Important 与 Minor 项均已在 1.0.0 工作区修复；独立 reviewer 在实施阶段追加发现的问题也已闭环。

1.0.0 已建立以下核心安全不变量：

- 无 ownership 时绝不修改系统代理；有 ownership 时仅在完整恢复成功后清除持久快照。
- Windows 精确恢复注册表值的存在状态和值；macOS 严格检查每个 `networksetup` 结果并清空空 bypass。
- start/stop/restart/意外退出清理是完整串行事务。
- 后端独立健康监控负责异常退出清理，不依赖 root 日志可读性或前端状态。
- macOS TUN 保存并验证真实 root sing-box PID 与精确路径；Windows stale PID 同样先验证身份。
- 远程下载禁用系统代理，逐跳解析、阻止非公网地址并固定已验证 DNS。

**发布判断：代码层面无已知 Critical/Important；正式发布仍需真实 Windows 与 macOS 管理员权限集成验收。**

修复后独立 reviewer 最终结论：**未发现剩余 Critical 或 Important。**

## 1.1 1.0.0 修复结果矩阵

| 原发现 | 结果 |
| --- | --- |
| C1 / I1 系统代理所有权与恢复重试 | 已修复：持久 ownership、无 ownership no-op、失败保留快照、pending recovery 阻止覆盖 |
| C2 Windows 无损恢复 | 已修复：server/override present/absent 与 enable 独立恢复，Windows 严格 Clippy 通过 |
| C3 生命周期竞态 | 已修复：operation mutex 覆盖完整事务，restart 依赖 stop 成功 |
| C4 意外退出 | 已修复：独立后端 PID 监控触发清理、Error lifecycle、托盘和前端事件 |
| I2 / I7 提权和 stale PID | 已修复：真实 PID、精确路径、持久记录、身份校验、TERM/KILL 与失败保留记录 |
| I3 macOS 命令结果 | 已修复：统一严格检查 `networksetup`，多服务汇总错误，空 bypass 使用 `Empty` |
| I4 规则 tag | 已修复：ASCII lowercase canonical、设备名防护、碰撞拒绝、旧数据与缓存迁移 |
| I5 前端回滚 | 已修复：start/restart 失败和 post-start 同步失败均尝试 `stop_proxy`，分别报告回滚错误 |
| I6 SSRF | 已修复：禁用代理、阻断本机/私网/link-local/metadata、逐跳校验与 DNS pin |
| M1 / M2 | 已修复：字段 selector；监听 generation 和无条件 unlisten |
| P2 原子写/CI/卫生 | 已修复：唯一 `create_new` 临时文件、Windows `MoveFileExW`、Unix 0600、双平台 CI、删除泄密临时脚本和失效 gitlink |

## 2. 变更概览

本轮复核覆盖以下两个已进入主分支的提交：

- `8744881`：代理生命周期、安全边界、下载逻辑和前端状态管理重构。
- `d092828`：Rust 依赖锁文件安全升级。

相对 `81b8bf2`：

- 修改 36 个文件。
- 新增 682 行。
- 删除 957 行。

## 3. 已确认有效的改进

| 领域 | 已确认结果 |
| --- | --- |
| WebView 权限 | 已移除前端 `shell:allow-spawn`，通用 shell spawn 不再暴露给 WebView |
| CSP | 已启用限制性 CSP，脚本仅允许应用自身来源 |
| 远程下载 | 已集中处理 URL scheme、超时、重定向次数、HTTP 状态和实际流式读取大小 |
| 敏感 URL | Rust 下载错误使用去 URL 化错误，订阅下载日志不再直接记录完整 URL |
| 配置校验 | 模式、节点存在性和端口范围已有明确校验，避免 `u16` 截断 |
| Clash API | 使用会话级随机 secret，并检查非成功 HTTP 响应 |
| 前端路由 | 固定六页路由改为类型化 Hash 路由，所有页面懒加载 |
| 前端依赖 | 已移除 `react-router-dom` 和 `react-syntax-highlighter` |
| 依赖漏洞 | `quick-xml` 和 `rustls-webpki` 已升级，当前 Rust/前端漏洞扫描均为 0 |

这些改进应保留，但不能抵消下面的系统状态损坏和进程所有权问题。

## 4. 最新发现

> 以下为修复前发现的审计记录；当前处理结果以 1.1 节矩阵为准。

### 4.1 Critical：发布阻断问题

#### C1. 无快照会被解释为“允许禁用系统代理”

**位置：**

- `src-tauri/src/core/mod.rs:13-19`
- `src-tauri/src/commands/proxy.rs:190-193`
- `src-tauri/src/commands/proxy.rs:285-288`
- `src-tauri/src/core/sysproxy.rs:653-658`
- `src-tauri/src/lib.rs:12-15`

`cleanup_proxy_runtime` 在没有保存快照时调用 `disable_system_proxy`。因此，下列情况都可能修改 myProxy 从未取得所有权的系统代理：

- 模式或节点校验失败，尚未来得及保存快照。
- 代理尚未运行时调用停止。
- TUN/off 路径未保存快照却执行禁用。
- Rust panic hook 无条件禁用系统代理。

Windows 的禁用逻辑还会删除 `ProxyServer` 和 `ProxyOverride`，属于用户配置数据损坏。

**正确不变量：** 无快照且 myProxy 未修改系统代理时，清理必须是 no-op；只有明确记录“本应用已修改系统代理”时才能恢复对应快照。

#### C2. Windows 快照恢复不是无损恢复

**位置：** `src-tauri/src/core/sysproxy.rs:327-341`

当用户原代理处于关闭状态时，恢复逻辑只写回 `ProxyEnable=0`，没有恢复之前保存的 `ProxyServer` 和 `ProxyOverride`。当原值不存在时，也没有删除 myProxy 写入的值。

这意味着即使快照存在，启用状态、服务器和绕过列表三者仍不能按原始“存在/不存在和值”完整恢复。

#### C3. 生命周期状态枚举没有真正串行化启停操作

**位置：**

- `src-tauri/src/commands/proxy.rs:214-230`
- `src-tauri/src/commands/proxy.rs:315-375`

`start_proxy` 设置 `Starting` 后立即释放锁。并发的 `stop_proxy` 可以清理并设置 `Idle`，而原启动任务随后仍继续启动 sing-box、修改系统代理并最终写入 `Running`。

结果是用户发出停止请求后，系统仍可能留下活动代理或 TUN 进程。

#### C4. 核心意外退出后未执行后端清理

**位置：**

- `src-tauri/src/core/singbox.rs:663-672`
- `src/App.tsx:84-88`
- `src/store/proxyStore.ts:385-391`

健康监控发现 sing-box 退出后只发送 `singbox-error`。前端将 `isConnected` 设为 false，但不会调用 `stop_proxy`；后端生命周期仍是 `Running`，系统代理也可能继续指向已经失效的本地端口。

这会造成两个后果：

- 用户网络可能中断。
- UI 显示未连接，但重新连接被后端以 `Proxy is busy: Running` 拒绝。

异常进程退出必须由后端触发所有权感知的清理和生命周期转换，不能依赖前端状态修正。

### 4.2 Important：应在下一发布前修复

#### I1. 恢复失败后快照永久丢失，restart 忽略停止失败

**位置：**

- `src-tauri/src/core/mod.rs:14-16`
- `src-tauri/src/commands/proxy.rs:327-341`
- `src-tauri/src/commands/proxy.rs:358-359`

当前代码在调用恢复前就对快照执行 `take()`。恢复失败时无法重试；`stop_proxy` 仍写入 `Idle`；`restart_proxy` 丢弃 stop 的错误并继续启动，可能把 myProxy 自己的代理设置再次保存为“原始状态”。

#### I2. macOS TUN 管理的是 `osascript` PID，不是 sing-box PID

**位置：**

- `src-tauri/src/core/singbox.rs:424-442`
- `src-tauri/src/core/singbox.rs:726-735`

`child.id()` 返回 `osascript` 的 PID。杀死该 PID 不能证明 root sing-box 子进程已终止，可能残留提权进程和 TUN 路由。

#### I3. macOS 代理写操作忽略 `networksetup` 非零退出码

**位置：**

- `src-tauri/src/core/sysproxy.rs:581-610`
- `src-tauri/src/core/sysproxy.rs:617-629`
- `src-tauri/src/core/sysproxy.rs:688-700`

启用/禁用流程只检查命令是否成功创建，不检查执行结果；验证失败还被转换成成功。生命周期可能显示 Running/Idle，但真实系统代理没有应用或没有恢复。

#### I4. 默认规则订阅会下载成功但永远不生效

**位置：**

- `src/pages/Rules/index.tsx:52-61`
- `src-tauri/src/commands/rules.rs:139-160`
- `src-tauri/src/core/config_gen.rs:318-345`

UI 默认 tag 是 `Remote Rule`；刷新命令将其净化成 `RemoteRule.srs`；配置生成器却拒绝原始 `Remote Rule`。因此默认工作流表面刷新成功，实际生成配置时跳过该规则。

#### I5. 启动后的热更新失败没有回滚已启动代理

**位置：** `src/store/proxyStore.ts:268-288`

`start_proxy` 成功后如果 `update_proxy_settings` 失败，前端只设置未连接，没有调用 `stop_proxy`。sing-box 和系统代理仍可能处于活动状态。

#### I6. 规则预览仍可访问本机和私有网络 HTTP 服务

**位置：**

- `src-tauri/src/core/http.rs:5-38`
- `src-tauri/src/commands/rules.rs:171-178`

下载器只限制为 HTTP/HTTPS，没有限制 loopback、私网、link-local 或云 metadata 地址，重定向也未逐跳验证目标。`get_rule_set_content` 会把响应正文返回 WebView，形成跨 WebView 权限边界的 SSRF/内部 HTTP 读取能力。

如果产品需要局域网订阅，应设计显式可信来源或用户确认策略，而不是默认开放所有地址。

#### I7. stale PID 清理没有验证进程身份

**位置：** `src-tauri/src/core/singbox.rs:151-166`

启动时仅根据 PID 文件终止进程。PID 被复用后可能误杀无关进程。终止前必须验证可执行文件路径、所有者和预期启动身份。

### 4.3 Minor：质量与性能问题

#### M1. Zustand selector 重构未完全落实

**位置：**

- `src/pages/Rules/index.tsx:10-21`
- `src/pages/Traffic/index.tsx:49-52`

这两个页面仍订阅整个 store，与报告中“统一使用 selector”的结论不完全一致，会产生无关重渲染。

#### M2. 流量监听存在停止失败后的监听器泄漏窗口

**位置：** `src/store/trafficStore.ts:45-92`

如果 `stop_traffic_push` invoke 失败，前端不会执行 unlisten，却仍将 `isPolling` 设为 false。下一次启动可能注册额外监听器并覆盖唯一的 unlisten 引用。

#### M3. 最高风险路径缺少行为测试

当前测试没有覆盖：

- 无快照清理必须 no-op。
- Windows 注册表值存在/不存在的无损恢复。
- start/stop 并发顺序。
- 恢复失败后的快照重试。
- macOS 多服务命令失败。
- 默认规则 tag 的端到端生效。
- 分块超限、重定向和私网地址策略。
- 提权进程真实所有权。

## 5. 安全与依赖审计

### 5.1 Rust

初次审计发现 6 个漏洞：

- `quick-xml 0.38.4`：`RUSTSEC-2026-0194`、`RUSTSEC-2026-0195`。
- `rustls-webpki 0.103.9`：`RUSTSEC-2026-0049`、`0098`、`0099`、`0104`。

已升级：

- `plist 1.8.0 → 1.10.0`
- `quick-xml 0.38.4 → 0.41.0`
- `rustls-webpki 0.103.9 → 0.103.13`

最新 `cargo audit`：**0 个已知漏洞，21 条允许的 warning**。warning 主要来自 Tauri Linux GTK3 传递依赖，以及 `anyhow`、`glib`、`rand` 等目前不能独立消除的上游警告。

### 5.2 前端

最新 `npm audit --omit=dev`：**0 个漏洞**。

## 6. 1.0.0 最新验证结果

| 检查 | 结果 |
| --- | --- |
| `npm run lint` | 通过 |
| `npm run build` | 通过；存在 proxyStore 动态/静态重复导入提示 |
| `npm audit --omit=dev` | 0 个漏洞 |
| `cargo test` | 20/20 通过 |
| macOS `cargo clippy --all-targets --all-features -- -D warnings` | 通过 |
| Windows target strict Clippy | 通过：`x86_64-pc-windows-msvc` |
| `cargo audit` | 0 个漏洞，21 条 warning |
| `git diff --check` | 通过 |

前端构建仍提示 `proxyStore.ts` 同时被静态与动态导入，因此该动态导入不会形成独立 chunk；不影响正确性或发布安全门禁。

新增测试覆盖 ownership 初始状态、operation mutex 串行、Windows present/absent 恢复规划、规则 canonical、私网/metadata 地址阻断、原子替换与 0600 权限。真实系统代理和管理员进程测试会修改宿主网络状态，本轮未自动执行。

## 7. 发布与合并判断

**Ready to release：Conditional。**

代码修复和静态/自动化门禁已通过，但在正式制作 1.0.0 安装包前仍需：

- 在真实 macOS 上验证 system/TUN 启停、强杀 root sing-box 和代理恢复。
- 在真实 Windows 上验证注册表 present/absent 组合、异常退出和 stale PID 拒绝误杀。

代码层面不再存在独立 reviewer 已知的 Critical/Important；平台实测边界见 [ActionPlan_17Jul.MD](ActionPlan_17Jul.MD)。

## 8. 仓库卫生与验证边界

- 两个没有对应 `.gitmodules` 的 `.claude/worktrees/*` gitlink 已删除。
- 包含明文订阅令牌的临时 `test_sub.rs` 已从版本库删除；该令牌应视为已泄露并在服务端轮换。
- `stash@{0}: codex-pre-remote-merge` 在最终验证前暂时保留，避免丢失历史恢复点。
- 本轮没有执行会请求管理员权限或修改真实系统网络状态的端到端测试。
- Windows 已通过目标交叉编译和严格 Clippy，但未在 Windows 宿主运行。

## 9. 总结

1.0.0 已完成权限边界、系统代理 ownership、事务性生命周期、异常退出恢复、提权 PID 所有权、远程 URL 信任、原子持久化、前端回滚与仓库卫生修复。

下一步仅剩真实平台验收：macOS 管理员 TUN/system 模式和 Windows 注册表/进程异常路径。通过后即可把发布判断从 Conditional 更新为 Ready。
