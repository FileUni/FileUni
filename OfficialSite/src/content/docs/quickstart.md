---
slug: quickstart
title: Quick Start
description: Start the current FileUni project with the CLI or desktop app.
order: 2
---


This guide is based on the current workspace layout and runtime model.

## 1. Choose a Runtime Entry

FileUni currently has two main entry points:

- `fileuni` CLI: used to start the server, manage services, export or import backups, and reset administrator access.
- `fileuni-gui`: a Tauri desktop wrapper around the same core library, with service control, configuration editing, and administrator password recovery.

Get the appropriate package from the [download page](/download/).

- For server deployment, choose the CLI package.
- For local desktop use, choose the GUI package.

## 2. Prepare the Runtime Directory

The current project now uses a single runtime directory:

- `-R` / `--runtime-dir`: runtime directory for config, database, cache, and other runtime files
- `--runtime-dir`: service-install-only runtime directory option

The fixed configuration file path is:

```text
{runtime-dir}/config.yml
```

Example runtime layout:

```text
./runtime
```

For service installation, use an absolute runtime directory instead of a relative path.

## 3. Prepare the Services Referenced by Your Config

FileUni does not use environment variables as a configuration source. Runtime values must come from `config.yml`.

In the current project, deployment usually means preparing the backing services referenced by that file, especially:

- A database connection
- A KV service connection
- Storage locations required by the VFS configuration

If `{runtime-dir}/config.yml` is missing, FileUni creates an example config automatically during the first startup and initializes the runtime directory.

If the database does not already contain `yh_users`, startup also creates the default administrator account `admin/admin888`.

If the database already contains a users table, startup leaves existing users unchanged and does not auto-reset administrator access.

## 4. Start FileUni

First startup:

```bash
./fileuni --runtime-dir ./runtime
```

To recover administrator access later:

```bash
./fileuni --runtime-dir ./runtime reset-admin --user admin --password admin888
```

To validate configuration without starting the full server:

```bash
./fileuni --runtime-dir ./runtime config test
```

To start the server normally:

```bash
./fileuni --runtime-dir ./runtime
```

## 5. Open the Web UI

After a successful startup, FileUni prints the active addresses for:

- Web UI: `http://<host>:<port>/`
- HTTP API: `http://<host>:<port>`
- OpenAPI JSON: `http://<host>:<port>/api/v1/openapi.json`

The default local Web UI URL used by the project is:

```text
http://localhost:19000/
```

Depending on your configuration, S3, FTP, and SFTP endpoints may also be enabled.

## Next Steps

- [Features](/#features)
- [Access and File Operations](../file-management)
- [Install as Service](../install-service)

FileUni supports `config.yml`, `config.yaml`, and `config.lua` (Lua files use `return { ... }`). Keep exactly one of them in the runtime directory; if more than one exists, startup fails and asks you to delete the extras. The default generated file is `config.yml`. `config.toml` is no longer supported; convert it to `config.yml` manually. When the current file is Lua and you save from the online editor, the `.lua` file is renamed to `.lua.backup` (overwriting any existing backup) and a same-named `.yml` file is generated.
