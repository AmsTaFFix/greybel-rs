---
ts/wasm-host: minor
---

- With `WASM_PREBUILT` set to a folder, wasm-host reads each crate's build from `<folder>/<release|debug>/<crate>` instead of compiling it, and fails when the build is missing or was built with other settings; builds are written to `target/wasm/bindgen/<release|debug>/<crate>`.
