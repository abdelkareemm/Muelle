//! Read-only Desktop stacks. One bounded scan per request; no idle worker.
use super::{App, with_app};
use crate::{
    appearance::Look,
    gfx::Gfx,
    menu::{self, MenuItem},
    shell_work::{self, Action},
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, POINT, WPARAM},
    System::Com::CoTaskMemFree,
    UI::{
        Shell::{FOLDERID_Desktop, KF_FLAG_DEFAULT, SHGetKnownFolderPath},
        WindowsAndMessaging::{PostMessageW, WM_APP},
    },
};
pub(super) const READY: u32 = WM_APP + 78;
static BUSY: AtomicBool = AtomicBool::new(false);
type Groups = Vec<(String, Vec<(String, String)>)>;
type Request = (Gfx, isize, POINT, Look);
static RESULT: Mutex<Option<Groups>> = Mutex::new(None);
thread_local! { static REQUEST:RefCell<Option<Request>>=const { RefCell::new(None) }; }

pub(super) fn request(gfx: &Gfx, owner: HWND, anchor: POINT, look: Look) {
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    REQUEST.with_borrow_mut(|slot| *slot = Some((gfx.clone(), owner.0 as isize, anchor, look)));
    let owner = owner.0 as isize;
    let spawned = std::thread::Builder::new()
        .name("desktop-stacks".into())
        .spawn(move || {
            let entries = scan();
            if let Ok(mut result) = RESULT.lock() {
                *result = Some(entries);
            }
            // SAFETY: Payload-free completion; results stay in bounded owned storage.
            if unsafe { PostMessageW(Some(HWND(owner as *mut _)), READY, WPARAM(0), LPARAM(0)) }
                .is_err()
            {
                if let Ok(mut result) = RESULT.lock() {
                    *result = None;
                }
                BUSY.store(false, Ordering::Release);
            }
        });
    if spawned.is_err() {
        REQUEST.with_borrow_mut(|slot| *slot = None);
        BUSY.store(false, Ordering::Release);
    }
}

fn scan() -> Groups {
    // SAFETY: Known folder resolves redirected/OneDrive desktops; free shell allocation.
    let folder = unsafe {
        SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)
            .ok()
            .and_then(|raw| {
                let path = raw.to_string().ok();
                CoTaskMemFree(Some(raw.as_ptr().cast()));
                path
            })
    };
    let Some(folder) = folder else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut groups: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for entry in entries.take(512).filter_map(Result::ok) {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 6 != 0 {
            continue;
        }
        let path = entry.path();
        let group = category(&path, meta.is_dir());
        groups.entry(group).or_default().push((
            entry.file_name().to_string_lossy().into_owned(),
            path.to_string_lossy().into_owned(),
        ));
    }
    for entries in groups.values_mut() {
        entries.sort_by_cached_key(|entry| entry.0.to_lowercase());
    }
    groups.into_iter().collect()
}
fn category(path: &Path, is_dir: bool) -> String {
    if is_dir {
        return "📁".into();
    }
    path.extension()
        .map(|ext| format!(".{}", ext.to_string_lossy().to_lowercase()))
        .unwrap_or_else(|| "—".into())
}
pub(super) fn ready() {
    BUSY.store(false, Ordering::Release);
    let groups = RESULT
        .lock()
        .ok()
        .and_then(|mut result| result.take())
        .unwrap_or_default();
    let request = REQUEST.with_borrow_mut(Option::take);
    let Some((gfx, owner, anchor, look)) = request else {
        return;
    };
    let mut enabled = false;
    with_app("desktop stacks", |app| {
        enabled = app.config.desktop_stacks
            && app.config.desktop_experience
            && !crate::recovery::desktop_expansion_disabled()
            && !app.menu_open;
        if enabled {
            app.menu_open = true;
            app.suspend_companion();
        }
        Ok(())
    });
    if !enabled {
        return;
    }
    if groups.is_empty() {
        let _ = shell_work::dispatch(Action::Open {
            id: "shell:desktop".into(),
        });
        with_app("desktop stacks close", App::after_menu);
        return;
    }
    let items: Vec<_> = groups
        .iter()
        .enumerate()
        .map(|(index, (kind, entries))| {
            MenuItem::action(index as u32 + 1, format!("{kind} ({})", entries.len()))
        })
        .collect();
    let owner = HWND(owner as *mut _);
    if let Some(chosen) = menu::show_below(&gfx, owner, &items, anchor, look)
        && let Some((_, entries)) = groups.get(chosen.saturating_sub(1) as usize)
    {
        let items: Vec<_> = entries
            .iter()
            .enumerate()
            .map(|(index, (name, _))| MenuItem::action(index as u32 + 1, name.replace('&', "&&")))
            .collect();
        if let Some(chosen) = menu::show_below(&gfx, owner, &items, anchor, look)
            && let Some((_, path)) = entries.get(chosen.saturating_sub(1) as usize)
        {
            let _ = shell_work::dispatch(Action::Open { id: path.clone() });
        }
    }
    with_app("desktop stacks close", App::after_menu);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grouping_is_case_insensitive_and_does_not_change_files() {
        assert_eq!(category(Path::new("Report.PDF"), false), ".pdf");
        assert_eq!(category(Path::new("folder.txt"), true), "📁");
        assert_eq!(category(Path::new("README"), false), "—");
    }
}
