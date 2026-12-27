use anyhow::{Context, Result};
use std::sync::OnceLock;
use winclip_core::ipc::{
    DAEMON_BUS_NAME, DAEMON_INTERFACE, DAEMON_OBJECT_PATH, GNOME_EXT_BUS_NAME, GNOME_EXT_INTERFACE,
    GNOME_EXT_OBJECT_PATH, UI_BUS_NAME, UI_INTERFACE, UI_OBJECT_PATH,
};
use winclip_core::{ClipboardItem, RecentKind, RecentUsage, Settings};
use zbus::Connection;

static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

pub fn runtime() -> &'static tokio::runtime::Runtime {
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("Failed to start Tokio runtime")
    })
}

#[derive(Clone, Default)]
pub struct DaemonClient;

impl DaemonClient {
    pub fn new() -> Self {
        Self
    }

    pub fn is_daemon_alive(&self) -> bool {
        runtime().block_on(async {
            let Ok(conn) = Connection::session().await else {
                return false;
            };
            conn.call_method(
                Some(DAEMON_BUS_NAME),
                DAEMON_OBJECT_PATH,
                Some(DAEMON_INTERFACE),
                "Ping",
                &(),
            )
            .await
            .is_ok()
        })
    }

    pub fn list_items(&self, query: &str, limit: u32, offset: u32) -> Result<Vec<ClipboardItem>> {
        let q = query.to_string();
        runtime().block_on(async move {
            let conn = Connection::session().await?;
            let reply = conn
                .call_method(
                    Some(DAEMON_BUS_NAME),
                    DAEMON_OBJECT_PATH,
                    Some(DAEMON_INTERFACE),
                    "ListItems",
                    &(q, limit, offset),
                )
                .await?;
            let json: String = reply.body().deserialize()?;
            let items: Vec<ClipboardItem> = serde_json::from_str(&json)?;
            Ok(items)
        })
    }

    pub fn get_counts(&self) -> (u32, u32) {
        runtime()
            .block_on(async {
                let conn = Connection::session().await.ok()?;
                let reply = conn
                    .call_method(
                        Some(DAEMON_BUS_NAME),
                        DAEMON_OBJECT_PATH,
                        Some(DAEMON_INTERFACE),
                        "GetCounts",
                        &(),
                    )
                    .await
                    .ok()?;
                reply.body().deserialize::<(u32, u32)>().ok()
            })
            .unwrap_or((0, 0))
    }

    pub fn get_settings(&self) -> Settings {
        runtime()
            .block_on(async {
                let conn = Connection::session().await.ok()?;
                let reply = conn
                    .call_method(
                        Some(DAEMON_BUS_NAME),
                        DAEMON_OBJECT_PATH,
                        Some(DAEMON_INTERFACE),
                        "GetSettings",
                        &(),
                    )
                    .await
                    .ok()?;
                let json: String = reply.body().deserialize().ok()?;
                serde_json::from_str::<Settings>(&json).ok()
            })
            .unwrap_or_else(|| {
                winclip_core::ConfigStore::open_default()
                    .map(|c| c.load())
                    .unwrap_or_default()
            })
    }

    pub fn update_settings(&self, settings: &Settings) -> Result<bool> {
        let json = serde_json::to_string(settings)?;
        runtime().block_on(async move {
            let conn = Connection::session().await?;
            let reply = conn
                .call_method(
                    Some(DAEMON_BUS_NAME),
                    DAEMON_OBJECT_PATH,
                    Some(DAEMON_INTERFACE),
                    "UpdateSettings",
                    &(json,),
                )
                .await?;
            Ok(reply.body().deserialize::<bool>().unwrap_or(false))
        })
    }

    pub fn set_history_enabled(&self, enabled: bool) -> Result<bool> {
        runtime().block_on(async move {
            let conn = Connection::session().await?;
            let reply = conn
                .call_method(
                    Some(DAEMON_BUS_NAME),
                    DAEMON_OBJECT_PATH,
                    Some(DAEMON_INTERFACE),
                    "SetHistoryEnabled",
                    &(enabled,),
                )
                .await?;
            Ok(reply.body().deserialize::<bool>().unwrap_or(false))
        })
    }

