//! The menu bar's speaker and battery menus: choosing where the sound goes
//! and from which microphone, and the power mode, as macOS's menu bar does.
//! Everything is read when the menu opens; nothing runs in between.

use muelle_shell::{
    audio_devices::{self, Device, Flow},
    power_mode::{self, PowerMode},
};
use windows::Win32::Foundation::POINT;

use super::{App, lifecycle::main_window, with_app};
use crate::{
    gfx::Gfx,
    menu::{self, MenuItem},
    menubar::StatusMenu,
    shell_work::{self, Action as ShellAction},
    strings,
};

/// The menus' commands: Windows' settings page, then one per choice.
const SETTINGS: u32 = 1;
const OUTPUT: u32 = 100;
const INPUT: u32 = 200;
const MODE: u32 = 300;
/// Devices listed per flow; more go through Windows' sound settings.
const MAX_DEVICES: usize = 50;

/// Whether the battery's click opens its menu: only while Windows offers
/// power modes (the Balanced plan). Otherwise it opens Windows' settings.
pub(super) fn battery_has_menu() -> bool {
    power_mode::current().is_some()
}

pub(super) fn show(gfx: &Gfx, anchor: POINT, look: crate::appearance::Look, kind: StatusMenu) {
    let (items, outputs, inputs) = match kind {
        StatusMenu::Sound => {
            let outputs = audio_devices::devices(Flow::Output);
            let inputs = audio_devices::devices(Flow::Input);
            (sound_items(&outputs, &inputs), outputs, inputs)
        }
        StatusMenu::Power => {
            let Some(current) = power_mode::current() else {
                // Windows took the modes away since the click (another plan).
                open(kind);
                return;
            };
            (power_items(current), Vec::new(), Vec::new())
        }
    };
    with_app("abrir menú de estado", |app| {
        app.menu_open = true;
        app.suspend_companion();
        Ok(())
    });
    let chosen = menu::show_below(gfx, main_window(), &items, anchor, look);
    with_app("cerrar menú de estado", App::after_menu);
    let Some(command) = chosen else {
        return;
    };
    let device = |list: &[Device], first: u32| {
        command
            .checked_sub(first)
            .and_then(|index| list.get(index as usize))
            .map(|device| device.id.clone())
    };
    match command {
        SETTINGS => open(kind),
        command if command >= MODE => {
            let mode = PowerMode::ALL.get((command - MODE) as usize);
            if !mode.is_some_and(|&mode| power_mode::set(mode)) {
                muelle_shell::log::line("cambiar el modo de energía: Windows no lo aceptó");
                shell_work::notify_not_started();
            }
        }
        _ => {
            let id = if command >= INPUT {
                device(&inputs, INPUT)
            } else {
                device(&outputs, OUTPUT)
            };
            if let Some(id) = id
                && let Err(error) = audio_devices::set_default(&id)
            {
                muelle_shell::log::line(&format!("cambiar el dispositivo de sonido: {error}"));
                shell_work::notify_not_started();
            }
        }
    }
}

