---
slug: zh-CN/install-docker
title: 使用 Docker 安装
description: 使用官方 Docker 镜像运行 FileUni。
order: 3
---

## Docker 镜像

官方镜像发布在 Docker Hub，名称为 `fileuni/fileuni`。

```bash
docker run -d --name fileuni -p 19000:19000 -v fileuni-runtime:/var/lib/fileuni fileuni/fileuni
```

启动后打开 `http://localhost:19000/`。

## 说明

- 运行目录卷要持久保存，容器更换后配置和数据不丢失。
- 当前镜像变体和 compose 示例见[下载页](/zh-CN/download/)。
- 不用容器长期运行见[安装为系统服务](../install-service/)。
