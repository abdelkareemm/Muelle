//! Optional desktop shortcuts use Windows ownership rather than keyboard hooks.
use muelle_config::{Config, Hotkey};
use std::cell::RefCell;
use windows::Win32::{
    Foundation::HWND,
    UI::Input::KeyboardAndMouse::{
        HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
    },
};

pub(crate) const CONTROL_CENTER: usize = 0x4d43;
thread_local! { static REGISTERED: RefCell<Option<(isize, Hotkey)>> = const { RefCell::new(None) }; }

pub(crate) fn stop() {
    REGISTERED.with_borrow_mut(|registered| {
        if let Some((window, _)) = registered.take() {
            // SAFETY: Registration belongs to this thread and identifier.
            unsafe {
                let _ = UnregisterHotKey(Some(HWND(window as *mut _)), CONTROL_CENTER as i32);
            }
        }
    });
}

pub(crate) fn sync(window: HWND, config: &Config) {
    let desired = shortcut(config, crate::recovery::desktop_expansion_disabled());
    let unchanged =
        REGISTERED.with_borrow(|current| *current == desired.map(|key| (window.0 as isize, key)));
    if unchanged {
        return;
    }
    stop();
    if let Some(key) = desired {
        // SAFETY: The live input window owns registration; collisions fail without hooks.
        let result = unsafe {
            RegisterHotKey(
                Some(window),
                CONTROL_CENTER as i32,
                HOT_KEY_MODIFIERS(key.modifiers | MOD_NOREPEAT.0),
                key.key,
            )
        };
        if result.is_ok() {
            REGISTERED.with_borrow_mut(|current| *current = Some((window.0 as isize, key)));
        } else {
            muelle_shell::log::line(
                "Control Center shortcut unavailable; existing shortcut owner retained",
            );
        }
    }
}

fn shortcut(config: &Config, recovery: bool) -> Option<Hotkey> {
    if config.desktop_experience && config.desktop_control_center && !recovery {
        Hotkey::parse(&config.desktop_control_center_shortcut)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn master_feature_recovery_and_invalid_configuration_release_ownership() {
        let mut config = Config {
            desktop_experience: true,
            desktop_control_center: true,
            ..Config::default()
        };
        assert_eq!(shortcut(&config, false), Hotkey::parse("Ctrl+Alt+C"));
        assert_eq!(shortcut(&config, true), None);
        config.desktop_experience = false;
        assert_eq!(shortcut(&config, false), None);
        config.desktop_experience = true;
        config.desktop_control_center = false;
        assert_eq!(shortcut(&config, false), None);
        config.desktop_control_center = true;
        config.desktop_control_center_shortcut = "Alt+F4".into();
        assert_eq!(shortcut(&config, false), None);
    }
}