    pub fn toggle_pin(&self, id: i64) -> Result<bool> {
        runtime().block_on(async move {
            let conn = Connection::session().await?;
            let reply = conn
                .call_method(
                    Some(DAEMON_BUS_NAME),
                    DAEMON_OBJECT_PATH,
                    Some(DAEMON_INTERFACE),
                    "TogglePin",
                    &(id,),
                )
                .await?;
            Ok(reply.body().deserialize::<bool>().unwrap_or(false))
        })
    }

    pub fn delete_item(&self, id: i64) -> Result<bool> {
        runtime().block_on(async move {
            let conn = Connection::session().await?;
            let reply = conn
                .call_method(
                    Some(DAEMON_BUS_NAME),
                    DAEMON_OBJECT_PATH,
                    Some(DAEMON_INTERFACE),
                    "DeleteItem",
                    &(id,),
                )
                .await?;
            Ok(reply.body().deserialize::<bool>().unwrap_or(false))
        })
    }

    pub fn clear_unpinned(&self) -> Result<u32> {
        runtime().block_on(async move {
            let conn = Connection::session().await?;
            let reply = conn
                .call_method(
                    Some(DAEMON_BUS_NAME),
                    DAEMON_OBJECT_PATH,
                    Some(DAEMON_INTERFACE),
                    "ClearUnpinned",
                    &(),
                )
                .await?;
            Ok(reply.body().deserialize::<u32>().unwrap_or(0))
        })
    }

    pub fn mark_self_paste(&self, content_hash: &str) {
        let hash = content_hash.to_string();
        let _ = runtime().block_on(async move {
            let Ok(conn) = Connection::session().await else {
                return;
            };
            let _ = conn
                .call_method(
                    Some(DAEMON_BUS_NAME),
                    DAEMON_OBJECT_PATH,
                    Some(DAEMON_INTERFACE),
                    "MarkSelfPaste",
                    &(hash,),
                )
                .await;
        });
    }

    pub fn touch_item(&self, id: i64) {
        let _ = runtime().block_on(async move {
            let Ok(conn) = Connection::session().await else {
                return;
            };
            let _ = conn
                .call_method(
                    Some(DAEMON_BUS_NAME),
                    DAEMON_OBJECT_PATH,
                    Some(DAEMON_INTERFACE),
                    "TouchItem",
                    &(id,),
                )
                .await;
        });
    }

    pub fn record_recent(&self, kind: RecentKind, value: &str, label: &str) {
        let k = kind.as_str().to_string();
        let v = value.to_string();
        let l = label.to_string();
        runtime().spawn(async move {
            let Ok(conn) = Connection::session().await else {
                return;
            };
            let _ = conn
                .call_method(
                    Some(DAEMON_BUS_NAME),
                    DAEMON_OBJECT_PATH,
                    Some(DAEMON_INTERFACE),
                    "RecordRecent",
                    &(k, v, l),
                )
                .await;
        });
    }

    pub fn list_recent(&self, kind: Option<RecentKind>, limit: u32) -> Vec<RecentUsage> {
        let k = kind.map(|x| x.as_str().to_string()).unwrap_or_else(|| "all".into());
        runtime()
            .block_on(async move {
                let conn = Connection::session().await.ok()?;
                let reply = conn
                    .call_method(
                        Some(DAEMON_BUS_NAME),
                        DAEMON_OBJECT_PATH,
                        Some(DAEMON_INTERFACE),
                        "ListRecent",
                        &(k, limit),
                    )
                    .await
                    .ok()?;
                let json: String = reply.body().deserialize().ok()?;
                serde_json::from_str::<Vec<RecentUsage>>(&json).ok()
            })
            .unwrap_or_default()
    }

    pub fn trigger_paste_async(&self) {
        runtime().spawn(async {
            // Brief yield so GTK hides the popup before asking GNOME Shell / X11 to re-activate & paste
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            let Ok(conn) = Connection::session().await else {
                return;
            };
            let _ = conn
                .call_method(
                    Some(DAEMON_BUS_NAME),
                    DAEMON_OBJECT_PATH,
                    Some(DAEMON_INTERFACE),
                    "TriggerPaste",
                    &(),
                )
                .await;
        });
    }

