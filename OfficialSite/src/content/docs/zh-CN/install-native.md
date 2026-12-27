---
slug: zh-CN/install-native
title: 原生安装
description: 直接在系统上安装 FileUni。
order: 3
---

## 获取安装包

从[下载页](/zh-CN/download/)下载对应平台的 CLI 包。桌面使用选 GUI 包。

## 首次启动

```bash
./fileuni --runtime-dir ./runtime
```

首次启动时如果 `{runtime-dir}/config.toml` 不存在，FileUni 会自动创建并初始化运行目录。然后打开 `http://localhost:19000/`。

## 下一步

- [快速开始](../quickstart/)
- [安装为系统服务](../install-service/)
- [存储配置](../storage-config/)
