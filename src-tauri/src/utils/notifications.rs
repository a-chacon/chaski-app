use crate::models::{Entry, Feed};
#[cfg(desktop)]
use tauri::{Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// Route to open in the frontend when the notification is clicked.
const ROUTE_KEY: &str = "route";
#[cfg(desktop)]
const OPEN_ROUTE_EVENT: &str = "notification://open-route";

pub fn notify_new_entries(app_handle: tauri::AppHandle, feed: &Feed, entries: Vec<Entry>) {
    if entries.is_empty() || feed.notifications_enabled == 0 {
        return;
    }

    if let [entry] = entries.as_slice() {
        show(
            &app_handle,
            entry.title.as_deref().unwrap_or("Untitled Entry"),
            entry
                .description
                .as_deref()
                .unwrap_or("No description available."),
            Some(format!("/entries/{}", entry.id)),
        );
    } else {
        show(
            &app_handle,
            &feed.title,
            &format!("{} New Entries", entries.len()),
            Some(format!("/feeds/{}", feed.id)),
        );
    }
}

pub fn send_notification(app_handle: &tauri::AppHandle, title: &str, body: &str) {
    show(app_handle, title, body, None);
}

fn show(app_handle: &tauri::AppHandle, title: &str, body: &str, route: Option<String>) {
    #[cfg(target_os = "macos")]
    if macos::is_available() {
        return macos::show(app_handle, title, body, route);
    }

    let mut notification = app_handle.notification().builder().title(title).body(body);
    if let Some(route) = route {
        notification = notification.extra(ROUTE_KEY, route);
    }
    if let Err(e) = notification.show() {
        log::error!(target: "chaski:notifications", "Failed to show notification: {}", e);
    }
}

/// Listens for clicks on notifications.
#[cfg(desktop)]
pub fn open_on_click(app_handle: &tauri::AppHandle) {
    #[cfg(target_os = "macos")]
    if macos::is_available() {
        return macos::listen(app_handle);
    }

    let handle = app_handle.clone();
    let result = app_handle.notification().on_action(move |action| {
        if action.action_id() == "tap" {
            let route = action
                .notification()
                .and_then(|notification| notification.extra().get(ROUTE_KEY)?.as_str());
            open(&handle, route);
        }
    });

    if let Err(e) = result {
        log::error!(target: "chaski:notifications", "Failed to listen for notification clicks: {}", e);
    }
}

/// Brings the window back and opens the entry or feed of the clicked notification.
#[cfg(desktop)]
fn open(app_handle: &tauri::AppHandle, route: Option<&str>) {
    if let Some(window) = app_handle.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    if let Some(route) = route {
        let _ = app_handle.emit(OPEN_ROUTE_EVENT, route);
    }
}

/// On macOS the notification plugin reports clicks by keeping a thread and a 0.5 s timer on the
/// main thread for every notification until it leaves Notification Center, which blocks the
/// window once a few dozen are unread. A delegate of our own gets the clicks without waiting.
#[cfg(target_os = "macos")]
#[allow(deprecated)] // NSUserNotification, the API the plugin uses as well
mod macos {
    use super::ROUTE_KEY;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{define_class, msg_send, AnyThread, DefinedClass};
    use objc2_foundation::{
        NSBundle, NSDictionary, NSString, NSUserNotification, NSUserNotificationCenter,
        NSUserNotificationCenterDelegate, NSUUID,
    };

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "ChaskiNotificationDelegate"]
        #[ivars = tauri::AppHandle]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl NSUserNotificationCenterDelegate for Delegate {
            #[unsafe(method(userNotificationCenter:didActivateNotification:))]
            fn did_activate(
                &self,
                center: &NSUserNotificationCenter,
                notification: &NSUserNotification,
            ) {
                let route = notification
                    .userInfo()
                    .and_then(|info| info.objectForKey(&NSString::from_str(ROUTE_KEY)))
                    .and_then(|route| route.downcast::<NSString>().ok())
                    .map(|route| route.to_string());
                super::open(self.ivars(), route.as_deref());
                center.removeDeliveredNotification(notification);
            }
        }
    );

    /// Notification Center needs an app bundle, which `tauri dev` does not have.
    pub fn is_available() -> bool {
        !tauri::is_dev() && NSBundle::mainBundle().bundleIdentifier().is_some()
    }

    pub fn listen(app_handle: &tauri::AppHandle) {
        let delegate = Delegate::alloc().set_ivars(app_handle.clone());
        let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
        let center = NSUserNotificationCenter::defaultUserNotificationCenter();
        unsafe { center.setDelegate(Some(ProtocolObject::from_ref(&*delegate))) };
        // The center does not retain its delegate, which has to live as long as the app.
        std::mem::forget(delegate);
    }

    pub fn show(app_handle: &tauri::AppHandle, title: &str, body: &str, route: Option<String>) {
        let (title, body) = (title.to_owned(), body.to_owned());
        let result = app_handle.run_on_main_thread(move || {
            let notification = NSUserNotification::new();
            // Without an identifier, a notification can replace the previous one.
            notification.setIdentifier(Some(&NSUUID::new().UUIDString()));
            notification.setTitle(Some(&NSString::from_str(&title)));
            notification.setInformativeText(Some(&NSString::from_str(&body)));
            notification.setHasActionButton(false);
            if let Some(route) = route {
                let route = NSString::from_str(&route);
                let route: &AnyObject = &route;
                let info = NSDictionary::from_slices(&[&*NSString::from_str(ROUTE_KEY)], &[route]);
                unsafe { notification.setUserInfo(Some(&info)) };
            }
            NSUserNotificationCenter::defaultUserNotificationCenter()
                .deliverNotification(&notification);
        });
        if let Err(e) = result {
            log::error!(target: "chaski:notifications", "Failed to show notification: {}", e);
        }
    }
}
