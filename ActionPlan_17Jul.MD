# myProxy 审计行动计划

**制定日期：** 2026-07-17

**适用代码：** `d092828`

**来源：** [Audit_17Jul.MD](Audit_17Jul.MD) 最新代码复审

**当前实施状态：** 代码修复完成；等待真实 Windows 与 macOS 管理员权限集成验收

**目标版本：** `1.0.0`

## 1. 执行原则

- 先修复会损坏系统状态、残留提权进程或造成生命周期竞态的问题。
- 每个 P0 项必须先增加可失败的行为测试，再实现修复。
- 清理逻辑不得把“没有快照”解释为“允许修改用户系统代理”。
- restart 必须是 stop 成功后的事务性操作，不得吞掉清理错误。
- 平台命令必须检查真实退出状态，不能只检查进程是否创建成功。
- P0 未全部通过前，不制作正式发布包。

## 2. P0：发布阻断项

### P0-1 建立系统代理所有权模型

**目标：** myProxy 只恢复自己明确修改过的系统代理状态。

**涉及文件：**

- `src-tauri/src/core/state.rs`
- `src-tauri/src/core/mod.rs`
- `src-tauri/src/commands/proxy.rs`
- `src-tauri/src/core/sysproxy.rs`
- `src-tauri/src/lib.rs`

**实施内容：**

1. 用明确状态替代裸 `Option<ProxyState>`，至少包含 snapshot、是否已修改系统代理、是否等待恢复。
2. 没有 snapshot 且没有 ownership 时，cleanup 对系统代理必须 no-op。
3. 所有会修改系统代理的模式必须先成功捕获快照；TUN 若不需要系统代理则完全不修改。
4. 恢复成功后才能清除 snapshot；失败时保留以便重试。
5. panic hook 不得无条件禁用系统代理。崩溃恢复应使用持久化、可验证的所有权记录。

**验收条件：**

- 非法模式、非法节点、空闲 stop 和启动前失败均不调用 enable/disable/restore。
- TUN 模式测试明确证明系统代理保持不变，或证明已快照并完整恢复。
- 恢复失败后 snapshot 仍存在，第二次清理可以成功重试。

**状态：** 已完成。系统代理快照先持久化再取得 ownership；无 ownership 的 cleanup 为 no-op；恢复失败保留快照并阻止再次 start；启动时恢复中断会话。

### P0-2 无损恢复 Windows 代理注册表

**目标：** 精确恢复 `ProxyEnable`、`ProxyServer` 和 `ProxyOverride` 的值及存在状态。

**涉及文件：** `src-tauri/src/core/sysproxy.rs`

**实施内容：**

1. 快照记录每个注册表值是 present 还是 absent，而不只是 `Option` 的业务含义。
2. 恢复时先恢复/删除 server 与 override，再恢复 enable。
3. 禁止在没有 ownership 的 cleanup 中删除注册表值。

**验收条件：**

- 覆盖原代理开启/关闭与两个字符串值 present/absent 的组合测试。
- 每种组合清理后与操作前完全一致。

**状态：** 已完成。Windows 按 present/absent 独立恢复或删除字符串值，最后恢复 `ProxyEnable`；纯逻辑组合测试已覆盖。

### P0-3 串行化 start/stop/restart

**目标：** 任意时刻只有一个生命周期事务可以修改进程和系统代理。

**涉及文件：**

- `src-tauri/src/core/state.rs`
- `src-tauri/src/commands/proxy.rs`

**实施内容：**

1. 增加独立 operation mutex，覆盖完整 start/stop/restart 流程；或使用 generation/cancellation token 实现等价保证。
2. stop 在 Starting 时必须取消并等待启动任务回滚，不能先写 Idle 后让启动继续。
3. restart 必须在 stop 和系统代理恢复成功后才能 start。
4. cleanup 失败时生命周期进入 Error，不得显示 Idle。

**验收条件：**

- 并发 start/start 只有一个成功。
- start 过程中 stop 的最终状态只能是 Idle，且无进程、无代理修改残留。
- stop 失败时 restart 不会启动新进程。

**状态：** 已完成。完整 start/stop/restart/异常退出清理由 operation mutex 串行；restart 不再吞 stop 错误；cleanup 失败进入 Error。

### P0-4 核心意外退出时由后端完成清理

**目标：** sing-box 意外退出后自动恢复系统代理并同步后端、托盘和前端状态。

**涉及文件：**

- `src-tauri/src/core/singbox.rs`
- `src-tauri/src/core/state.rs`
- `src-tauri/src/commands/proxy.rs`
- `src/store/proxyStore.ts`

**实施内容：**

1. 健康监控检测到真实进程退出后，在后端触发 ownership-aware cleanup。
2. 生命周期进入 Error 或 Idle，并更新托盘。
3. 前端事件只展示后端最终状态，不再成为清理责任方。
4. 允许用户在清理完成后重新连接。

**验收条件：**

- 强制终止 sing-box 后，系统代理在限定时间内恢复。
- 后端不再停留在 Running。
- UI 显示错误后能够再次连接。

**状态：** 已完成。独立 PID 健康任务不依赖日志可读性，异常退出由独立后端任务清理、更新 lifecycle/托盘并通知前端。

### P0-5 可靠控制 macOS 提权 sing-box 进程

**目标：** stop/restart/exit 能控制真实的 root sing-box，而不是 `osascript` 包装进程。

**涉及文件：** `src-tauri/src/core/singbox.rs`

