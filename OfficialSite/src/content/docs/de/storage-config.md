---
slug: de/storage-config
title: Storage Configuration
description: How FileUni stores configuration and runtime data.
order: 3
---

## Runtime directory

FileUni uses a single runtime directory for configuration, database, cache, and other runtime files. Pass it with `-R` or `--runtime-dir`:

```bash
./fileuni --runtime-dir ./runtime
```

The fixed configuration file path is `{runtime-dir}/config.toml`. If it is missing, FileUni creates an example config on first startup.

## Configuration source

Runtime values come from `config.toml`, not environment variables. Storage locations required by the VFS configuration are declared in that file.

## Backup note

Back up the whole runtime directory together with any external storage locations referenced by your config.

## Related

- [Quick Start](../quickstart/)
- [Access and File Operations](../file-management/)
