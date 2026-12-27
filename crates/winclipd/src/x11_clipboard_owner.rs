use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tracing::{debug, info, warn};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as XProtoExt, CreateWindowAux, EventMask, PropMode,
    SelectionNotifyEvent, WindowClass, SELECTION_NOTIFY_EVENT,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as WrapperExt;

#[derive(Clone, Default)]
pub struct MultiMimeClipboard {
    offer: Arc<Mutex<Option<Vec<(String, Vec<u8>)>>>>,
    trigger_tx: Arc<Mutex<Option<std::sync::mpsc::Sender<()>>>>,
}

impl MultiMimeClipboard {
    pub fn start() -> Self {
        let offer: Arc<Mutex<Option<Vec<(String, Vec<u8>)>>>> = Arc::new(Mutex::new(None));
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let offer_bg = offer.clone();

        let _ = std::thread::Builder::new()
            .name("x11-multimime-owner".into())
            .spawn(move || {
                run_owner_loop(offer_bg, rx);
            });

        Self {
            offer,
            trigger_tx: Arc::new(Mutex::new(Some(tx))),
        }
    }

    pub fn set_offer(&self, payloads: Vec<(String, Vec<u8>)>) -> bool {
        if std::env::var("DISPLAY").is_err() {
            return false;
        }
        *self.offer.lock().unwrap() = Some(payloads);
        if let Some(ref tx) = *self.trigger_tx.lock().unwrap() {
            tx.send(()).is_ok()
        } else {
            false
        }
    }
}

fn run_owner_loop(
    offer: Arc<Mutex<Option<Vec<(String, Vec<u8>)>>>>,
    rx: std::sync::mpsc::Receiver<()>,
) {
    loop {
        if let Err(e) = owner_session(&offer, &rx) {
            warn!("X11 multi-MIME owner disconnected ({e}); retrying in 3s");
            std::thread::sleep(Duration::from_secs(3));
        } else {
            break;
        }
    }
}

fn owner_session(
    offer: &Arc<Mutex<Option<Vec<(String, Vec<u8>)>>>>,
    rx: &std::sync::mpsc::Receiver<()>,
) -> anyhow::Result<()> {
    let (conn, screen_num) = RustConnection::connect(None)?;
    let root = conn.setup().roots[screen_num].root;

    let intern = |name: &[u8]| -> anyhow::Result<Atom> {
        Ok(conn.intern_atom(false, name)?.reply()?.atom)
    };

    let atom_clipboard = intern(b"CLIPBOARD")?;
    let atom_targets = intern(b"TARGETS")?;
    let atom_timestamp = intern(b"TIMESTAMP")?;
    let atom_multiple = intern(b"MULTIPLE")?;

    let win = conn.generate_id()?;
    conn.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        win,
        root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )?;
    conn.flush()?;
    info!("X11/XWayland multi-MIME clipboard owner ready");

    let mut atom_cache: HashMap<String, Atom> = HashMap::new();
    let mut current_map: HashMap<Atom, Vec<u8>> = HashMap::new();
    let mut current_targets: Vec<Atom> = Vec::new();
    let mut is_owner = false;

    loop {
        // Check for new offer triggers from D-Bus
        let mut claimed_new = false;
        while rx.try_recv().is_ok() {
            claimed_new = true;
        }

        if claimed_new {
            if let Some(payloads) = offer.lock().unwrap().clone() {
                current_map.clear();
                current_targets.clear();
                current_targets.push(atom_targets);
                current_targets.push(atom_timestamp);

                for (mime, bytes) in payloads {
                    let atom = if let Some(&a) = atom_cache.get(&mime) {
                        a
                    } else if let Ok(a) = intern(mime.as_bytes()) {
                        atom_cache.insert(mime.clone(), a);
                        a
                    } else {
                        continue;
                    };
                    if !current_targets.contains(&atom) {
                        current_targets.push(atom);
                    }
                    current_map.insert(atom, bytes);
                }

                conn.set_selection_owner(win, atom_clipboard, x11rb::CURRENT_TIME)?;
                conn.flush()?;
                is_owner = true;
                debug!(
                    "Multi-MIME owner claimed CLIPBOARD with {} formats",
                    current_map.len()
                );
            }
        }

        // Service incoming SelectionRequest / SelectionClear events
        while let Some(ev) = conn.poll_for_event()? {
            match ev {
                Event::SelectionClear(sc) if sc.selection == atom_clipboard => {
                    is_owner = false;
                }
                Event::SelectionRequest(req) if req.selection == atom_clipboard && is_owner => {
                    let prop = if req.property == x11rb::NONE {
                        req.target
                    } else {
                        req.property
                    };

                    let mut reply_prop = prop;

                    if req.target == atom_targets {
                        let _ = conn.change_property32(
                            PropMode::REPLACE,
                            req.requestor,
                            prop,
                            AtomEnum::ATOM,
                            &current_targets,
                        );
                    } else if req.target == atom_timestamp {
                        let _ = conn.change_property32(
                            PropMode::REPLACE,
                            req.requestor,
                            prop,
                            AtomEnum::INTEGER,
                            &[0u32],
                        );
                    } else if req.target == atom_multiple {
                        reply_prop = x11rb::NONE;
                    } else if let Some(data) = current_map.get(&req.target) {
                        let _ = conn.change_property8(
                            PropMode::REPLACE,
                            req.requestor,
                            prop,
                            req.target,
                            data,
                        );
                    } else {
                        reply_prop = x11rb::NONE;
                    }

                    let notify = SelectionNotifyEvent {
                        response_type: SELECTION_NOTIFY_EVENT,
                        sequence: 0,
                        time: req.time,
                        requestor: req.requestor,
                        selection: req.selection,
                        target: req.target,
                        property: reply_prop,
                    };
                    let _ = conn.send_event(false, req.requestor, EventMask::NO_EVENT, notify);
                    let _ = conn.flush();
                }
                _ => {}
            }
        }

        // Sleep briefly (2ms when owning so paste requests are answered instantaneously; 20ms when idle)
        std::thread::sleep(Duration::from_millis(if is_owner { 2 } else { 20 }));
    }
}
