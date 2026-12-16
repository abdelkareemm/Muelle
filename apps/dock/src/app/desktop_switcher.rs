//! Application-centered switching through the existing accessible glass menu.
//! No keyboard hooks: native Alt+Tab remains available.
use crate::{
    appearance::Look,
    assets::fallback_name,
    gfx::Gfx,
    menu::{self, MenuItem},
};
use muelle_shell::{
    icon_cache::IconCache,
    launcher,
    tracker::{self, TrackedWindow},
};
use std::collections::HashMap;
use windows::Win32::Foundation::{HWND, POINT};

/// Groups the existing tracker snapshot in its most-recent-window order.
/// Selecting an application with several windows opens its window choices.
pub(super) fn show(gfx: &Gfx, owner: HWND, anchor: POINT, look: Look, windows: &[TrackedWindow]) {
    let groups = grouped(windows);
    if groups.is_empty() {
        let _ = menu::show_below(
            gfx,
            owner,
            &[MenuItem::Header(
                crate::strings::text().system_no_apps.into(),
            )],
            anchor,
            look,
        );
        return;
    }
    let items: Vec<_> = groups
        .iter()
        .enumerate()
        .map(|(index, (id, _))| {
            let visual = IconCache::default().get(id, 32).ok();
            MenuItem::Action {
                command: index as u32 + 1,
                label: visual
                    .as_ref()
                    .map_or_else(|| fallback_name(id), |v| v.name.clone())
                    .replace('&', "&&"),
                checked: false,
                enabled: true,
                icon: visual.map(|v| v.icon),
            }
        })
        .collect();
    let Some(chosen) = menu::show_below(gfx, owner, &items, anchor, look) else {
        return;
    };
    let Some((_, windows)) = groups.get(chosen.saturating_sub(1) as usize) else {
        return;
    };
    if windows.len() == 1 {
        launcher::activate(windows);
        return;
    }
    let items: Vec<_> = windows
        .iter()
        .enumerate()
        .map(|(index, hwnd)| {
            MenuItem::action(index as u32 + 1, tracker::title(*hwnd).replace('&', "&&"))
        })
        .collect();
    if let Some(chosen) = menu::show_below(gfx, owner, &items, anchor, look)
        && let Some(hwnd) = windows.get(chosen.saturating_sub(1) as usize)
    {
        launcher::activate(&[*hwnd]);
    }
}

fn grouped(windows: &[TrackedWindow]) -> Vec<(String, Vec<isize>)> {
    let mut groups: Vec<(String, Vec<isize>)> = Vec::new();
    let mut indices = HashMap::new();
    for window in windows {
        let index = *indices.entry(window.app_id.clone()).or_insert_with(|| {
            groups.push((window.app_id.clone(), Vec::new()));
            groups.len() - 1
        });
        if !groups[index].1.contains(&window.hwnd) {
            groups[index].1.push(window.hwnd);
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grouping_preserves_activation_order_and_minimized_windows() {
        let windows = [
            TrackedWindow {
                hwnd: 3,
                app_id: "a".into(),
                minimized: false,
            },
            TrackedWindow {
                hwnd: 2,
                app_id: "b".into(),
                minimized: true,
            },
            TrackedWindow {
                hwnd: 1,
                app_id: "a".into(),
                minimized: true,
            },
        ];
        assert_eq!(
            grouped(&windows),
            vec![("a".into(), vec![3, 1]), ("b".into(), vec![2])]
        );
    }
}
