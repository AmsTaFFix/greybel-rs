---
ts/greybel-vs: minor
---

- **Overview → Project: Create launch configurations** (also a command, and **create a launch.json file** in Run and Debug) adds a launch configuration for each `greybel.json` entry to `launch.json`, preserving existing configurations, and opens it.
- Launch configurations accept `manifestProfile`, the `greybel.json` profile of the run, which overrides the `greybel.profile` setting; **Create launch configurations** adds one for each entry and profile.
