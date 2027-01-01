---
slug: storage-config
title: Storage Configuration
description: How FileUni stores configuration and runtime data.
order: 3
---

## Runtime directory

FileUni uses a single runtime directory for configuration, database, cache, and other runtime files. Pass it with `-R` or `--runtime-dir`:

```bash
./fileuni --runtime-dir ./runtime
```

The fixed configuration file path is `{runtime-dir}/config.yml`. If it is missing, FileUni creates an example config on first startup.

## Configuration source

Runtime values come from `config.yml`, not environment variables. Storage locations required by the VFS configuration are declared in that file.

## Backup note

Back up the whole runtime directory together with any external storage locations referenced by your config.

## Virtual home directory and mounts

The user root directory `/` is virtual. It does not map to a real directory and only holds mount points, for example `/disk`. Files and ordinary folders cannot be created in the root; create them inside a mount, for example `/disk/Notes`. Mounts can only be at the first level.

Storage backends are configured by the administrator in the config file under `vfs_storage_hub.storage_backends`. Cloud backend addresses, accounts and passwords stay in the config; users never see or enter them. Inside a cloud backend each user gets a directory named after their username. Which backends a user group may use is set per group in `group_storage_backends`, together with the mount limit and the default quota per mount.

A local directory is also a mount. Every local mount path must be inside the `local_mount_whitelist`, administrators included. Normal users may only mount the subdirectory named after their username under one of the `user_local_mount_bases` directories. Administrators may mount any whitelisted directory for any user.

Quota is set per mount (0 means unlimited). Whether deletes go to the recycle bin is decided when the administrator configures the storage backend (`enable_recycle_bin`); the recycle bin is a hidden `.recycle_bin` directory inside the mount. There is no scheduled sync: manual sync between two mounts offers copy in either direction or merge keeping the newest file, and never deletes extra files on the target.

Clients that create folders in the root by default, such as Nextcloud Notes creating `/Notes`, are rejected in the virtual root. Point the client at a folder inside a mount instead, for example `/disk/Notes`.

## Related

- [Quick Start](../quickstart/)
- [Access and File Operations](../file-management/)
