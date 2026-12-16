# Desktop expansion checkpoint

Base: bb0f549490c1d47300f7e6902c45e810c28f0a10
Branch: feat/macos-desktop-experience (personal fork only).

Implemented: opt-in master switch; Control Center themed menu with shared volume/mute, audio device selection, power modes and explicitly labeled native settings fallbacks; configurable collision-safe shortcut; native notification capability/status menu; app-centered grouped window switcher menu; window placement with configurable gaps; delayed bottom-right Show Desktop hot corner; bounded background read-only Desktop Stacks; draggable clock card with coordinate persistence; Launchpad deduplication and keyboard traversal; nonpersistent --safe-desktop recovery flag propagated through watchdog.

Verification: cargo fmt --all --check passed; strict workspace Clippy passed before final accessory-test fix; cargo test --workspace --locked passed after fix (Dock 358 passed, 105 ignored); Settings 88 tests passed before clock additions, clock-inclusive build and two focused locale/inventory tests passed. Debug Dock build passed. Isolated runtime confirmed clock card rendering with existing Dock/menu bar. Installed Muelle was restored afterward. No claim of verified audio changes, window placement, shortcut display, drag persistence, multi-monitor, Windows 10, notification permission flows or hot-corner activation. The shortcut runtime observation is under investigation. Local private screenshots in runtime-profile are excluded from Git.

Remaining: dedicated coordinated graphical Control Center, custom authorized notification listing/banners, Mission Control/Spaces beyond native Task View, full graphical keyboard app switcher, volume/brightness HUDs, additional widgets, generalized hot corners, Stage Manager, performance baseline/comparison and broad runtime validation. Current native menus/fallbacks do not satisfy all original graphical surface requirements.

Next: finish shortcut runtime investigation; optional volume HUD work underway; then rerun strict checks for new changes. Do not restart fork/research. Build Settings before workspace checks per CONTRIBUTING.md. Development runtime uses isolated APPDATA/runtime-profile and checkUpdates=false/autoUpdate=false; never publish private screenshots. Do not open upstream PRs/issues.

Suggested focused PRs: Launchpad catalog/navigation; opt-in config and shared system menus; public Win32 window placement; read-only Desktop Stacks; clock widget; validated shortcut/safe mode. CONTRIBUTING.md requires issue discussion for large architecture changes; no issue has been published.