/// A transient Control Center using the shared glass menu, device provider and
/// power provider. Native Windows pages remain available for hardware controls.
pub(super) fn control_center(
    gfx: &Gfx,
    owner: windows::Win32::Foundation::HWND,
    anchor: POINT,
    look: crate::appearance::Look,
) {
    const PAGES: &[(&str, &str)] = &[
        ("Wi-Fi — Windows settings", "ms-settings:network-wifi"),
        ("Bluetooth — Windows settings", "ms-settings:bluetooth"),
        (
            "Airplane mode — Windows settings",
            "ms-settings:network-airplanemode",
        ),
        (
            "Display and brightness — Windows settings",
            "ms-settings:display",
        ),
        ("Night light — Windows settings", "ms-settings:nightlight"),
        (
            "Notifications — Windows settings",
            "ms-settings:notifications",
        ),
        (
            "Accessibility — Windows settings",
            "ms-settings:easeofaccess",
        ),
        ("Battery — Windows settings", "ms-settings:batterysaver"),
    ];
    let mut volume = None;
    with_app("read control center volume", |app| {
        volume = app.menubar.as_mut().and_then(|bar| bar.desktop_volume());
        Ok(())
    });
    // Providers are queried on opening only; closing disposes every row.
    let outputs = audio_devices::devices(Flow::Output);
    let inputs = audio_devices::devices(Flow::Input);
    let mut items = sound_items(&outputs, &inputs);
    if let Some(volume) = volume {
        let text = strings::text();
        items.insert(
            0,
            MenuItem::Header(format!("{}: {}%", text.desktop_volume[0], volume.percent)),
        );
        items.insert(1, MenuItem::action(500, text.desktop_volume[1]));
        items.insert(2, MenuItem::action(501, text.desktop_volume[2]));
        items.insert(
            3,
            MenuItem::action(
                502,
                if volume.muted {
                    text.desktop_volume[4]
                } else {
                    text.desktop_volume[3]
                },
            ),
        );
    }
    if let Some(current) = power_mode::current() {
        items.push(MenuItem::Separator);
        items.extend(power_items(current).into_iter().filter(|item| {
            !matches!(
                item,
                MenuItem::Action {
                    command: SETTINGS,
                    ..
                }
            )
        }));
    }
    items.push(MenuItem::Separator);
    items.extend(
        PAGES
            .iter()
            .enumerate()
            .map(|(i, (_, _))| MenuItem::action(1000 + i as u32, strings::text().control_pages[i])),
    );
    items.push(MenuItem::Separator);
    items.extend([
        MenuItem::action(2000, strings::text().desktop_native[0]),
        MenuItem::action(2001, strings::text().desktop_native[1]),
        MenuItem::action(2002, strings::text().desktop_native[2]),
        MenuItem::action(2003, strings::text().desktop_native[3]),
        MenuItem::action(2004, strings::text().desktop_native[4]),
    ]);
    let Some(command) = menu::show_below(gfx, owner, &items, anchor, look) else {
        return;
    };
    if command >= 2000 {
        use muelle_shell::launcher;
        match command {
            2000 => launcher::open_task_view(),
            2001 => launcher::open_notifications(),
            2002 => launcher::open_calendar(),
            2003 => {
                if shell_work::dispatch(ShellAction::Open {
                    id: "ms-screenclip:".into(),
                })
                .is_err()
                {
                    shell_work::notify_not_started();
                }
            }
            2004 => launcher::open_widgets(),
            _ => {}
        }
    } else if command >= 1000 {
        if let Some((_, page)) = PAGES.get((command - 1000) as usize) {
            let _ = shell_work::dispatch(ShellAction::Open { id: (*page).into() });
        }
    } else if let Some(delta) = volume_command(command) {
        with_app("adjust control center volume", |app| {
            if let Some(bar) = &mut app.menubar {
                if let Err(error) = bar.desktop_adjust_volume(delta) {
                    shell_work::notify_not_started();
                    return Err(error);
                }
            } else {
                shell_work::notify_not_started();
            }
            Ok(())
        });
    } else if command >= MODE {
        if let Some(mode) = PowerMode::ALL.get((command - MODE) as usize)
            && !power_mode::set(*mode)
        {
            shell_work::notify_not_started();
        }
    } else if command == SETTINGS {
        open(StatusMenu::Sound);
    } else {
        let (devices, base) = if command >= INPUT {
            (&inputs, INPUT)
        } else {
            (&outputs, OUTPUT)
        };
        if let Some(device) = command
            .checked_sub(base)
            .and_then(|i| devices.get(i as usize))
            && audio_devices::set_default(&device.id).is_err()
        {
            shell_work::notify_not_started();
        }
    }
}

fn volume_command(command: u32) -> Option<Option<i8>> {
    match command {
        500 => Some(Some(-5)),
        501 => Some(Some(5)),
        502 => Some(None),
        _ => None,
    }
}

/// Windows' own page for what the menu offers.
fn open(kind: StatusMenu) {
    let page = match kind {
        StatusMenu::Sound => "ms-settings:sound",
        StatusMenu::Power => "ms-settings:powersleep",
    };
    if let Err(error) = shell_work::dispatch(ShellAction::Open { id: page.into() }) {
        eprintln!("muelle: operación no iniciada: {error:#}");
    }
}