**实施内容：**

1. 采用受控 privileged helper/service，或由 root wrapper 安全写出真实 child PID 并提供终止接口。
2. PID 文件包含可验证身份信息，禁止只依赖裸 PID。
3. 优先优雅终止，超时后再强制终止，并检查结果。

**验收条件：**

- TUN 启动后记录的 PID 对应真实 sing-box 可执行文件。
- stop、restart、正常退出和启动失败均不残留 root sing-box 或 TUN 路由。
- 无法验证身份时拒绝终止进程。

**状态：** 已完成。macOS AppleScript 返回真实 root child PID，PID 与精确可执行路径持久化；停止和 stale cleanup 均先验证身份，再执行 TERM→等待→KILL。

## 3. P1：下一发布前完成

**总体状态：已完成。**

### P1-1 严格处理 macOS `networksetup` 结果

- 所有写操作复用 `run_networksetup`。
- 非零退出码和验证失败必须返回错误并触发回滚。
- 多服务恢复需要汇总错误，同时尽量继续恢复其他服务。

**验收：** 模拟任一服务失败时，调用方得到失败，生命周期不显示成功。

### P1-2 统一规则 tag 的规范化与持久化

- 在保存边界产生唯一 canonical tag。
- UI、持久化、刷新、缓存文件和 config generation 使用同一值。
- 拒绝 canonical tag 冲突。

**验收：** 空 tag 使用默认值创建、刷新、重启后仍能加载对应规则集。

### P1-3 修复 post-start 前端回滚

- `start_proxy` 成功后的任何同步/热更新失败必须调用 `stop_proxy`。
- 单独报告原始错误和回滚错误。

**验收：** 模拟 `update_proxy_settings` 失败后无进程、无系统代理残留。

### P1-4 定义远程 URL 信任策略

- 对规则预览默认拒绝 loopback、私网、link-local 和 metadata 地址。
- 每次重定向都重新校验目标。
- 如果局域网订阅是产品需求，使用显式设置和用户确认，而不是默认开放。

**验收：** 初始 URL 和重定向均不能访问受限地址；允许来源仍可正常下载。

### P1-5 验证 stale PID 身份并传播终止错误

- 根据可执行文件路径、进程所有者和记录的启动身份验证进程。
- 终止失败必须返回错误，不能继续报告 cleanup 成功。

**验收：** PID 指向非 sing-box 进程时只删除无效记录，不终止该进程。

## 4. P2：质量和维护性

**总体状态：已完成。** 已补字段 selector、监听 generation 清理、跨平台原子写与 Unix 0600、仓库临时文件/gitlink 清理，以及 macOS/Windows CI 门禁。

### P2-1 完成 Zustand selector 与流量监听清理

- Rules、Traffic 改用字段 selector 或 shallow tuple。
- 无论后端 stop invoke 是否成功，前端都释放自己的事件监听。
- 为快速 connect/disconnect 添加监听器数量测试。

### P2-2 原子写入与敏感文件权限

- nodes、rules、proxy state 和生成配置使用临时文件加原子替换。
- Unix 敏感配置明确使用仅当前用户可读写权限。

### P2-3 清理仓库卫生问题

- 确认并删除无 `.gitmodules` 的 `.claude/worktrees/*` gitlink。
- 确认 `test_sub.rs` 是否为正式测试，必要时迁入测试目录或删除。
- 发布稳定后清理 `stash@{0}: codex-pre-remote-merge`。

### P2-4 CI 安全门禁

至少固定运行：

- `npm run lint`
- `npm run build`
- `npm audit --omit=dev`
- `cargo test`
- `cargo clippy --all-targets --all-features -- -D warnings`
- `cargo audit`

## 5. 推荐执行顺序

1. P0-1 与 P0-2：先建立可验证的代理所有权和无损恢复。
2. P0-3：把启停流程变成单事务。
3. P0-4 与 P0-5：补齐异常退出和提权进程控制。
4. 运行平台集成测试，确认 P0 全部验收。
5. 执行 P1-1 至 P1-5。
6. 完成 P2 与 CI 门禁。
7. 重新执行一次独立代码评审并更新发布判断。

## 6. 完成定义

满足以下条件后才能把审计状态改为“可发布”：

- 所有 P0 和 P1 验收项通过。
- macOS 与 Windows 至少各完成一次真实启停、异常退出和系统代理恢复测试。
- 自动化测试、Clippy、前端 lint/build、npm audit、cargo audit 全部通过。
- 独立 reviewer 不再发现 Critical 或 Important 问题。
- 审计报告中的发布判断更新为 Ready。

## 7. 2026-07-17 实施结果

- 版本已从 `0.3.0` 提升至 `1.0.0`：npm、Cargo、Tauri 配置、锁文件和 User-Agent 已同步。
- macOS 本机：20 个 Rust 单元测试、严格 Clippy、前端 lint/build、npm audit、cargo audit 通过。
- Windows：`x86_64-pc-windows-msvc` 严格 Clippy 交叉检查通过。
- 独立代码 reviewer 在修复过程中追加发现的恢复覆盖、root PID 健康检查、Windows 原子替换、系统代理 crash recovery、无代理下载、规则迁移等问题均已回补。
- 尚未执行会真实修改系统网络状态或弹出管理员授权的端到端测试；因此“实现完成”，但正式发布仍需在 Windows 与 macOS 各执行一次真实启停、异常退出和恢复验收。
