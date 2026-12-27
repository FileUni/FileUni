---
slug: ru/install-docker
title: Install with Docker
description: Run FileUni with the official Docker image.
order: 3
---

## Docker image

The official image is published on Docker Hub as `fileuni/fileuni`.

```bash
docker run -d --name fileuni -p 19000:19000 -v fileuni-runtime:/var/lib/fileuni fileuni/fileuni
```

Then open `http://localhost:19000/`.

## Notes

- Keep the runtime volume persistent so configuration and data survive container replacement.
- The download page lists the current image variants and compose examples: [Download](/download/).
- For a long-running server without containers, see [Install as Service](../install-service/).