/// "Output" with the speakers and headphones, "Input" with the microphones,
/// the one in use checked; a list Windows has no device for is left out.
fn sound_items(outputs: &[Device], inputs: &[Device]) -> Vec<MenuItem> {
    let text = strings::text();
    let mut items = Vec::new();
    for (header, devices, first) in [
        (text.sound_output, outputs, OUTPUT),
        (text.sound_input, inputs, INPUT),
    ] {
        if devices.is_empty() {
            continue;
        }
        items.push(MenuItem::Header(header.to_owned()));
        for (index, device) in devices.iter().take(MAX_DEVICES).enumerate() {
            items.push(MenuItem::Action {
                command: first + index as u32,
                // A `&` in a name would underline the next letter.
                label: device.name.replace('&', "&&"),
                checked: device.default,
                enabled: true,
                icon: None,
            });
        }
        items.push(MenuItem::Separator);
    }
    items.push(MenuItem::action(SETTINGS, text.sound_settings));
    items
}

/// The power modes, the one in effect checked (none while battery saver
/// overrides them), then Windows' battery settings.
fn power_items(current: Option<PowerMode>) -> Vec<MenuItem> {
    let text = strings::text();
    let mut items = vec![MenuItem::Header(text.power_mode.to_owned())];
    for (index, (mode, label)) in PowerMode::ALL.iter().zip(text.power_modes).enumerate() {
        items.push(MenuItem::Action {
            command: MODE + index as u32,
            label: label.to_owned(),
            checked: current == Some(*mode),
            enabled: true,
            icon: None,
        });
    }
    items.push(MenuItem::Separator);
    items.push(MenuItem::action(SETTINGS, text.battery_settings));
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_commands_do_not_capture_device_power_or_native_actions() {
        assert_eq!(volume_command(500), Some(Some(-5)));
        assert_eq!(volume_command(501), Some(Some(5)));
        assert_eq!(volume_command(502), Some(None));
        for command in [SETTINGS, OUTPUT, INPUT, MODE, 1000, 2000, 499, 503] {
            assert_eq!(volume_command(command), None);
        }
    }

    fn device(name: &str, default: bool) -> Device {
        Device {
            id: name.to_owned(),
            name: name.to_owned(),
            default,
        }
    }

    fn commands(items: &[MenuItem]) -> Vec<(Option<u32>, bool)> {
        items
            .iter()
            .map(|item| match item {
                MenuItem::Action {
                    command, checked, ..
                } => (Some(*command), *checked),
                _ => (None, false),
            })
            .collect()
    }

    #[test]
    fn each_device_is_one_choice_and_the_one_in_use_is_checked() {
        let outputs = [device("Speakers", false), device("R&B Headphones", true)];
        let inputs = [device("Microphone", true)];
        let items = sound_items(&outputs, &inputs);
        assert_eq!(
            commands(&items),
            [
                (None, false),
                (Some(OUTPUT), false),
                (Some(OUTPUT + 1), true),
                (None, false),
                (None, false),
                (Some(INPUT), true),
                (None, false),
                (Some(SETTINGS), false),
            ]
        );
        assert!(matches!(&items[2], MenuItem::Action { label, .. } if label == "R&&B Headphones"));
        // Without microphones, no "Input" list.
        assert_eq!(sound_items(&outputs, &[]).len(), 5);
    }

    #[test]
    fn the_power_mode_in_effect_is_checked_and_none_under_battery_saver() {
        let checked = |current| {
            commands(&power_items(current))
                .into_iter()
                .filter(|(_, checked)| *checked)
                .filter_map(|(command, _)| command)
                .collect::<Vec<_>>()
        };
        assert_eq!(checked(Some(PowerMode::Performance)), [MODE + 2]);
        assert_eq!(checked(None), Vec::<u32>::new());
        assert_eq!(
            commands(&power_items(None)).last(),
            Some(&(Some(SETTINGS), false))
        );
    }
}
