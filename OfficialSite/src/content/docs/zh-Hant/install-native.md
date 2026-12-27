---
slug: zh-Hant/install-native
title: 原生安裝
description: 直接在系統上安裝 FileUni。
order: 3
---

## 取得安裝包

從[下載頁](/zh-Hant/download/)下載對應平台的 CLI 包。桌面使用選 GUI 包。

## 首次啟動

```bash
./fileuni --runtime-dir ./runtime
```

首次啟動時如果 `{runtime-dir}/config.toml` 不存在，FileUni 會自動建立並初始化運行目錄。然後開啟 `http://localhost:19000/`。

## 下一步

- [快速開始](../quickstart/)
- [安裝為系統服務](../install-service/)
- [儲存設定](../storage-config/)
