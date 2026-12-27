---
slug: zh-Hant/install-docker
title: 使用 Docker 安裝
description: 使用官方 Docker 映像運行 FileUni。
order: 3
---

## Docker 映像

官方映像發布在 Docker Hub，名稱為 `fileuni/fileuni`。

```bash
docker run -d --name fileuni -p 19000:19000 -v fileuni-runtime:/var/lib/fileuni fileuni/fileuni
```

啟動後開啟 `http://localhost:19000/`。

## 說明

- 運行目錄卷要持久保存，容器更換後設定和資料不遺失。
- 目前映像變體和 compose 範例見[下載頁](/zh-Hant/download/)。
- 不用容器長期運行見[安裝為系統服務](../install-service/)。
