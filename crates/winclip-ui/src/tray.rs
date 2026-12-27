use glib::translate::ToGlibPtr;
use gtk::prelude::*;
use std::cell::Cell;
use std::ffi::{c_char, c_int, c_void, CString};
use std::rc::Rc;

const APP_INDICATOR_CATEGORY_APPLICATION_STATUS: c_int = 0;
const APP_INDICATOR_STATUS_PASSIVE: c_int = 0;
const APP_INDICATOR_STATUS_ACTIVE: c_int = 1;

#[repr(C)]
struct AppIndicator {
    _private: [u8; 0],
}

extern "C" {
    fn app_indicator_new(
        id: *const c_char,
        icon_name: *const c_char,
        category: c_int,
    ) -> *mut AppIndicator;
    fn app_indicator_set_status(self_: *mut AppIndicator, status: c_int);
    fn app_indicator_set_title(self_: *mut AppIndicator, title: *const c_char);
    fn app_indicator_set_menu(self_: *mut AppIndicator, menu: *mut c_void);
}

pub struct TrayIcon {
    _indicator: *mut AppIndicator,
    _menu: gtk::Menu,
    history_check: gtk::CheckMenuItem,
    suppress_toggle: Rc<Cell<bool>>,
}

impl TrayIcon {
    pub fn new(
        initial_visible: bool,
        initial_history_enabled: bool,
        on_open_clipboard: Rc<dyn Fn()>,
        on_open_emoji: Rc<dyn Fn()>,
        on_toggle_history: Rc<dyn Fn(bool)>,
        on_clear: Rc<dyn Fn()>,
        on_settings: Rc<dyn Fn()>,
        on_quit: Rc<dyn Fn()>,
    ) -> Self {
        let menu = gtk::Menu::new();

        let item_clip = gtk::MenuItem::with_label("Open Clipboard  (Super+V)");
        {
            let cb = on_open_clipboard.clone();
            item_clip.connect_activate(move |_| cb());
        }
        menu.append(&item_clip);

        let item_emoji = gtk::MenuItem::with_label("Open Emoji & Symbols  (Super+.)");
        {
            let cb = on_open_emoji.clone();
            item_emoji.connect_activate(move |_| cb());
        }
        menu.append(&item_emoji);

        menu.append(&gtk::SeparatorMenuItem::new());

        let suppress_toggle = Rc::new(Cell::new(false));
        let history_check = gtk::CheckMenuItem::with_label("Clipboard History");
        history_check.set_active(initial_history_enabled);
        {
            let cb = on_toggle_history.clone();
            let sup = suppress_toggle.clone();
            history_check.connect_toggled(move |mi| {
                if !sup.get() {
                    cb(mi.is_active());
                }
            });
        }
        menu.append(&history_check);

        let item_clear = gtk::MenuItem::with_label("Clear Unpinned History");
        {
            let cb = on_clear.clone();
            item_clear.connect_activate(move |_| cb());
        }
        menu.append(&item_clear);

        let item_settings = gtk::MenuItem::with_label("Clipboard Settings...");
        {
            let cb = on_settings.clone();
            item_settings.connect_activate(move |_| cb());
        }
        menu.append(&item_settings);

        menu.append(&gtk::SeparatorMenuItem::new());

        let item_quit = gtk::MenuItem::with_label("Quit WinClip");
        {
            let cb = on_quit.clone();
            item_quit.connect_activate(move |_| cb());
        }
        menu.append(&item_quit);

        menu.show_all();

        let id = CString::new("winclip-tray").unwrap();
        let icon = CString::new("edit-paste-symbolic").unwrap();
        let title = CString::new("Clipboard History").unwrap();

        let indicator = unsafe {
            let ind = app_indicator_new(
                id.as_ptr(),
                icon.as_ptr(),
                APP_INDICATOR_CATEGORY_APPLICATION_STATUS,
            );
            if !ind.is_null() {
                app_indicator_set_title(ind, title.as_ptr());
                app_indicator_set_status(
                    ind,
                    if initial_visible {
                        APP_INDICATOR_STATUS_ACTIVE
                    } else {
                        APP_INDICATOR_STATUS_PASSIVE
                    },
                );
                let menu_ptr: *mut gtk::ffi::GtkMenu = menu.to_glib_none().0;
                app_indicator_set_menu(ind, menu_ptr as *mut c_void);
            }
            ind
        };

        Self {
            _indicator: indicator,
            _menu: menu,
            history_check,
            suppress_toggle,
        }
    }

    pub fn sync_history_enabled(&self, enabled: bool) {
        self.suppress_toggle.set(true);
        self.history_check.set_active(enabled);
        self.suppress_toggle.set(false);
    }

    pub fn set_visible(&self, visible: bool) {
        unsafe {
            if !self._indicator.is_null() {
                app_indicator_set_status(
                    self._indicator,
                    if visible {
                        APP_INDICATOR_STATUS_ACTIVE
                    } else {
                        APP_INDICATOR_STATUS_PASSIVE
                    },
                );
            }
        }
    }
}
