---
slug: zh-Hant/storage-config
title: 儲存設定
description: FileUni 如何保存設定和運行資料。
order: 3
---

## 運行目錄

FileUni 使用單一運行目錄保存設定、資料庫、快取和其他運行檔案。用 `-R` 或 `--runtime-dir` 指定：

```bash
./fileuni --runtime-dir ./runtime
```

設定檔固定路徑是 `{runtime-dir}/config.toml`。不存在時首次啟動會自動建立範例設定。

## 設定來源

運行參數來自 `config.toml`，不來自環境變數。VFS 設定需要的儲存位置也寫在這個檔案裡。

## 備份說明

備份時要把整個運行目錄和設定裡引用的外部儲存位置一起備份。

## 相關

- [快速開始](../quickstart/)
- [訪問方式與檔案操作](../file-management/)
