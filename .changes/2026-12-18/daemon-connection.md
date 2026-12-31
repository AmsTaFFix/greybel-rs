---
ts/greybel-vs: minor
---

- With native programs, the desktop extension starts the machine's daemon when it activates and stays connected to it until the window closes, so the Overview shows Grey Hack, Health and the saved worlds without a refresh. When the daemon crashes, is stopped or is replaced by **Update the daemon**, the window connects again and starts it when none runs. A row above the Overview's panes shows **Starting the daemon...**, **Daemon running** or **Daemon not running** with the reason and **Retry**; a failed start is retried only by **Retry** or the next build, run or check. Changing `greybel.daemon.port` connects to the daemon of the new port.
- While the daemon isn't running after a failed start, Grey Hack, Health and the saved worlds read **Needs the daemon**, and show their content again once it runs.
