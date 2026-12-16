//! Permission-gated Windows notification access. Never reads private databases.
//! Call on a COM initialized worker; access requests must originate from an
//! explicit user gesture on the UI thread. Unpackaged installs normally lack
//! the required identity and userNotificationListener manifest capability.
use windows::UI::Notifications::{
    Management::{UserNotificationListener, UserNotificationListenerAccessStatus},
    NotificationKinds, UserNotification,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Unavailable,
    NotRequested,
    Denied,
    Allowed,
}

/// Capability/access probe; never prompts and does not cache revocable access.
pub fn access() -> Access {
    match UserNotificationListener::Current().and_then(|listener| listener.GetAccessStatus()) {
        Ok(value) if value == UserNotificationListenerAccessStatus::Allowed => Access::Allowed,
        Ok(value) if value == UserNotificationListenerAccessStatus::Denied => Access::Denied,
        Ok(_) => Access::NotRequested,
        Err(_) => Access::Unavailable,
    }
}

/// Only invoke after explicit consent in Muelle's UI. The returned WinRT
/// operation must be awaited without blocking the UI message pump.
pub async fn request_access() -> windows::core::Result<UserNotificationListenerAccessStatus> {
    UserNotificationListener::Current()?
        .RequestAccessAsync()?
        .await
}

/// Authorized snapshot. Consumers own returned notifications and must discard
/// contents when disabled or access is revoked. No content is logged here.
/// Await outside paint/input handlers; no blocking message-pump wait.
pub async fn snapshot() -> windows::core::Result<Vec<UserNotification>> {
    let listener = UserNotificationListener::Current()?;
    if listener.GetAccessStatus()? != UserNotificationListenerAccessStatus::Allowed {
        return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
            0x80070005u32 as i32,
        )));
    }
    let notifications = listener
        .GetNotificationsAsync(NotificationKinds::Toast)?
        .await?;
    let mut result = Vec::new();
    for index in 0..notifications.Size()? {
        result.push(notifications.GetAt(index)?);
    }
    // Access may have been revoked while the async request completed.
    if listener.GetAccessStatus()? != UserNotificationListenerAccessStatus::Allowed {
        return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
            0x80070005u32 as i32,
        )));
    }
    Ok(result)
}

/// Explicit individual dismissal only; never called as a side effect of hiding UI.
pub fn dismiss(id: u32) -> windows::core::Result<()> {
    let listener = UserNotificationListener::Current()?;
    if listener.GetAccessStatus()? != UserNotificationListenerAccessStatus::Allowed {
        return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
            0x80070005u32 as i32,
        )));
    }
    listener.RemoveNotification(id)
}