    /// Ask the GNOME Shell companion extension (if active) to position our popup near the cursor
    /// and mark it always-on-top + sticky across workspaces.
    pub fn gnome_position_window(&self, near_cursor: bool, saved_x: i32, saved_y: i32) {
        runtime().spawn(async move {
            // Wait a tiny beat for Mutter to map the newly shown GTK surface
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            let Ok(conn) = Connection::session().await else {
                return;
            };
            let _ = conn
                .call_method(
                    Some(GNOME_EXT_BUS_NAME),
                    GNOME_EXT_OBJECT_PATH,
                    Some(GNOME_EXT_INTERFACE),
                    "PositionWindow",
                    &(near_cursor, saved_x, saved_y),
                )
                .await;
        });
    }

    pub fn gnome_extension_available(&self) -> bool {
        runtime().block_on(async {
            let Ok(conn) = Connection::session().await else {
                return false;
            };
            conn.call_method(
                Some(GNOME_EXT_BUS_NAME),
                GNOME_EXT_OBJECT_PATH,
                Some(GNOME_EXT_INTERFACE),
                "Ping",
                &(),
            )
            .await
            .is_ok()
        })
    }

    /// Try toggling the compositor-native GNOME Shell St.Widget overlay first (zero focus loss, caret-anchored!).
    pub fn send_gnome_overlay_toggle(tab: &str) -> Result<bool> {
        let tab = tab.to_string();
        runtime().block_on(async move {
            let conn = Connection::session().await?;
            let reply = conn
                .call_method(
                    Some(GNOME_EXT_BUS_NAME),
                    GNOME_EXT_OBJECT_PATH,
                    Some(GNOME_EXT_INTERFACE),
                    "ToggleOverlay",
                    &(tab,),
                )
                .await
                .context("GNOME Shell native overlay not reachable")?;
            Ok(reply.body().deserialize::<bool>().unwrap_or(true))
        })
    }

    pub fn send_gnome_overlay_show(tab: &str) -> Result<bool> {
        let tab = tab.to_string();
        runtime().block_on(async move {
            let conn = Connection::session().await?;
            let reply = conn
                .call_method(
                    Some(GNOME_EXT_BUS_NAME),
                    GNOME_EXT_OBJECT_PATH,
                    Some(GNOME_EXT_INTERFACE),
                    "ShowOverlay",
                    &(tab,),
                )
                .await
                .context("GNOME Shell native overlay not reachable")?;
            Ok(reply.body().deserialize::<bool>().unwrap_or(true))
        })
    }

    /// Remote control calls to an already-running resident `winclip` GUI instance.
    pub fn send_ui_toggle(tab: &str) -> Result<bool> {
        let tab = tab.to_string();
        runtime().block_on(async move {
            let conn = Connection::session().await?;
            let reply = conn
                .call_method(
                    Some(UI_BUS_NAME),
                    UI_OBJECT_PATH,
                    Some(UI_INTERFACE),
                    "Toggle",
                    &(tab,),
                )
                .await
                .context("Resident UI not reachable")?;
            Ok(reply.body().deserialize::<bool>().unwrap_or(true))
        })
    }

    pub fn send_ui_show(tab: &str) -> Result<bool> {
        let tab = tab.to_string();
        runtime().block_on(async move {
            let conn = Connection::session().await?;
            let reply = conn
                .call_method(
                    Some(UI_BUS_NAME),
                    UI_OBJECT_PATH,
                    Some(UI_INTERFACE),
                    "Show",
                    &(tab,),
                )
                .await
                .context("Resident UI not reachable")?;
            Ok(reply.body().deserialize::<bool>().unwrap_or(true))
        })
    }

    pub fn send_ui_open_settings() -> Result<bool> {
        runtime().block_on(async move {
            let conn = Connection::session().await?;
            let reply = conn
                .call_method(
                    Some(UI_BUS_NAME),
                    UI_OBJECT_PATH,
                    Some(UI_INTERFACE),
                    "OpenSettings",
                    &(),
                )
                .await
                .context("Resident UI not reachable")?;
            Ok(reply.body().deserialize::<bool>().unwrap_or(true))
        })
    }
}
