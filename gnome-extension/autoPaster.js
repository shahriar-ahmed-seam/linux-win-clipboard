import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';

// Linux evdev hardware keycodes (layout-independent: works on US, Bangla, Arabic, etc.)
const KEY_LEFTCTRL = 29;
const KEY_LEFTSHIFT = 42;
const KEY_V = 47;

const TERMINAL_RE =
    /ptyxis|terminal|console|kgx|konsole|tilix|terminator|alacritty|kitty|ghostty|wezterm|foot|xterm|urxvt|rxvt|warp|hyper|tabby|blackbox|rio|contour/i;

/**
 * Native GNOME Wayland Auto-Paster using Mutter's Clutter VirtualInputDevice
 * with physical evdev hardware keycodes (`notify_key`).
 *
 * - Zero external dependencies (no xdotool, wtype, ydotool, or /dev/uinput permissions).
 * - Layout-independent (works even when keyboard layout is Bangla / non-Latin).
 * - Automatically dispatches Ctrl+Shift+V for terminals and Ctrl+V everywhere else.
 * - Supports both one-shot delayed paste (`pasteInto`) and queued immediate dispatch (`sendPasteNow`).
 */
export class AutoPaster {
    constructor() {
        const backend = global.stage.context
            ? global.stage.context.get_backend()
            : Clutter.get_default_backend();
        this._keyboard = backend
            .get_default_seat()
            .create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
        this._pasteTimeoutId = 0;
        this._afterTimeoutId = 0;
    }

    ensureWindowActive(targetWindow) {
        if (targetWindow && global.display.get_focus_window() !== targetWindow) {
            try {
                targetWindow.activate(global.get_current_time());
            } catch (_e) {
                // Target window may have closed
            }
        }
    }

    sendPasteNow(targetWindow) {
        if (!this._keyboard) return false;

        const win = global.display.get_focus_window() ?? targetWindow;
        const id = `${win?.get_wm_class() ?? ''} ${win?.get_gtk_application_id() ?? ''}`;
        const keys = TERMINAL_RE.test(id)
            ? [KEY_LEFTCTRL, KEY_LEFTSHIFT, KEY_V]
            : [KEY_LEFTCTRL, KEY_V];

        let t = GLib.get_monotonic_time();
        for (const code of keys) {
            this._keyboard.notify_key(t, code, Clutter.KeyState.PRESSED);
            t += 1000; // 1 ms spacing prevents dropped events
        }
        for (const code of [...keys].reverse()) {
            this._keyboard.notify_key(t, code, Clutter.KeyState.RELEASED);
            t += 1000;
        }
        return true;
    }

    pasteInto(targetWindow, delayMs = 130, onAfterPaste = null, restoreDelayMs = 250) {
        this._cancelTimers();
        this.ensureWindowActive(targetWindow);

        this._pasteTimeoutId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, delayMs, () => {
            this._pasteTimeoutId = 0;
            this.sendPasteNow(targetWindow);

            if (onAfterPaste) {
                this._afterTimeoutId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, restoreDelayMs, () => {
                    this._afterTimeoutId = 0;
                    try {
                        onAfterPaste();
                    } catch (_e) { /* ignore restore error */ }
                    return GLib.SOURCE_REMOVE;
                });
            }

            return GLib.SOURCE_REMOVE;
        });

        return true;
    }

    _cancelTimers() {
        if (this._pasteTimeoutId) {
            GLib.Source.remove(this._pasteTimeoutId);
            this._pasteTimeoutId = 0;
        }
        if (this._afterTimeoutId) {
            GLib.Source.remove(this._afterTimeoutId);
            this._afterTimeoutId = 0;
        }
    }

    destroy() {
        this._cancelTimers();
        this._keyboard = null;
    }
}
