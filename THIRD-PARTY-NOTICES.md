# 第三方组件与上游归属声明（Third-Party Notices）

本项目（DrCom 校园网助手 NSH 版 / `drcom-nsh`）使用并参考了以下开源项目。
本文件用于满足署名与许可要求，不改变各上游项目自身的许可条款。

## 1. drcoms/jlu-drcom-client

- 项目主页：<https://github.com/drcoms/jlu-drcom-client>
- 上游许可：GNU Affero General Public License v3.0
- 说明：`drcom-core` 中的 Dr.COM B 世代认证协议实现参考并复刻自该上游项目源码，
  未包含其 Java jar 产物。

## 2. ZincGluxx/drcom-rs

- 项目主页：<https://github.com/ZincGluxx/drcom-rs>
- 锁定提交：`98315d8477829bd22f8c82a99746d74ef2ef0788`
- 上游许可：GNU Affero General Public License v3.0 or later（AGPL-3.0-or-later）
- 使用方式：通过 Cargo git 依赖复用 `drcom-core`、`drcom-service`、`drcom-ipc`、`drcom-update`
  四个无界面后端 crate。

## 3. Longbridge NSH (Native Shell)

- 项目主页：<https://github.com/longbridge/nsh>
- 使用版本：`0.11.0`（crates.io：`nsh-core`、`nsh-base`、`nsh-platform-*`、`nsh-testing`）
- 上游许可：Apache License 2.0（Apache-2.0）
- 兼容性说明：Apache-2.0 与本项目的 AGPL-3.0-or-later 兼容，完整组合作品以
  AGPL-3.0-or-later 分发；Apache-2.0 组件保留其各自版权与许可声明。

## 4. 其他 crates.io 依赖

`serde`、`serde_json`、`getrandom`、`tokio` 及平台相关 crate 各自遵循其原始许可
（多为 MIT / Apache-2.0 / BSD），详见各 crate 包内 `LICENSE` 文件及 <https://crates.io>。
