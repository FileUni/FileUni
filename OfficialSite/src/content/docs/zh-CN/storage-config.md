---
slug: zh-CN/storage-config
title: 存储配置
description: FileUni 如何保存配置和运行数据。
order: 3
---

## 运行目录

FileUni 使用单一运行目录保存配置、数据库、缓存和其他运行文件。用 `-R` 或 `--runtime-dir` 指定：

```bash
./fileuni --runtime-dir ./runtime
```

配置文件固定路径是 `{runtime-dir}/config.toml`。不存在时首次启动会自动创建示例配置。

## 配置来源

运行参数来自 `config.toml`，不来自环境变量。VFS 配置需要的存储位置也写在这个文件里。

## 备份说明

备份时要把整个运行目录和配置里引用的外部存储位置一起备份。

## 相关

- [快速开始](../quickstart/)
- [访问方式与文件操作](../file-management/)
