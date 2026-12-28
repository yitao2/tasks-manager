import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { chromium } from "playwright";

const [baseUrlText, stateDir] = process.argv.slice(2);
assert.ok(baseUrlText, "必须传入本地 Wrangler Worker URL");
assert.ok(stateDir, "必须传入当前 smoke 的临时 D1 状态目录");

const baseUrl = new URL(baseUrlText);
assert.equal(baseUrl.protocol, "http:", "人工 UAT 只能使用本地 HTTP origin");
assert.ok(
  ["localhost", "127.0.0.1"].includes(baseUrl.hostname),
  "人工 UAT 只允许 localhost / 127.0.0.1，禁止连接远程主机",
);
assert.ok(fs.statSync(stateDir).isDirectory(), "临时 D1 状态目录必须存在");
if (process.platform === "linux") {
  assert.ok(
    process.env.DISPLAY || process.env.WAYLAND_DISPLAY,
    "Linux 人工 UAT 需要桌面会话（DISPLAY 或 WAYLAND_DISPLAY）",
  );
}

const localOrigin = new URL(baseUrl.href);
localOrigin.hostname = "localhost";
localOrigin.pathname = "/";
localOrigin.search = "";
localOrigin.hash = "";

const profiles = [
  { label: "SYS-ADMIN · 全局系统管理员", tokenFile: "smoke-admin.token", path: "/admin/users" },
  { label: "TEAM-MANAGER · 团队经理", tokenFile: "smoke-membership-manager.token", path: "/teams" },
  { label: "TEAM-SUPERVISOR · 团队主管", tokenFile: "smoke-membership-supervisor.token", path: "/teams" },
  { label: "TEAM-LEADER · 团队组长", tokenFile: "smoke-membership-leader.token", path: "/my-tasks" },
  { label: "MEMBER-A · 普通成员 A", tokenFile: "smoke-membership-leaf.token", path: "/my-tasks" },
  { label: "MEMBER-B · 普通成员 B / 协作身份", tokenFile: "smoke-browser-member.token", path: "/my-tasks" },
  { label: "PROJECT-LEADER · 项目负责人边界", tokenFile: "smoke-membership-project-leader.token", path: "/projects" },
  { label: "PROJECT-MEMBER · 项目成员", tokenFile: "smoke-browser-member.token", path: "/projects" },
  { label: "EMPTY-SCOPE · 无 Team / Project Scope", tokenFile: "smoke-empty-scope.token", path: "/reports" },
  { label: "PENDING · 首次改密 / KDF fail-closed", tokenFile: "smoke-pending.token", path: "/change-password" },
];

const browser = await chromium.launch({
  headless: false,
  args: ["--host-resolver-rules=MAP localhost 127.0.0.1"],
});
const contexts = [];

try {
  console.log("");
  console.log("TeamWork M5 本地/隔离人工 UAT 浏览器");
  console.log("仅使用临时 Wrangler D1、合成账号和合成 Session；不会执行真实密码登录。");
  console.log("每个角色使用独立 BrowserContext，不共享 Cookie。");
  console.log("");

  for (const [index, profile] of profiles.entries()) {
    const tokenPath = path.join(stateDir, profile.tokenFile);
    assert.ok(fs.existsSync(tokenPath), `缺少合成 Session fixture：${profile.tokenFile}`);
    const token = fs.readFileSync(tokenPath, "utf8").trim();
    assert.match(
      token,
      /^[A-Za-z0-9_-]{43}=$/,
      `${profile.label} Session 必须为 256-bit base64url token`,
    );

    const context = await browser.newContext({ viewport: null });
    contexts.push(context);
    const page = await context.newPage();
    const cdp = await context.newCDPSession(page);
    const cookie = await cdp.send("Network.setCookie", {
      name: "__Host-session",
      value: token,
      url: localOrigin.href,
      path: "/",
      httpOnly: true,
      secure: true,
      sameSite: "Lax",
    });
    await cdp.detach();
    assert.equal(cookie.success, true, `${profile.label} Secure Cookie 写入失败`);

    page.on("pageerror", (error) => {
      console.error(`[${profile.label}] 页面错误：${error.message}`);
    });

    const target = new URL(profile.path, localOrigin);
    try {
      await page.goto(target.href, { waitUntil: "domcontentloaded", timeout: 20_000 });
      await page.evaluate((label) => {
        document.title = `[${label}] TeamWork M5 本地人工 UAT`;
      }, profile.label);
      console.log(`[${index + 1}/${profiles.length}] ${profile.label} → ${new URL(page.url()).pathname}`);
    } catch (error) {
      console.error(`[${profile.label}] 页面导航未完成：${error.message}`);
      console.error("该浏览器窗口保留，操作者可检查并记录失败。");
    }
  }

  console.log("");
  console.log("请按 docs/M5-ISOLATED-UAT-MATRIX.md 的用例执行真实页面/API 操作。");
  console.log("浏览器打开成功不等于任何用例通过；请按用例 ID 记录预期/实际和脱敏证据。");
  console.log("禁止复制 Cookie / Session Token 到聊天、文档或工单。");
  console.log("完成后回到此终端按 Enter，脚本关闭窗口并清理临时数据。");
  await new Promise((resolve) => {
    process.stdin.setEncoding("utf8");
    process.stdin.resume();
    process.stdin.once("data", resolve);
    process.stdin.once("end", resolve);
  });
} finally {
  await browser.close();
  for (const context of contexts) {
    await context.close().catch(() => {});
  }
}
