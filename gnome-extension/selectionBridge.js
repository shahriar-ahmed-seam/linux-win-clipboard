import Gio from 'gi://Gio';
import GioUnix from 'gi://GioUnix';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';

const DAEMON_BUS = 'io.github.winclip.Daemon';
const DAEMON_PATH = '/io/github/winclip/Daemon';
const DAEMON_IFACE = 'io.github.winclip.Daemon';

const TRANSFER_TIMEOUT_MS = 1500;

/**
 * Watch-and-Reclaim Selection Bridge on Mutter's `Meta.Selection`.
 *
 * Uses ONLY native GNOME Shell 45-50 APIs (`Meta.SelectionSourceMemory` + Rust multi-MIME
 * XWayland/D-Bus helper — never unsupported GJS async vfuncs!).
 *
 * - Watches strictly `SELECTION_CLIPBOARD` (never touches Linux `SELECTION_PRIMARY`).
 * - Leaves source-app delayed rendering intact while the app is alive.
 * - Uses zero-copy D-Bus Unix FD passing (`BeginIngest` / `CommitIngest`) so large images never touch JS heap.
 * - Reclaims ownership automatically when the source app closes (`owner-changed` with `source === null`).
 * - Supports snapshot + silent restore for Emoji/Kaomoji/Symbol insertion so your clipboard is never clobbered!
 */
export class SelectionBridge {
    constructor() {
        this._selection = global.display.get_selection();
        this._ownedSource = null;
        this._lastReclaimable = null; // { entryId, mimes }
        this._ownerChangedId = 0;
        this._heartbeatId = 0;
        this._suppressUntilUs = 0;
        this._destroyed = false;
    }

