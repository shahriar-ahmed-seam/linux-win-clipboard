import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';
import { AutoPaster } from './autoPaster.js';
import { CaretTracker } from './caretTracker.js';
import { OverlayUi } from './overlayUi.js';
import { SelectionBridge } from './selectionBridge.js';

const DAEMON_BUS = 'io.github.winclip.Daemon';
const DAEMON_PATH = '/io/github/winclip/Daemon';
const DAEMON_IFACE = 'io.github.winclip.Daemon';

const EXT_BUS = 'org.gnome.Shell.Extensions.WinClip';
const EXT_PATH = '/org/gnome/Shell/Extensions/WinClip';

const EXT_IFACE_XML = `
<node>
  <interface name="org.gnome.Shell.Extensions.WinClip">
    <method name="Ping">
      <arg type="s" direction="out" name="status"/>
    </method>
    <method name="ToggleOverlay">
      <arg type="s" direction="in" name="tab"/>
      <arg type="b" direction="out" name="visible"/>
    </method>
    <method name="ShowOverlay">
      <arg type="s" direction="in" name="tab"/>
      <arg type="b" direction="out" name="ok"/>
    </method>
    <method name="HideOverlay">
      <arg type="b" direction="out" name="ok"/>
    </method>
    <method name="PositionWindow">
      <arg type="b" direction="in" name="near_cursor"/>
      <arg type="i" direction="in" name="saved_x"/>
      <arg type="i" direction="in" name="saved_y"/>
      <arg type="b" direction="out" name="ok"/>
    </method>
    <method name="TriggerPaste">
      <arg type="b" direction="out" name="ok"/>
    </method>
    <method name="TriggerAutoPaste">
      <arg type="b" direction="out" name="ok"/>
    </method>
  </interface>
</node>`;

export default class WinClipExtension extends Extension {
    enable() {
        this._lastFocusedWindow = null;
        this._savedClipboardSnapshot = null;
        this._pasteQueue = [];
        this._drainingQueue = false;
        this._queueStepId = 0;
        this._queueIdleId = 0;
        this._focusId = 0;
        this._dbusImpl = null;
        this._ownNameId = 0;
        this._historySigId = 0;
        this._daemonCheckId = 0;

        // Give systemd --user 1.5s at login to start winclipd.service cleanly before fallback spawn
        this._daemonCheckId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 1500, () => {
            this._daemonCheckId = 0;
            this._ensureDaemonRunning();
            return GLib.SOURCE_REMOVE;
        });

        // Core modules (all 100% GNOME 45-50 compliant — zero unsupported GJS vfuncs)
        this._autoPaster = new AutoPaster();
        this._caretTracker = new CaretTracker();
        this._caretTracker.enable();

        this._selectionBridge = new SelectionBridge();
        this._selectionBridge.enable();

        this._overlay = new OverlayUi({
            caretTracker: this._caretTracker,
            onPasteStored: (entryId, mimes, plainOnly, targetWin, autoPaste) => {
                // Cancel any pending keep-open emoji burst cleanup — user picked an explicit clipboard item
                this._resetPasteQueue(false);
                // Wait until clipboard selection is live, THEN synthesize Ctrl+V / Ctrl+Shift+V after 130 ms
                this._selectionBridge.claimStoredEntry(entryId, mimes, plainOnly, ok => {
                    if (ok && autoPaste) {
                        this._autoPaster.pasteInto(targetWin || this._lastFocusedWindow, 130);
                    }
                });
            },
            onPasteText: (text, targetWin, autoPaste, preserveClipboard) => {
                this._enqueueKeepOpenPaste({
                    kind: 'text',
                    text,
                    targetWin: targetWin || this._lastFocusedWindow,
                    autoPaste,
                    preserveClipboard: Boolean(preserveClipboard),
                });
            },
            onPasteGif: (localPath, url, targetWin, autoPaste) => {
                this._enqueueKeepOpenPaste({
                    kind: 'gif',
                    localPath,
                    url,
                    targetWin: targetWin || this._lastFocusedWindow,
                    autoPaste,
                    preserveClipboard: false,
                });
            },
            onOpenSettings: () => {
                Gio.DBus.session.call(
                    DAEMON_BUS,
                    DAEMON_PATH,
                    DAEMON_IFACE,
                    'OpenSettingsApp',
                    null,
                    null,
                    Gio.DBusCallFlags.NONE,
                    1500,
                    null,
                    () => {}
                );
            },
        });

