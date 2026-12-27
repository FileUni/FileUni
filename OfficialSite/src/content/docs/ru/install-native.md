---
slug: ru/install-native
title: Install Natively
description: Install FileUni directly on your system.
order: 3
---

## Get the package

Download the CLI package for your platform from the [download page](/download/). For desktop use, choose the GUI package.

## First start

```bash
./fileuni --runtime-dir ./runtime
```

On first startup FileUni creates `{runtime-dir}/config.toml` if it is missing and initializes the runtime directory. Then open `http://localhost:19000/`.

## Next steps

- [Quick Start](../quickstart/)
- [Install as Service](../install-service/)
- [Storage Configuration](../storage-config/)
