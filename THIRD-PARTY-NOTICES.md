# 第三方组件与许可证说明

## 本仓库自有作品

根目录 `LICENSE` 采用 MIT + NO CLAUDE License（`MITNC-1.0`），版权标识为 `yitao2`。该许可仅适用于仓库贡献者有权许可的原创代码、文档、配置及其他作品。

## 第三方依赖与上游作品

本仓库通过 Cargo、npm 等包管理器引用第三方组件。根目录的 MITNC-1.0 不会重新许可、覆盖或替代这些组件各自的许可证。

- 第三方 crate、npm package、工具及其传递依赖仍受各自上游许可证和版权声明约束。
- 分发包含第三方组件的构建产物时，必须继续遵守对应许可证的声明保留、源码提供、归属或其他义务。
- 后续如将第三方源码、字体、图片、模板或其他外部作品直接复制/vendoring 到仓库，应在此文件补充来源、版本、许可证及需要保留的声明。
- 不得因为仓库采用 MITNC-1.0 而删除或替换第三方作品原有的 MIT、Apache-2.0、BSD、GPL 或其他许可证文件。

## MITNC-1.0 来源

本仓库采用的 MITNC-1.0 文本基于 `the-shop/mitnc` 仓库在提交 `c60939f0d38bcd3368c16680de33d2cf96adb87a` 中发布的 LICENSE 文本，并将模板版权标识替换为本仓库版权标识。

- 上游项目：<https://github.com/the-shop/mitnc>
- 上游许可证文件：<https://github.com/the-shop/mitnc/blob/c60939f0d38bcd3368c16680de33d2cf96adb87a/LICENSE>
- SPDX 标识：`LicenseRef-MITNC-1.0`

MITNC-1.0 是自定义 source-available 许可，不是 OSI 认可的 Open Source License。它不是“禁止商业使用”的非商业许可；许可的核心限制是对 Anthropic, PBC 及许可证定义的关联主体保留权利。
