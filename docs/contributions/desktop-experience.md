# Desktop experience contribution checkpoint

Base: bb0f549490c1d47300f7e6902c45e810c28f0a10

## Prepared PR: Deduplicate Launchpad application aliases

Problem: all_apps sorts by name before adjacent deduplication by target. Aliases with different names can survive if another application sorts between them.

Solution: retain the first alphabetical alias using a temporary case-normalized identity set. Preserve distinct applications with identical names, existing uninstall filtering, and the current application provider. No settings or dependencies added; no persistent worker or cache.

Verification: regression test covers nonadjacent aliases, ASCII case-insensitive targets, identical names with distinct targets, uninstallers and file results. Runtime UI and performance measurements have not been performed.

## Architecture proposal draft (not published)

Discuss a coordinated optional desktop expansion before submitting architectural changes, as CONTRIBUTING.md requests. Reuse apps/dock overlays and menu bar, muelle-search Launchpad, muelle-shell providers and native panel placement, muelle-config persistence, and the existing Settings app. Preserve opt-in defaults and native Windows recovery. Notification access requires a separate package-identity and consent investigation; no notification replacement has been implemented.

Existing overlaps to review: #243 Liquid Glass, #240 network menu, #244 search activation, #245 menu bar tray popup. Only recent open issues and PRs were inspected, not a comprehensive historical search.

## Outstanding scope

The requested desktop expansion is NOT implemented. Control Center, notification center/banners, Mission Control/Spaces, app switcher, widgets, hot corners, window management, HUDs, shared coordinator, new settings, runtime validation, performance comparisons and visual evidence remain outstanding. No claim of completion or compatibility verification is made.

## Local verification

Follow CONTRIBUTING.md: install pnpm 11 and Node 24, build Settings before workspace checks, then run cargo fmt, clippy and workspace tests. Focused test: cargo test -p muelle-search --locked catalog_deduplicates_nonadjacent_aliases_without_merging_distinct_apps.
