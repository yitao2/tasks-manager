# Ubuntu 24.04 Desktop 本地 M5 隔离人工验收

## 目的和适用范围

本 Runbook 用于在原生 Ubuntu 24.04 Desktop 上执行 TeamWork M5 本地/隔离人工验收。它使用仓库中的 Bash、Wrangler、本地临时 D1 与 Node Playwright 浏览器入口，不连接 Cloudflare Remote Dev/远程 D1，不使用真实业务数据、生产凭据或真实员工账号。

当前人工入口：crates/task-worker/scripts/ui-smoke.sh，显式设置 M5_MANUAL_UAT_MODE=1 后进入人工模式。浏览器脚本只检查 Linux 图形会话变量 DISPLAY 或 WAYLAND_DISPLAY，不要求 WSLg；原生 Ubuntu Desktop 满足该前提时可使用。此路径是执行环境说明，不代表 M5 人工验收已经通过。

**不支持** Ubuntu Server、纯 SSH/headless 会话、CI、Windows PowerShell、Git Bash、远程 Worker 或生产数据库。不要通过手动伪造 DISPLAY/WAYLAND_DISPLAY 绕过图形会话检查。

## 1. 检查系统和真实桌面会话

```bash
cat /etc/os-release
printf 'DISPLAY=%s\nWAYLAND_DISPLAY=%s\nXDG_SESSION_TYPE=%s\n' \
  "$DISPLAY" "$WAYLAND_DISPLAY" "$XDG_SESSION_TYPE"
```

确认系统为 Ubuntu 24.04，且 DISPLAY 或 WAYLAND_DISPLAY 至少一个非空。若均为空，应从 Ubuntu Desktop 的本地图形终端运行，而不是通过没有 GUI 的 SSH shell 启动。

## 2. 安装基础依赖

```bash
sudo apt update
sudo apt install --yes git curl jq build-essential pkg-config libssl-dev ca-certificates
```

本地 Worker/CI 对齐版本：

| 工具 | 版本 |
|---|---:|
| Node.js | 24.15.0 |
| npm | 12.1.0 |
| Rust/Cargo | 1.98.1 |
| rustfmt | Rust 1.98.1 toolchain component |
| worker-build | 0.8.7 |
| Playwright（临时、不写锁文件） | 1.66.0 |

通过已安装的 Node 版本管理器或团队批准的安装方式准备 Node.js 24.15.0 与 npm 12.1.0；不要使用 Ubuntu 仓库中版本不明的 Node.js 替代 CI 版本。检查：

```bash
node --version
npm --version
rustc --version
cargo --version
```

安装 Rust 工具链与 wasm target：

```bash
rustup toolchain install 1.98.1 \
  --component rustfmt \
  --target wasm32-unknown-unknown
rustup default 1.98.1
cargo install worker-build --version 0.8.7 --locked
```

## 3. 获取当前 main 并准备 Worker

将仓库放在当前 Linux 用户的 home 目录，不要放在 Windows 挂载路径：

```bash
mkdir -p ~/code
cd ~/code
git clone https://github.com/yitao2/tasks-manager.git
cd tasks-manager
git switch main
git pull --ff-only
git status --short
git rev-parse HEAD
```

开始验收前必须确认 git status --short 为空；记录 git rev-parse HEAD，后续证据需要关联到准确提交。

安装 npm 锁定依赖、临时 Playwright 和 Chromium：

```bash
cd ~/code/tasks-manager/crates/task-worker
npx --yes npm@12.1.0 ci --no-audit --no-fund
npx --yes npm@12.1.0 install --no-save --package-lock=false playwright@1.66.0
npx playwright install --with-deps chromium
npx --yes npm@12.1.0 run build
```

Playwright Chromium 使用独立浏览器安装目录；不要复用个人 Chrome Profile，也不要复制任何生产 Cookie/Session。

## 4. 运行前 GUI smoke

先确认：

```bash
test -n "$DISPLAY$WAYLAND_DISPLAY" || {
  echo "No active graphical desktop session; stop here." >&2
  exit 1
}
```

如需确认 Chromium 可以弹出窗口，可在实际图形终端运行以下一次性检查；窗口出现后会自动关闭：

```bash
node --input-type=module <<'NODE'
import { chromium } from "playwright";
const browser = await chromium.launch({ headless: false });
console.log("Chromium GUI launch: OK");
await browser.close();
NODE
```

不能启动浏览器时，先修复 Ubuntu Desktop/XWayland/Playwright 系统依赖；不得改成 headless 后宣称通过人工 UAT。

## 5. 启动 M5 本地人工环境

```bash
cd ~/code/tasks-manager/crates/task-worker
M5_MANUAL_UAT_MODE=1 PORT=8787 bash scripts/ui-smoke.sh
```

脚本会在本地建立一次性 D1 store、执行 migrations、注入本次运行生成的合成 Session fixture，并启动只监听 127.0.0.1 的 Wrangler。随后会启动一个 Chromium 实例，为 10 个隔离角色建立独立 BrowserContext/页面。

身份包括 SYS-ADMIN、TEAM-MANAGER、TEAM-SUPERVISOR、TEAM-LEADER、MEMBER-A、MEMBER-B、PROJECT-LEADER、PROJECT-MEMBER、EMPTY-SCOPE 和 PENDING/KDF-gated。每个 Context 使用独立 Cookie；Token 只保留在临时目录，不得复制到终端记录、截图或工单。

## 6. 执行和留证

按 docs/M5-ISOLATED-UAT-MATRIX.md 分组执行 22 项可在本地/隔离环境完成的人工旅程：UI/认证、组织与账号、任务/协作/通知、报表/管理员/运维。

每个 M5 ID 必须单独记录：
- 操作者角色与前置状态；
- 实际页面/API 操作步骤；
- 预期结果和实际结果；
- HTTP status/error code（适用时）；
- 通过 / 失败 / 阻塞；
- 脱敏截图或日志、复核人和北京时间时间戳。

**只打开角色窗口不算通过。** 必须通过产品页面/API 操作；不得用手工 SQL 修改验收结果。SQL fixture 仅用于测试脚本创建初始状态。失败时登记缺陷并保留失败证据，不得在无记录情况下跳过。

真实密码登录、初始凭据签发、正常 Session 签发、改密和密码重置的成功旅程仍被 WorkerKdfGate 阻止。M5-AUTH-002 只能验收 KDF fail-closed 的提示、无半成品和表单恢复，不可尝试真实凭据绕过门禁。

## 7. 正常退出和清理

所有用例执行完毕并保存脱敏证据后，回到启动终端按 Enter。脚本会关闭 Chromium、停止本地 Worker，并删除本次临时 D1、Session fixture、Secret 和日志。若脚本被强制中止，应先确认相关 Wrangler/Chromium 子进程退出，再清理脚本输出的临时状态目录；不得清理 home 下其他项目数据。

## 故障处理

- DISPLAY 和 WAYLAND_DISPLAY 都为空：当前 shell 没有 GUI 会话；从本地 Ubuntu Desktop 终端重新启动。
- Chromium 无法启动：重新执行 playwright install --with-deps chromium 并检查桌面会话，不要复用系统浏览器 Profile。
- 端口 8787 被占用：先查明占用进程；确认是上一次本地 smoke 遗留后再结束它，不要盲目杀死其他服务。
- Wrangler 未就绪或 migration 失败：保存脱敏日志，将相关 M5 项标记失败/阻塞；不要连接远程 D1 补数据。
- 任一操作要求真实 Cloudflare 凭据、远程 D1、生产部署或真实员工数据：停止该操作；这些均需独立授权。
