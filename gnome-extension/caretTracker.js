import GLib from 'gi://GLib';
import Mtk from 'gi://Mtk';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as IBusManager from 'resource:///org/gnome/shell/misc/ibusManager.js';

/**
 * 4-Tier Caret Resolution Waterfall for GNOME Shell 46+ Wayland:
 *   Tier 1: IBusManager `'set-cursor-location'` signal (covers Wayland text-input-v3 via InputMethod + IBus/XWayland)
 *   Tier 2: `Main.inputMethod._cursorRect` when `Main.inputMethod.currentFocus != null`
 *   Tier 3: Mouse cursor `global.get_pointer()` (ergonomic fallback for terminals / non-text views)
 *   Tier 4: Active monitor bottom-right workarea (exact Windows no-caret fallback)
 */
export class CaretTracker {
    constructor() {
        this._caret = null; // { x, y, width, height, timestamp }
        this._ibusLocId = 0;
        this._ibusOutId = 0;
        this._ibusManager = null;
    }

    enable() {
        try {
            this._ibusManager = IBusManager.getIBusManager();
            if (this._ibusManager) {
                this._ibusLocId = this._ibusManager.connect('set-cursor-location', (_mgr, loc) => {
                    if (loc && (loc.x !== 0 || loc.y !== 0 || loc.height > 0)) {
                        this._caret = {
                            x: loc.x,
                            y: loc.y,
                            width: loc.width || 1,
                            height: loc.height || 18,
                            timestamp: GLib.get_monotonic_time(),
                        };
                    }
                });
                this._ibusOutId = this._ibusManager.connect('focus-out', () => {
                    // Keep caret briefly in case focus-out fired right as shortcut triggered
                });
            }
        } catch (e) {
            console.warn(`WinClip CaretTracker: IBus hook unavailable (${e.message})`);
        }
    }

    disable() {
        if (this._ibusManager) {
            if (this._ibusLocId) {
                this._ibusManager.disconnect(this._ibusLocId);
                this._ibusLocId = 0;
            }
            if (this._ibusOutId) {
                this._ibusManager.disconnect(this._ibusOutId);
                this._ibusOutId = 0;
            }
            this._ibusManager = null;
        }
        this._caret = null;
    }

    /**
     * Resolve clamped `{ x, y }` origin for the floating `popupW × popupH` Windows 11 panel.
     */
    resolvePopupOrigin(focusWindow, popupW, popupH, preferPointerIfNoCaret = true) {
        const margin = 12;
        const gap = 8;

        const frame = focusWindow ? focusWindow.get_frame_rect() : null;
        const now = GLib.get_monotonic_time();

        // Tier 1: Recent IBus / InputMethod cursor-location signal
        let candidate = this._caret;

        // Tier 2: Live `Main.inputMethod._cursorRect` if an IM surface currently has focus
        if ((!candidate || (now - candidate.timestamp) >= 5_000_000) && Main.inputMethod?.currentFocus) {
            const imRect = Main.inputMethod._cursorRect;
            if (imRect && (imRect.x !== 0 || imRect.y !== 0) && imRect.height > 0) {
                candidate = {
                    x: imRect.x,
                    y: imRect.y,
                    width: imRect.width || 1,
                    height: imRect.height || 18,
                    timestamp: now,
                };
            }
        }

        const caretValid = Boolean(
            candidate
            && candidate.height > 0
            && (now - candidate.timestamp) < 5_000_000
            && (!frame || (
                candidate.x >= frame.x - 24
                && candidate.x <= frame.x + frame.width + 24
                && candidate.y >= frame.y - 24
                && candidate.y <= frame.y + frame.height + 24
            ))
        );

        let anchorX;
        let anchorY;
        let anchorH;

        if (caretValid) {
            anchorX = candidate.x;
            anchorY = candidate.y;
            anchorH = candidate.height;
        } else if (preferPointerIfNoCaret) {
            // Tier 3: Mouse pointer
            const [px, py] = global.get_pointer();
            anchorX = px;
            anchorY = py;
            anchorH = 16;
        } else {
            // Tier 4: Bottom-right of active monitor workarea
            const mon = global.display.get_current_monitor();
            const wa = Main.layoutManager.getWorkAreaForMonitor(mon);
            return {
                x: Math.round(wa.x + wa.width - popupW - margin),
                y: Math.round(wa.y + wa.height - popupH - margin),
            };
        }

        let monitorIdx = 0;
        try {
            monitorIdx = global.display.get_monitor_index_for_rect(
                new Mtk.Rectangle({
                    x: Math.round(anchorX),
                    y: Math.round(anchorY),
                    width: 1,
                    height: 1,
                })
            );
        } catch (_e) {
            monitorIdx = global.display.get_current_monitor();
        }
        if (monitorIdx < 0) {
            monitorIdx = global.display.get_current_monitor();
        }

        const wa = Main.layoutManager.getWorkAreaForMonitor(monitorIdx);

        // Prefer directly below the text caret; flip above if clipped by bottom edge/dock
        let y = anchorY + anchorH + gap;
        if (y + popupH > wa.y + wa.height - margin) {
            y = anchorY - popupH - gap;
        }

        // Final hard clamp inside active monitor work area
        const x = Math.max(wa.x + margin, Math.min(anchorX, wa.x + wa.width - popupW - margin));
        y = Math.max(wa.y + margin, Math.min(y, wa.y + wa.height - popupH - margin));

        return { x: Math.round(x), y: Math.round(y) };
    }
}
