use std::time::Duration;
use tokio::process::Command;
use tracing::{debug, warn};
use winclip_core::ipc::{
    is_terminal_wm_class, GNOME_EXT_BUS_NAME, GNOME_EXT_INTERFACE, GNOME_EXT_OBJECT_PATH,
};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as XProtoExt};
use x11rb::protocol::xtest::ConnectionExt as XTestExt;
use x11rb::rust_connection::RustConnection;

/// Trigger a paste keystroke into the previously focused application.
/// Strategy chain:
/// 1. GNOME Shell companion extension (`Clutter.VirtualInputDevice`, native Wayland, zero root!)
/// 2. Pure Rust X11 `XTest` (when running native X11)
/// 3. `wtype` (wlroots Wayland) / `ydotool` / `xdotool` if installed
pub async fn trigger_paste() -> bool {
    // 1. GNOME Shell companion extension over Session D-Bus
    if try_gnome_extension_paste().await {
        return true;
    }

    let is_wayland = std::env::var("WAYLAND_DISPLAY").is_ok()
        || std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland");

    // 2. Native X11 XTest (pure Rust)
    if !is_wayland {
        let ok = tokio::task::spawn_blocking(try_x11_xtest_paste)
            .await
            .unwrap_or(false);
        if ok {
            return true;
        }
    }

    // 3. CLI helpers fallback
    if is_wayland {
        if Command::new("wtype")
            .args(["-M", "ctrl", "-P", "v", "-m", "ctrl", "-p", "v"])
            .status()
            .await
            .map(|s| s.success())
            .unwrap_or(false)
        {
            debug!("Auto-pasted via wtype");
            return true;
        }
        if Command::new("ydotool")
            .args(["key", "29:1", "47:1", "47:0", "29:0"])
            .status()
            .await
            .map(|s| s.success())
            .unwrap_or(false)
        {
            debug!("Auto-pasted via ydotool");
            return true;
        }
    } else if Command::new("xdotool")
        .args(["key", "--clearmodifiers", "ctrl+v"])
        .status()
        .await
        .map(|s| s.success())
        .unwrap_or(false)
    {
        debug!("Auto-pasted via xdotool");
        return true;
    }

    debug!("No auto-paste backend available (clipboard still populated for Ctrl+V)");
    false
}

async fn try_gnome_extension_paste() -> bool {
    let Ok(conn) = zbus::Connection::session().await else {
        return false;
    };
    let res: Result<zbus::Message, _> = conn
        .call_method(
            Some(GNOME_EXT_BUS_NAME),
            GNOME_EXT_OBJECT_PATH,
            Some(GNOME_EXT_INTERFACE),
            "TriggerAutoPaste",
            &(),
        )
        .await;
    match res {
        Ok(msg) => {
            let ok = msg.body().deserialize::<bool>().unwrap_or(true);
            debug!("GNOME extension TriggerAutoPaste -> {ok}");
            ok
        }
        Err(_) => false,
    }
}

fn try_x11_xtest_paste() -> bool {
    let Ok((conn, screen_num)) = RustConnection::connect(None) else {
        return false;
    };
    let root = conn.setup().roots[screen_num].root;

    // Wait briefly for focus to settle back to target app
    std::thread::sleep(Duration::from_millis(50));

    let use_shift = active_x11_window_is_terminal(&conn, root);

    let min_kc = conn.setup().min_keycode;
    let max_kc = conn.setup().max_keycode;
    let Ok(map) = conn
        .get_keyboard_mapping(min_kc, max_kc - min_kc + 1)
        .ok()
        .and_then(|c| c.reply().ok())
        .ok_or(())
    else {
        return false;
    };

    let per = map.keysyms_per_keycode as usize;
    let find_kc = |target_ks: u32| -> Option<u8> {
        for (idx, chunk) in map.keysyms.chunks(per).enumerate() {
            if chunk.contains(&target_ks) {
                return Some(min_kc + idx as u8);
            }
        }
        None
    };

    const XK_CONTROL_L: u32 = 0xffe3;
    const XK_SHIFT_L: u32 = 0xffe1;
    const XK_V_LOWER: u32 = 0x0076;

    let Some(ctrl_kc) = find_kc(XK_CONTROL_L) else {
        return false;
    };
    let Some(v_kc) = find_kc(XK_V_LOWER) else {
        return false;
    };
    let shift_kc = if use_shift { find_kc(XK_SHIFT_L) } else { None };

    let send = |ty: u8, kc: u8| -> bool {
        conn.xtest_fake_input(ty, kc, 0, root, 0, 0, 0).is_ok() && conn.flush().is_ok()
    };

    const KEY_PRESS: u8 = 2;
    const KEY_RELEASE: u8 = 3;

    let mut ok = send(KEY_PRESS, ctrl_kc);
    if let Some(skc) = shift_kc {
        ok &= send(KEY_PRESS, skc);
    }
    std::thread::sleep(Duration::from_millis(8));
    ok &= send(KEY_PRESS, v_kc);
    std::thread::sleep(Duration::from_millis(8));
    ok &= send(KEY_RELEASE, v_kc);
    if let Some(skc) = shift_kc {
        ok &= send(KEY_RELEASE, skc);
    }
    ok &= send(KEY_RELEASE, ctrl_kc);

    if !ok {
        warn!("XTest fake_input returned an error");
    }
    ok
}

fn active_x11_window_is_terminal(conn: &RustConnection, root: u32) -> bool {
    let Ok(active_atom) = conn
        .intern_atom(false, b"_NET_ACTIVE_WINDOW")
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|r| r.atom)
        .ok_or(())
    else {
        return false;
    };
    let Ok(class_atom) = conn
        .intern_atom(false, b"WM_CLASS")
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|r| r.atom)
        .ok_or(())
    else {
        return false;
    };
    let Ok(reply) = conn
        .get_property(false, root, active_atom, AtomEnum::WINDOW, 0, 1)
        .ok()
        .and_then(|c| c.reply().ok())
        .ok_or(())
    else {
        return false;
    };
    let Some(win) = reply.value32().and_then(|mut it| it.next()) else {
        return false;
    };
    if win == 0 {
        return false;
    }
    let Ok(cls) = conn
        .get_property(false, win, class_atom, AtomEnum::STRING, 0, 128)
        .ok()
        .and_then(|c| c.reply().ok())
        .ok_or(())
    else {
        return false;
    };
    let raw = String::from_utf8_lossy(&cls.value);
    is_terminal_wm_class(&raw)
}