        // Track last focused non-winclip window continuously
        this._focusId = global.display.connect('notify::focus-window', () => {
            const win = global.display.focus_window;
            if (!win) return;
            const cls = `${win.get_wm_class() || ''} ${win.get_gtk_application_id() || ''}`.toLowerCase();
            if (!cls.includes('winclip')) {
                this._lastFocusedWindow = win;
            }
        });

        // Live refresh when daemon captures a new item
        this._historySigId = Gio.DBus.session.signal_subscribe(
            DAEMON_BUS,
            DAEMON_IFACE,
            'HistoryChanged',
            DAEMON_PATH,
            null,
            Gio.DBusSignalFlags.NONE,
            () => {
                this._overlay?.refreshIfVisible();
            }
        );

        // Export extension D-Bus service
        this._dbusImpl = Gio.DBusExportedObject.wrapJSObject(EXT_IFACE_XML, this);
        this._dbusImpl.export(Gio.DBus.session, EXT_PATH);
        this._ownNameId = Gio.bus_own_name(
            Gio.BusType.SESSION,
            EXT_BUS,
            Gio.BusNameOwnerFlags.NONE,
            null,
            null,
            null
        );
    }

    disable() {
        this._resetPasteQueue(false);
        if (this._daemonCheckId) {
            GLib.Source.remove(this._daemonCheckId);
            this._daemonCheckId = 0;
        }
        if (this._historySigId) {
            Gio.DBus.session.signal_unsubscribe(this._historySigId);
            this._historySigId = 0;
        }
        if (this._focusId) {
            global.display.disconnect(this._focusId);
            this._focusId = 0;
        }
        if (this._dbusImpl) {
            this._dbusImpl.unexport();
            this._dbusImpl = null;
        }
        if (this._ownNameId) {
            Gio.bus_unown_name(this._ownNameId);
            this._ownNameId = 0;
        }
        this._overlay?.destroy();
        this._overlay = null;
        this._selectionBridge?.disable();
        this._selectionBridge = null;
        this._caretTracker?.disable();
        this._caretTracker = null;
        this._autoPaster?.destroy();
        this._autoPaster = null;
        this._lastFocusedWindow = null;
        this._savedClipboardSnapshot = null;
    }

    _resetPasteQueue(restoreSnapshot) {
        this._pasteQueue = [];
        this._drainingQueue = false;
        if (this._queueStepId) {
            GLib.Source.remove(this._queueStepId);
            this._queueStepId = 0;
        }
        if (this._queueIdleId) {
            GLib.Source.remove(this._queueIdleId);
            this._queueIdleId = 0;
        }
        if (restoreSnapshot && this._savedClipboardSnapshot) {
            const snap = this._savedClipboardSnapshot;
            this._savedClipboardSnapshot = null;
            this._selectionBridge?.restoreSnapshot(snap);
        } else if (!restoreSnapshot) {
            this._savedClipboardSnapshot = null;
        }
    }

    /**
     * FIFO paste queue for keep-open tabs (Emoji, GIF, Kaomoji, Symbols, Recent).
     * Never drops rapid clicks, keeps the overlay visibly rock-solid (unredirect locked in OverlayUi),
     * and restores the user's pre-burst clipboard + modal grab cleanly once clicking pauses.
     */
    _enqueueKeepOpenPaste(job) {
        if (this._queueIdleId) {
            GLib.Source.remove(this._queueIdleId);
            this._queueIdleId = 0;
        }
        if (job.preserveClipboard && !this._savedClipboardSnapshot) {
            this._savedClipboardSnapshot = this._selectionBridge.snapshotActiveEntry();
        }
        this._pasteQueue.push(job);
        if (!this._drainingQueue) {
            this._drainNextPaste();
        }
    }

    _drainNextPaste() {
        if (this._pasteQueue.length === 0) {
            this._drainingQueue = false;
            this._queueIdleId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 220, () => {
                this._queueIdleId = 0;
                if (this._savedClipboardSnapshot) {
                    const snap = this._savedClipboardSnapshot;
                    this._savedClipboardSnapshot = null;
                    this._selectionBridge?.restoreSnapshot(snap);
                }
                this._overlay?.restoreModalAfterPaste();
                return GLib.SOURCE_REMOVE;
            });
            return;
        }

        this._drainingQueue = true;
        const job = this._pasteQueue.shift();
        const hadGrab = this._overlay ? this._overlay.releaseModalForPaste() : false;

        const dispatchKeys = preDelayMs => {
            if (!job.autoPaste) {
                this._drainNextPaste();
                return;
            }
            this._autoPaster.ensureWindowActive(job.targetWin);
            this._queueStepId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, preDelayMs, () => {
                this._queueStepId = 0;
                this._autoPaster?.sendPasteNow(job.targetWin);
                // Give target app 75 ms to finish reading the clipboard before overwriting with next queued item
                this._queueStepId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 75, () => {
                    this._queueStepId = 0;
                    this._drainNextPaste();
                    return GLib.SOURCE_REMOVE;
                });
                return GLib.SOURCE_REMOVE;
            });
        };

        if (job.kind === 'gif') {
            this._selectionBridge.claimGif(job.localPath, job.url, ok => {
                if (ok) {
                    dispatchKeys(hadGrab ? 110 : 45);
                } else {
                    this._drainNextPaste();
                }
            });
        } else {
            this._selectionBridge.claimPlainText(job.text, !job.preserveClipboard);
            dispatchKeys(hadGrab ? 95 : 30);
        }
    }

    /* ==================== D-BUS METHODS ==================== */
    Ping() {
        return 'ok';
    }

    ToggleOverlay(tab) {
        this._overlay.toggle(tab || 'clipboard');
        return this._overlay.isVisible();
    }

    ShowOverlay(tab) {
        this._overlay.show(tab || 'clipboard');
        return true;
    }

    HideOverlay() {
        this._overlay.hide();
        return true;
    }

    PositionWindow(nearCursor, savedX, savedY) {
        const win = this._findWinClipWindow();
        if (!win) return false;
        win.make_above();
        win.stick();

        const rect = win.get_frame_rect();
        const winW = rect.width > 50 ? rect.width : 380;
        const winH = rect.height > 50 ? rect.height : 460;

        let targetX = savedX;
        let targetY = savedY;
        if (nearCursor || savedX < 0 || savedY < 0) {
            const pos = this._caretTracker.resolvePopupOrigin(
                this._lastFocusedWindow,
                winW,
                winH,
                true
            );
            targetX = pos.x;
            targetY = pos.y;
        }
        win.move_frame(false, Math.round(targetX), Math.round(targetY));
        return true;
    }

    TriggerPaste() {
        // Standalone GTK/Rust window fallback needs ~180 ms on Electron/Chrome after hiding
        return this._autoPaster.pasteInto(this._lastFocusedWindow, 180);
    }

    TriggerAutoPaste() {
        return this._autoPaster.pasteInto(this._lastFocusedWindow, 180);
    }

    _findWinClipWindow() {
        for (const actor of global.get_window_actors()) {
            const w = actor.meta_window;
            if (!w) continue;
            const cls = (w.get_wm_class() || '').toLowerCase();
            if (cls.includes('winclip') && w.get_title() === 'Clipboard') {
                return w;
            }
        }
        return null;
    }

    _ensureDaemonRunning() {
        Gio.DBus.session.call(
            'org.freedesktop.DBus',
            '/org/freedesktop/DBus',
            'org.freedesktop.DBus',
            'NameHasOwner',
            new GLib.Variant('(s)', [DAEMON_BUS]),
            new GLib.VariantType('(b)'),
            Gio.DBusCallFlags.NONE,
            500,
            null,
            (conn, res) => {
                let running = false;
                try {
                    [running] = conn.call_finish(res).deep_unpack();
                } catch (_e) {}
                if (!running) {
                    const bin = `${GLib.get_home_dir()}/.local/bin/winclipd`;
                    const argv = GLib.file_test(bin, GLib.FileTest.EXISTS) ? [bin] : ['winclipd'];
                    try {
                        Gio.Subprocess.new(argv, Gio.SubprocessFlags.NONE);
                    } catch (e) {
                        console.warn(`WinClip: Could not spawn winclipd: ${e.message}`);
                    }
                }
            }
        );
    }
}
