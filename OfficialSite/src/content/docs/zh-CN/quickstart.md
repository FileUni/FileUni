---
title: 快速开始
description: 基于当前 FileUni 项目的启动说明。
slug: zh-CN/quickstart
order: 2
---


本页只说明当前仓库里已经存在的运行方式和入口。

## 1. 选择运行入口

FileUni 目前主要有两个入口：

- `fileuni` CLI：用于启动服务、管理系统服务、导入导出备份，以及重置管理员密码。
- `fileuni-gui`：基于 Tauri 的桌面壳层，和 CLI 共用同一套核心能力，并提供启动、停止、配置编辑和管理员密码修改入口。

请先从[下载页面](/zh-CN/download/)获取对应构建包。

- 服务器部署请选择 CLI 包。
- 本机桌面使用请选择 GUI 包。

## 2. 准备运行目录

当前项目已经收敛为单目录运行模型：

- `-R` / `--runtime-dir`：唯一运行目录，统一存放配置、数据库、缓存和其他运行文件
- `--runtime-dir`：仅在 `service install` 场景下使用的运行目录参数

固定配置文件位置为：

```text
{runtime-dir}/config.yml
```

示例运行目录结构：

```text
./runtime
```

如果后续要安装成系统服务，请把运行目录改成绝对路径。

## 3. 准备 `config.yml` 里引用的依赖服务

FileUni 不允许把环境变量作为配置来源，运行参数都必须来自 `config.yml`。

按当前项目的实现，部署时通常需要先准备好该文件里引用的依赖，尤其是：

- 数据库连接
- KV 服务连接
- VFS 所需的存储路径

如果 `{runtime-dir}/config.yml` 不存在，FileUni 会在首次启动时自动写入 example config 并完成数据库初始化。

如果数据库中原本不存在 `yh_users` 表，初始化时会自动创建默认管理员 `admin/admin888`。

如果数据库中已经存在用户表，初始化不会改动管理员账号。

## 4. 启动 FileUni

首次启动：

```bash
./fileuni --runtime-dir ./runtime
```

如果需要找回管理员密码：

```bash
./fileuni --runtime-dir ./runtime reset-admin --user admin --password admin888
```

只校验配置、不启动完整服务：

```bash
./fileuni --runtime-dir ./runtime config test
```

正常启动：

```bash
./fileuni --runtime-dir ./runtime
```

## 5. 打开 WebUI

启动成功后，FileUni 会输出当前可用地址，包括：

- WebUI：`http://<host>:<port>/`
- HTTP API：`http://<host>:<port>`
- OpenAPI JSON：`http://<host>:<port>/api/v1/openapi.json`

当前项目内置使用的本地默认 WebUI 地址是：

```text
http://localhost:19000/
```

如果配置里启用了相关协议，还会同时开放 S3、FTP、SFTP 等访问入口。

## 下一步

- [功能特性](/zh-CN/#features)
- [访问方式与文件操作](../file-management)
- [安装为系统服务](../install-service)

FileUni 支持 `config.yml`、`config.yaml` 和 `config.lua`（Lua 文件使用 `return { ... }`）。运行目录里只能保留其中一个；同时存在多个时启动会报错，请删掉多余的。默认生成 `config.yml`。`config.toml` 已不支持，请手动转成 `config.yml`。当前文件是 Lua 时，在线编辑保存会把 `.lua` 文件重命名为 `.lua.backup`（已有的备份会被覆盖），并生成同名 `.yml` 文件。
