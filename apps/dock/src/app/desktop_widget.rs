//! Optional independent clock card using the Dock's existing native surface.
use super::{App, Outside, preferences::save_settings};
use crate::weather::{Card, Key, Placement, event};
use anyhow::Result;
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    UI::WindowsAndMessaging::{
        GetCursorPos, HWND_BOTTOM, KillTimer, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetTimer,
        SetWindowPos,
    },
};
pub(super) const TIMER: usize = 0xDCC1;
#[derive(Default)]
pub(super) struct State {
    card: Option<Card>,
    drag: Option<(POINT, RECT)>,
}
impl App {
    pub(super) fn sync_desktop_clock(&mut self) {
        if !self.config.desktop_clock
            || !self.config.desktop_experience
            || crate::recovery::desktop_expansion_disabled()
            || self.fullscreen
            || self.stage.is_none()
        {
            self.desktop_widget.card = None;
            self.desktop_widget.drag = None;
            unsafe {
                let _ = KillTimer(Some(self.input), TIMER);
            }
            return;
        }
        let Some(stage) = self.stage.as_ref() else {
            return;
        };
        let screen = stage.key.screen;
        let size = (self.config.desktop_clock_size.clamp(80, 400) as f32 * stage.scale) as i32;
        let width = size.min(screen.right - screen.left).max(1);
        let height = (size * 3 / 5).min(screen.bottom - screen.top).max(1);
        let left = self
            .config
            .desktop_clock_x
            .clamp(screen.left, screen.right - width);
        let top = self
            .config
            .desktop_clock_y
            .clamp(screen.top, screen.bottom - height);
        let placement = Placement {
            bounds: RECT {
                left,
                top,
                right: left + width,
                bottom: top + height,
            },
            compact: false,
        };
        let revision = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            / 60;
        let key = Key {
            placement,
            screen,
            look: stage.key.look,
            scale: stage.scale,
            revision,
            language: crate::strings::language(),
            temperature_unit: self.config.weather_temperature_unit,
            style: muelle_config::WeatherStyle::Glass,
        };
        let face = crate::clock::Face::now(false);
        let result = match self.desktop_widget.card.as_mut() {
            Some(card) if card.key == key => Ok(()),
            Some(card) => card.update(&self.gfx, key, &face),
            None => {
                Card::new(&self.gfx, key, &face).map(|card| self.desktop_widget.card = Some(card))
            }
        };
        if result.is_err() {
            self.desktop_widget.card = None;
        }
        if let Some(card) = &self.desktop_widget.card {
            // Keep ordinary application windows above the widget.
            unsafe {
                let _ = SetWindowPos(
                    card.hwnd(),
                    Some(HWND_BOTTOM),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                );
            }
        }
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        unsafe {
            SetTimer(
                Some(self.input),
                TIMER,
                (60000 - millis % 60000) as u32,
                None,
            );
        }
    }
    pub(super) fn desktop_clock_event(
        &mut self,
        source: HWND,
        event: usize,
    ) -> Result<Option<Outside>> {
        let Some(card) = &self.desktop_widget.card else {
            return Ok(None);
        };
        if card.hwnd() != source {
            return Ok(None);
        }
        let mut point = POINT::default();
        unsafe {
            GetCursorPos(&mut point)?;
        }
        match event {
            event::DRAG_START => {
                self.desktop_widget.drag = Some((point, card.key.placement.bounds))
            }
            event::DRAG_MOVE => {
                if let Some((start, bounds)) = self.desktop_widget.drag {
                    self.config.desktop_clock_x = bounds.left + point.x - start.x;
                    self.config.desktop_clock_y = bounds.top + point.y - start.y;
                    self.sync_desktop_clock();
                }
            }
            event::DROP => {
                self.desktop_widget.drag = None;
                save_settings(&self.roster, &self.config);
            }
            event::DRAG_CANCEL => {
                self.desktop_widget.drag = None;
            }
            _ => {}
        }
        Ok(None)
    }
    pub(super) fn is_desktop_clock(&self, source: HWND) -> bool {
        self.desktop_widget
            .card
            .as_ref()
            .is_some_and(|card| card.hwnd() == source)
    }
}
