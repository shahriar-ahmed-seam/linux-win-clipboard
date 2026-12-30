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
        this._restoreAfterDrain = false;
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

        this._autoPaster = new AutoPaster();
        this._caretTracker = new CaretTracker();
        this._caretTracker.enable();

        this._selectionBridge = new SelectionBridge();
        this._selectionBridge.enable();

        this._overlay = new OverlayUi({
            caretTracker: this._caretTracker,
            autoPaster: this._autoPaster,
            onPasteStored: (entryId, mimes, plainOnly, targetWin, autoPaste) => {
                // User picked an explicit clipboard item — discard any saved emoji-session snapshot
                this._resetPasteQueue(false);
                this._selectionBridge.claimStoredEntry(entryId, mimes, plainOnly, ok => {
                    if (ok && autoPaste) {
                        // Target window never lost focus, so 80 ms is plenty even for multi-MIME offers
                        this._autoPaster.pasteInto(targetWin || this._lastFocusedWindow, 80);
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
            onOverlayHidden: () => {
                // Restore pre-picker clipboard once when closing the picker (zero mid-session churn!)
                if (this._drainingQueue) {
                    this._restoreAfterDrain = true;
                } else {
                    this._restoreSavedSnapshotNow();
                }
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

    _restoreSavedSnapshotNow() {
        this._restoreAfterDrain = false;
        if (this._savedClipboardSnapshot) {
            const snap = this._savedClipboardSnapshot;
            this._savedClipboardSnapshot = null;
            this._selectionBridge?.restoreSnapshot(snap);
        }
    }

    _resetPasteQueue(restoreSnapshot) {
        this._pasteQueue = [];
        this._drainingQueue = false;
        this._restoreAfterDrain = false;
        if (this._queueStepId) {
            GLib.Source.remove(this._queueStepId);
            this._queueStepId = 0;
        }
        if (restoreSnapshot) {
            this._restoreSavedSnapshotNow();
        } else {
            this._savedClipboardSnapshot = null;
        }
    }

    /**
     * Zero-focus-loss FIFO paste queue for keep-open tabs (Emoji, GIF, Kaomoji, Symbols, Recent).
     * Because OverlayUi never grabs modal or steals stage key_focus, the target window retains
     * 100% of its Wayland & XWayland focus continuously — zero background window blink/refresh!
     */
    _enqueueKeepOpenPaste(job) {
        this._restoreAfterDrain = false;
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
            if (this._restoreAfterDrain || !this._overlay?.isVisible()) {
                this._queueStepId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 120, () => {
                    this._queueStepId = 0;
                    if (!this._drainingQueue) {
                        this._restoreSavedSnapshotNow();
                    }
                    return GLib.SOURCE_REMOVE;
                });
            }
            return;
        }

        this._drainingQueue = true;
        const job = this._pasteQueue.shift();

        const dispatchKeys = preDelayMs => {
            if (!job.autoPaste) {
                this._drainNextPaste();
                return;
            }
            this._autoPaster.ensureWindowActive(job.targetWin);
            this._queueStepId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, preDelayMs, () => {
                this._queueStepId = 0;
                this._autoPaster?.sendPasteNow(job.targetWin);
                // Give target app 70 ms to finish reading the clipboard before next queued item
                this._queueStepId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 70, () => {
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
                    dispatchKeys(55);
                } else {
                    this._drainNextPaste();
                }
            });
        } else {
            this._selectionBridge.claimPlainText(job.text, !job.preserveClipboard);
            dispatchKeys(28);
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