    enable() {
        this._ownerChangedId = this._selection.connect(
            'owner-changed',
            this._onOwnerChanged.bind(this)
        );

        this._sendHeartbeat();
        this._heartbeatId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 6, () => {
            this._sendHeartbeat();
            return GLib.SOURCE_CONTINUE;
        });
    }

    disable() {
        this._destroyed = true;
        if (this._heartbeatId) {
            GLib.Source.remove(this._heartbeatId);
            this._heartbeatId = 0;
        }
        if (this._ownerChangedId && this._selection) {
            this._selection.disconnect(this._ownerChangedId);
            this._ownerChangedId = 0;
        }
        this._ownedSource = null;
        this._lastReclaimable = null;
    }

    /** Suppress self-paste echo capture for `ms` milliseconds. */
    suppressCaptureFor(ms = 1200) {
        this._suppressUntilUs = GLib.get_monotonic_time() + ms * 1000;
    }

    /** Snapshot the last reclaimable entry (so emoji/symbol paste can restore it afterward). */
    snapshotActiveEntry() {
        return this._lastReclaimable ? { ...this._lastReclaimable } : null;
    }

    /**
     * Claim clipboard for a stored Rust history entry (`plainOnly = true` strips HTML).
     * Calls `onReady(ok)` once the clipboard selection is live and ready for `Ctrl+V`!
     */
    claimStoredEntry(entryId, mimes, plainOnly, onReady) {
        this.suppressCaptureFor(1500);

        const isRichMulti = !plainOnly && mimes.includes('text/html');
        if (isRichMulti) {
            // Ask Rust winclipd to offer BOTH text/html + text/plain;charset=utf-8 simultaneously
            // (Mutter bridges X11 multi-target clipboard to every native Wayland + XWayland app!)
            Gio.DBus.session.call(
                DAEMON_BUS,
                DAEMON_PATH,
                DAEMON_IFACE,
                'SetClipboardMultiMime',
                new GLib.Variant('(xb)', [entryId, false]),
                new GLib.VariantType('(b)'),
                Gio.DBusCallFlags.NONE,
                1500,
                null,
                (conn, res) => {
                    let ok = false;
                    try {
                        [ok] = conn.call_finish(res).deep_unpack();
                    } catch (_e) {
                        ok = false;
                    }
                    if (ok) {
                        this._lastReclaimable = { entryId, mimes };
                        if (onReady) onReady(true);
                    } else {
                        // Fallback directly to Mutter SelectionSourceMemory plain text
                        this._claimSingleMimeViaFd(entryId, 'text/plain;charset=utf-8', mimes, onReady);
                    }
                }
            );
            return;
        }

        const primaryMime = mimes.includes('image/png')
            ? 'image/png'
            : (mimes.includes('text/uri-list') && !plainOnly)
                ? 'text/uri-list'
                : 'text/plain;charset=utf-8';

        this._claimSingleMimeViaFd(entryId, primaryMime, mimes, onReady);
    }

    /** Claim clipboard for a GIF (offers image/gif + text/html + text/plain via Rust multi-MIME, fallback URL). */
    claimGif(localPath, url, onReady) {
        this.suppressCaptureFor(1500);
        Gio.DBus.session.call(
            DAEMON_BUS,
            DAEMON_PATH,
            DAEMON_IFACE,
            'SetClipboardGif',
            new GLib.Variant('(ss)', [localPath || '', url || '']),
            new GLib.VariantType('(b)'),
            Gio.DBusCallFlags.NONE,
            1500,
            null,
            (conn, res) => {
                let ok = false;
                try {
                    [ok] = conn.call_finish(res).deep_unpack();
                } catch (_e) {
                    ok = false;
                }
                if (ok) {
                    if (onReady) onReady(true);
                } else {
                    this.claimPlainText(url || '', false);
                    if (onReady) onReady(true);
                }
            }
        );
    }

    /**
     * Claim clipboard immediately for plain text (Emoji, Kaomoji, Symbol, or plain snippet)
     * directly inside Mutter via `Meta.SelectionSourceMemory`.
     */
    claimPlainText(text, updateReclaimable = false) {
        this.suppressCaptureFor(1500);
        const bytes = new GLib.Bytes(new TextEncoder().encode(text));
        const source = Meta.SelectionSourceMemory.new('text/plain;charset=utf-8', bytes);
        this._ownedSource = source;
        if (!updateReclaimable) {
            // Preserve `_lastReclaimable` so emoji paste can restore it afterward
        }
        this._selection.set_owner(Meta.SelectionType.SELECTION_CLIPBOARD, source);
        return true;
    }

    /** Silently restore a previously snapshotted clipboard entry (used after Emoji/Kaomoji/Symbol paste). */
    restoreSnapshot(snapshot) {
        if (!snapshot || !snapshot.entryId) return;
        this.suppressCaptureFor(1500);
        this.claimStoredEntry(snapshot.entryId, snapshot.mimes || ['text/plain;charset=utf-8'], false, null);
    }

    _claimSingleMimeViaFd(entryId, mime, fullMimes, onReady) {
        Gio.DBus.session.call_with_unix_fd_list(
            DAEMON_BUS,
            DAEMON_PATH,
            DAEMON_IFACE,
            'OpenPayload',
            new GLib.Variant('(xs)', [entryId, mime]),
            new GLib.VariantType('(h)'),
            Gio.DBusCallFlags.NONE,
            2000,
            null,
            null,
            (conn, res) => {
                try {
                    const [reply, fdList] = conn.call_with_unix_fd_list_finish(res);
                    const [fdIndex] = reply.deep_unpack();
                    const fds = fdList.steal_fds();
                    const fd = fds[fdIndex];
                    const inStream = new GioUnix.InputStream({ fd, close_fd: true });
                    const outMem = Gio.MemoryOutputStream.new_resizable();
                    outMem.splice_async(
                        inStream,
                        Gio.OutputStreamSpliceFlags.CLOSE_SOURCE | Gio.OutputStreamSpliceFlags.CLOSE_TARGET,
                        GLib.PRIORITY_DEFAULT,
                        null,
                        (os, spliceRes) => {
                            try {
                                os.splice_finish(spliceRes);
                                const gbytes = os.steal_as_bytes();
                                const source = Meta.SelectionSourceMemory.new(mime, gbytes);
                                this._ownedSource = source;
                                this._lastReclaimable = { entryId, mimes: fullMimes };
                                this._selection.set_owner(Meta.SelectionType.SELECTION_CLIPBOARD, source);
                                if (onReady) onReady(true);
                            } catch (e) {
                                console.warn(`WinClip: Failed reading payload stream: ${e.message}`);
                                if (onReady) onReady(false);
                            }
                        }
                    );
                } catch (e) {
                    console.warn(`WinClip: OpenPayload failed: ${e.message}`);
                    if (onReady) onReady(false);
                }
            }
        );
    }

    _sendHeartbeat() {
        Gio.DBus.session.call(
            DAEMON_BUS,
            DAEMON_PATH,
            DAEMON_IFACE,
            'NotifyGnomeExtensionHeartbeat',
            null,
            null,
            Gio.DBusCallFlags.NONE,
            400,
            null,
            () => {}
        );
    }

    _onOwnerChanged(sel, selectionType, source) {
        if (this._destroyed) return;
        if (selectionType !== Meta.SelectionType.SELECTION_CLIPBOARD) return;

        // 1. Self-loop guard: ignore when WE just claimed ownership
        if (source && source === this._ownedSource) {
            return;
        }

        // 2. Source app exited! Mutter fires owner-changed with source === null.
        //    Reclaim the last eligible entry seamlessly so Ctrl+V keeps working!
        if (!source) {
            if (this._lastReclaimable) {
                const { entryId, mimes } = this._lastReclaimable;
                this.claimStoredEntry(entryId, mimes, false, null);
            }
            return;
        }

        // 3. Ignore brief echo window from our own self-paste / emoji restore
        if (GLib.get_monotonic_time() < this._suppressUntilUs) {
            return;
        }

        // 4. New external copy: inspect metadata ONLY (zero delayed-render storm)
        this._inspectAndIngest(sel);
    }

    _inspectAndIngest(sel) {
        const mimes = sel.get_mimetypes(Meta.SelectionType.SELECTION_CLIPBOARD);
        if (!mimes || mimes.length === 0) return;

        // Privacy gate: password manager sensitive hint
        const sensitive = mimes.some(m =>
            m === 'x-kde-passwordManagerHint'
            || m === 'application/x-nspasteboard-concealed'
            || m === 'application/x-password-manager-hint'
        );
        if (sensitive) {
            this._lastReclaimable = null;
            return;
        }

        const focusWin = global.display.focus_window;
        const sourceApp = focusWin
            ? (focusWin.get_wm_class() || focusWin.get_gtk_application_id() || '')
            : '';
        if (sourceApp.toLowerCase().includes('winclip')) return;

        // Step 1: BeginIngest -> Rust picks canonical MIMEs & opens kernel pipes
        Gio.DBus.session.call_with_unix_fd_list(
            DAEMON_BUS,
            DAEMON_PATH,
            DAEMON_IFACE,
            'BeginIngest',
            new GLib.Variant('(sasb)', [sourceApp, mimes, sensitive]),
            new GLib.VariantType('(ta{sh})'),
            Gio.DBusCallFlags.NONE,
            1500,
            null,
            null,
            (conn, res) => {
                if (this._destroyed) return;
                let ingestId = 0;
                let fdMap = null;
                let fdList = null;
                try {
                    const [reply, list] = conn.call_with_unix_fd_list_finish(res);
                    [ingestId, fdMap] = reply.deep_unpack();
                    fdList = list;
                } catch (_e) {
                    return;
                }

                if (!ingestId || !fdMap || !fdList) {
                    this._lastReclaimable = null;
                    return;
                }

                const entries = Object.entries(fdMap);
                if (entries.length === 0) {
                    this._lastReclaimable = null;
                    return;
                }

                // Steal all FDs from fdList immediately so closing each OutputStream signals immediate EOF to Rust!
                const stolenFds = fdList.steal_fds();
                const statuses = {};
                let remaining = entries.length;

                const finishOne = (mime, code) => {
                    statuses[mime] = code;
                    remaining -= 1;
                    if (remaining === 0) {
                        this._commitIngest(ingestId, statuses);
                    }
                };

                for (const [mime, fdIdx] of entries) {
                    const fd = stolenFds[fdIdx];
                    if (fd === undefined || fd < 0) {
                        finishOne(mime, 1);
                        continue;
                    }

                    const outStream = new GioUnix.OutputStream({ fd, close_fd: true });
                    const cancellable = new Gio.Cancellable();
                    const timeoutId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, TRANSFER_TIMEOUT_MS, () => {
                        cancellable.cancel();
                        return GLib.SOURCE_REMOVE;
                    });

                    sel.transfer_async(
                        Meta.SelectionType.SELECTION_CLIPBOARD,
                        mime,
                        -1,
                        outStream,
                        cancellable,
                        (s, transferRes) => {
                            GLib.Source.remove(timeoutId);
                            let code = 0;
                            try {
                                s.transfer_finish(transferRes);
                            } catch (_e) {
                                code = 1;
                            }
                            try {
                                outStream.close(null);
                            } catch (_e) {
                                // Ignore close error on broken pipe (e.g. >4 MB cap abort)
                            }
                            finishOne(mime, code);
                        }
                    );
                }
            }
        );
    }

    _commitIngest(ingestId, statuses) {
        if (this._destroyed) return;
        Gio.DBus.session.call(
            DAEMON_BUS,
            DAEMON_PATH,
            DAEMON_IFACE,
            'CommitIngest',
            new GLib.Variant('(ta{su})', [ingestId, statuses]),
            new GLib.VariantType('(xas)'),
            Gio.DBusCallFlags.NONE,
            3000,
            null,
            (conn, res) => {
                try {
                    const [entryId, mimes] = conn.call_finish(res).deep_unpack();
                    if (entryId > 0 && mimes && mimes.length > 0) {
                        this._lastReclaimable = { entryId, mimes };
                    } else {
                        this._lastReclaimable = null;
                    }
                } catch (_e) {
                    this._lastReclaimable = null;
                }
            }
        );
    }
}
