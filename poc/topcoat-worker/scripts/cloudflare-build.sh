#!/usr/bin/env bash
set -euo pipefail

# Workers Builds 镜像不预装 Rust；为 Topcoat 的 Rust/Wasm 构建安装项目锁定工具链。
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"

if ! command -v rustup >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 --fail --silent --show-error https://sh.rustup.rs \
    | sh -s -- -y --profile minimal --default-toolchain 1.98.1 --target wasm32-unknown-unknown
fi

# rust-toolchain.toml 同时约束本地、GitHub Actions 和 Workers Builds。
rustup toolchain install 1.98.1 --profile minimal --target wasm32-unknown-unknown
rustc --version
cargo --version
rustup target list --installed | grep -Fx wasm32-unknown-unknown

# packageManager 字段锁定 npm 12.1.0；执行严格锁文件安装。
npx --yes npm@12.1.0 ci --no-audit --no-fund
