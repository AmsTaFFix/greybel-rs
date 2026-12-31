---
rs/greybel-endpoints: minor
ts/greybel-endpoints: minor
schema/endpoints: patch
rs/greybel-toolchain: patch
ts/greybel-vs: patch
---

`schemas/endpoints` declares the addresses of the repository, the sites, the release feed and the extension's store pages as constants, which `greybel-endpoints` generates for Rust and TypeScript; the programs, greybel-vs and the sites read them from there.
Releases and toolchains come only from that release feed; no environment variable replaces it.
