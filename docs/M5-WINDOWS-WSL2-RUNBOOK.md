# Windows + WSL2 本地 M5 人工验收操作说明

## 目的与边界

本说明用于在 Windows 电脑上执行 TeamWork M5 的本地/隔离人工验收。它复用仓库现有的 Bash、Wrangler、临时 D1 和 Node Playwright 入口，不连接 Cloudflare 远程 Worker/D1，不使用生产数据或真实员工账号。

当前仓库的人工入口是 `crates/task-worker/scripts/ui-smoke.sh`，依赖 POSIX shell 工具和交互式 GUI。请在 WSL2 Ubuntu 中执行，不要直接从 Windows PowerShell 或 Git Bash 启动。WSL2 的 GUI 应用通过 WSLg 显示在 Windows 桌面；Microsoft 说明 WSLg 仅支持 WSL 2，并要求受支持的 Windows 版本与更新后的 WSL。参考：[Microsoft：安装 WSL](https://learn.microsoft.com/windows/wsl/install)、[Microsoft：在 WSL 中运行 Linux GUI 应用](https://learn.microsoft.com/windows/wsl/tutorials/gui-apps)。

## 1. Windows PowerShell 检查 WSL

以管理员身份打开 PowerShell。先更新 WSL，再重新打开 PowerShell：

```powershell
wsl --update
wsl --shutdown
wsl --version
wsl --help
```

如果 `wsl --version` 仍不可用，或 `wsl --help` 没有列出 `--location`，先通过 Microsoft Store 更新 **Windows Subsystem for Linux**，再重复以上检查。不要在旧版 CLI 上直接使用 `--list --verbose` 或 `--location`。

当前用户电脑的 `wsl --list --online` 返回发行版名称 `Ubuntu`，不是 `Ubuntu-24.04`；因此使用在线列表实际显示的 `Ubuntu`。确认更新后的 CLI 支持 `--location` 后，在 PowerShell 执行（以下以 D 盘为例，按实际 HDD 盘符替换）：

```powershell
wsl --set-default-version 2
New-Item -ItemType Directory -Force "D:\WSL" | Out-Null
wsl --install -d Ubuntu --location "D:\WSL\Ubuntu"
```

按提示重启 Windows，并首次启动 Ubuntu 完成 Linux 用户创建。初始化后执行：

```powershell
wsl --update
wsl --shutdown
wsl -l -v
```

确认 Ubuntu 的 VERSION 为 `2`。如果是 `1`，执行 `wsl --set-version Ubuntu 2` 后再次确认；WSL 1 不支持 WSLg GUI。

## 2. 在 WSL2 Ubuntu 验证图形会话

打开 Ubuntu 终端，执行：

```bash
printf 'DISPLAY=%s\nWAYLAND_DISPLAY=%s\n' "${DISPLAY:-}" "${WAYLAND_DISPLAY:-}"
```

至少一个变量必须非空。当前人工浏览器入口会在 Linux 环境中检查这两个变量；若二者都为空，先修复 WSLg/WSL 更新，不要跳过检查或改成 headless 模式。

## 3. 在 Linux 文件系统准备仓库

建议把代码放在 WSL2 的 Linux 文件系统中，例如 `~/code/tasks-manager`，不要把执行目录放在 `/mnt/c` 下：

```bash
mkdir -p ~/code
cd ~/code
git clone https://github.com/yitao2/tasks-manager.git
cd tasks-manager
git switch main
git pull --ff-only
```

如果仓库已在 WSL2 中存在，则直接进入该仓库并确认 `git status --short` 没有未提交改动。

## 4. 安装与 CI 对齐的工具链

本地 Worker CI 使用 Node.js 24.15.0、npm 12.1.0、Rust 1.98.1、`worker-build` 0.8.7。请先检查版本：

```bash
node --version
npm --version
rustc --version
cargo --version
```

版本不一致时，先在 WSL2 中切换到仓库 CI 使用的版本；不要用 Windows 的 `node.exe`、`cargo.exe` 混合运行 Linux Worker 构建。

安装 Worker 编译依赖：

```bash
sudo apt-get update
sudo apt-get install --yes build-essential pkg-config libssl-dev curl jq
rustup toolchain install 1.98.1 --component rustfmt --target wasm32-unknown-unknown
rustup default 1.98.1
cargo install worker-build --version 0.8.7 --locked
```

## 5. 安装 Worker 依赖与 Node Playwright

进入 Worker crate：

```bash
cd ~/code/tasks-manager/crates/task-worker
npx --yes npm@12.1.0 ci --no-audit --no-fund
npx --yes npm@12.1.0 install --no-save --package-lock=false playwright@1.66.0
npx playwright install --with-deps chromium
npx --yes npm@12.1.0 run build
```

重要说明：

- `m5-manual-uat-browser.mjs` 是 Node.js 脚本，使用 `import { chromium } from "playwright"`。Python 环境中的 `pip install playwright` 不会提供这个 Node 模块。
- Worker 的 `package.json` 不把 Playwright 作为正式运行时依赖；CI 在执行浏览器 smoke 前临时安装 Playwright 1.66.0。因此本地人工入口也要执行上面的 `npm install --no-save --package-lock=false`。
- 脚本默认使用 Playwright 管理的 Chromium。Windows 已安装的 Chrome 不会被自动调用；不需要额外配置 Windows Chrome，也不要把真实浏览器 Profile 或 Cookie 复制给测试环境。

## 6. 启动 / 继续 M5 阶段 A

**已启动过的 10 个角色窗口不要重复启动。** 如果先前执行 `M5_MANUAL_UAT_MODE=1 PORT=8787 bash scripts/ui-smoke.sh` 后，10 个 Chromium 角色窗口和 Wrangler 本地服务仍然打开，直接在现有窗口中继续人工用例，不要再次运行启动命令；重复启动会创建另一套临时 D1/Session，导致测试上下文混淆。只有浏览器窗口和对应 Wrangler 进程均已关闭、原临时环境已经清理后，才重新启动。

现有环境继续使用时，先在另一个 WSL2 终端同步仓库文档/计划并确认本机代码版本，不要关闭原来的浏览器窗口：
```bash
cd ~/code/tasks-manager
git fetch origin
git switch main
git pull --ff-only origin main
git rev-parse HEAD
```

如 10 个窗口已经关闭且原运行已清理，再从 Worker crate 启动新的一轮：
```bash
cd ~/code/tasks-manager/crates/task-worker
M5_MANUAL_UAT_MODE=1 PORT=8787 bash scripts/ui-smoke.sh
```

预期行为：

1. 在本地临时目录创建隔离 D1 并应用完整 migrations。
2. 创建合成账号、合成 Session 和不同角色 Scope fixture。
3. 启动仅供本机使用的 Wrangler Local Worker。
4. 打开 10 个独立 Chromium BrowserContext 窗口，分别代表系统管理员、团队经理、主管、组长、普通成员 A/B、项目负责人、项目成员、空 Scope 和 pending/KDF-gated 身份。
5. 每个窗口使用独立 Cookie Context；Session Token 不打印、不导出。浏览器窗口打开只表示前置环境就绪，不表示任何 M5 用例通过。

随后按 `docs/M5-ISOLATED-UAT-MATRIX.md` 的 22 项本地/隔离用例逐项操作。必须使用产品 UI/API，不得通过手工 SQL 修改验收结果。对每项记录用例 ID、操作者角色、步骤、预期/实际、HTTP 状态/错误码和脱敏证据。

## 7. 结束与清理

所有用例完成后，回到启动命令的 WSL2 终端按 Enter。脚本会关闭 Playwright 浏览器、停止 Wrangler Local Worker，并删除本次临时 D1、Session fixture、Secret 和日志。若启动失败，记录错误并保留相应人工用例为“待执行/失败”，不要将浏览器启动失败记成通过。

## 禁止事项

- 不连接远程 Worker、远程 D1 或生产 D1。
- 不输入真实员工密码，不使用真实员工账号。
- 不将合成 Cookie/Session Token 复制到聊天、文档或工单。
- 不运行真实员工 M5-UAT-001、真实样本复算 M5-UAT-002 或生产灾备 M5-UAT-003；它们分别仍受独立授权门禁约束。
- 不因本地 M5 运行成功而解除 `WorkerKdfGate` fail-closed。
