---
rs/greybel-deploy: minor
rs/greyhack-message-hook-client: minor
rs/greybel-builder: patch
rs/greybel-runtime: patch
---

- A run's asset upload that can't reach the message hook reports `Grey Hack couldn't write the assets to {folder}: …`, as script failures do, and a message hook that fails its health check is reported as `Grey Hack's message hook doesn't respond on port …` everywhere.
- A message hook that refuses Greybel's greyhack protocol version is reported as using another protocol version, with `greybel game hook install` to update it (`HookUnreachable::is_version_refusal`).
- An in-game screenshot or frame image drawn by the simulator because Grey Hack has no graphics device says so: `Grey Hack runs without a graphics device.`
