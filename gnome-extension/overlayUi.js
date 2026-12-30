import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Pango from 'gi://Pango';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import { makeFluentIcon } from './icons.js';

const DAEMON_BUS = 'io.github.winclip.Daemon';
const DAEMON_PATH = '/io/github/winclip/Daemon';
const DAEMON_IFACE = 'io.github.winclip.Daemon';

// Exact Windows 11 360 × 440 DIPs — ALL heights & positions snapped to multiples of 4px so
// every clip edge lands on an exact integer physical pixel at 100%, 125%, 150%, and 200% scaling!
export const PANEL_W = 360;
export const PANEL_H = 440;
const CONTENT_W = 334;       // 12px left + 334px content + 14px right gutter = 360px exact
const TOP_CHROME_H = 24;     // 24 × 1.25 = 30.0 px
const NAV_BAR_H = 40;        // 40 × 1.25 = 50.0 px  (y = 64 => 80.0 px)
const HEADER_H = 40;         // 40 × 1.25 = 50.0 px  (y = 104 => 130.0 px)
const SEARCH_H = 40;         // 40 × 1.25 = 50.0 px
const CAT_BAR_H = 36;        // 36 × 1.25 = 45.0 px  (y = 404 => 505.0 px)
const BODY_H = PANEL_H - TOP_CHROME_H - NAV_BAR_H; // 376 px exact (376 × 1.25 = 470.0 px)

function snap4(v) {
    return Math.round(v / 4) * 4;
}

const TABS = [
    { id: 'recent', tip: 'Most recently used' },
    { id: 'emoji', tip: 'Emoji' },
    { id: 'gif', tip: 'GIF' },
    { id: 'kaomoji', tip: 'Kaomoji' },
    { id: 'symbols', tip: 'Symbols' },
    { id: 'clipboard', tip: 'Clipboard history' },
];

const EMOJI_CATS = [
    { key: 'smileys', label: '😀' },
    { key: 'people', label: '👋' },
    { key: 'animals', label: '🐻' },
    { key: 'food', label: '🍔' },
    { key: 'travel', label: '🚗' },
    { key: 'activities', label: '⚽' },
    { key: 'objects', label: '💡' },
    { key: 'symbols', label: '❤️' },
    { key: 'flags', label: '🏁' },
];

const SKIN_SWATCHES = ['✋', '✋🏻', '✋🏼', '✋🏽', '✋🏾', '✋🏿'];

const KAOMOJI_CATS = [
    { key: 'classic', label: ':-)' },
    { key: 'happy', label: '^_^' },
    { key: 'greeting', label: 'o/' },
    { key: 'cute', label: 'UwU' },
    { key: 'sad', label: 'T_T' },
    { key: 'angry', label: '>_<' },
    { key: 'love', label: '♥' },
    { key: 'animals', label: 'ᴥ' },
];

const SYMBOL_CATS = [
    { key: 'general', label: '§' },
    { key: 'currency', label: '$' },
    { key: 'latin', label: 'é' },
    { key: 'geometric', label: '◆' },
    { key: 'math', label: '±' },
    { key: 'language', label: 'Ω' },
    { key: 'supplemental', label: '⌘' },
];

/**
 * Compositor-native Windows 11 `360 × 440 px` Floating Overlay rendered directly inside `Main.uiGroup`.
 *
 * - Mounted on `Main.uiGroup` (NOT `addTopChrome` with `trackFullscreen`), so pressing the Super key
 *   to open/close Activities Overview NEVER revives a closed clipboard.
 * - All panel coordinates and internal band boundaries are exact multiples of 4px (`border: none` +
 *   inset border shadow) so fractional scaling (125%/150%) NEVER produces subpixel scissor bleeds.
 * - Scroll view is painted BEFORE opaque header/search/category bands and triggers `_panel.queue_redraw()`
 *   on scroll, eliminating GNOME Wayland partial-damage ghost artifacts on borders completely.
 */
export class OverlayUi {
    constructor({
        caretTracker,
        autoPaster,
        onPasteStored,
        onPasteText,
        onPasteGif,
        onOpenSettings,
        onOverlayHidden,
    }) {
        this._caretTracker = caretTracker;
        this._autoPaster = autoPaster;
        this._onPasteStored = onPasteStored;
        this._onPasteText = onPasteText;
        this._onPasteGif = onPasteGif;
        this._onOpenSettings = onOpenSettings;
        this._onOverlayHidden = onOverlayHidden;

        this._visible = false;
        this._unredirectDisabled = false;
        this._capturedEventId = 0;
        this._consumedKeycodes = new Set();
        this._activeSearchEntry = null;
        this._activeSearchActivateFn = null;
        this._activeTab = 'clipboard';
        this._renderGen = 0;
        this._settings = {
            history_enabled: true,
            theme_mode: 'system',
            auto_paste: true,
            move_pasted_to_top: false,
            open_near_cursor: true,
            emoji_skin_tone: 0,
        };
        this._items = [];
        this._selectedIdx = 0;
        this._cardActors = [];
        this._clipScroll = null;
        this._clipCardsBox = null;
        this._clipClearBtn = null;
        this._contextMenu = null;
        this._searchOpen = false;
        this._emojiCat = 'smileys';
        this._kaomojiCat = 'classic';
        this._symbolCat = 'general';
        this._dragging = false;
        this._dragOffsetX = 0;
        this._dragOffsetY = 0;

        this._ifaceSettings = new Gio.Settings({ schema_id: 'org.gnome.desktop.interface' });
        this._themeSigIds = [];
        this._overviewShowingId = 0;

        this._buildUi();
        this._connectSignals();
    }

    _buildUi() {
        this._backdrop = new St.Widget({
            style_class: 'winclip-backdrop winclip-dark',
            reactive: true,
            visible: false,
            x: 0,
            y: 0,
            width: global.stage.width,
            height: global.stage.height,
        });

        this._backdrop.connect('button-press-event', (_actor, event) => {
            if (this._contextMenu) {
                const [ex, ey] = event.get_coords();
                if (!this._pointInActor(this._contextMenu, ex, ey)) {
                    this._closeContextMenu();
                }
                return Clutter.EVENT_STOP;
            }
            const [ex, ey] = event.get_coords();
            if (!this._pointInActor(this._panel, ex, ey)) {
                this.hide();
                return Clutter.EVENT_STOP;
            }
            return Clutter.EVENT_PROPAGATE;
        });

        this._backdrop.connect('motion-event', (_actor, event) => {
            if (!this._dragging) return Clutter.EVENT_PROPAGATE;
            const [ex, ey] = event.get_coords();
            const nx = Math.max(0, Math.min(ex - this._dragOffsetX, global.stage.width - PANEL_W));
            const ny = Math.max(0, Math.min(ey - this._dragOffsetY, global.stage.height - PANEL_H));
            this._panel.set_position(snap4(nx), snap4(ny));
            return Clutter.EVENT_STOP;
        });

        this._backdrop.connect('button-release-event', () => {
            if (this._dragging) {
                this._dragging = false;
                return Clutter.EVENT_STOP;
            }
            return Clutter.EVENT_PROPAGATE;
        });

        // Strictly locked 360 × 440 px panel (zero outer border offset; inset shadow paints 1px border)
        this._panel = new St.Widget({
            style_class: 'winclip-panel',
            reactive: true,
            width: PANEL_W,
            height: PANEL_H,
            clip_to_allocation: true,
        });
        this._backdrop.add_child(this._panel);

        // Fixed Body Viewport mounted FIRST at y = 64 (painted underneath top chrome/nav for zero bleed)
        this._body = new St.Widget({
            style_class: 'winclip-body',
            x: 0,
            y: TOP_CHROME_H + NAV_BAR_H,
            width: PANEL_W,
            height: BODY_H,
            clip_to_allocation: true,
        });
        this._panel.add_child(this._body);

        // 1. Fixed Top Drag Bar (360 × 24 px, opaque, painted AFTER body)
        const topChrome = new St.Widget({
            style_class: 'winclip-top-chrome',
            layout_manager: new Clutter.BinLayout(),
            reactive: true,
            x: 0,
            y: 0,
            width: PANEL_W,
            height: TOP_CHROME_H,
            clip_to_allocation: true,
        });

        const dragPill = new St.Widget({
            style_class: 'winclip-drag-pill',
            x_align: Clutter.ActorAlign.CENTER,
            y_align: Clutter.ActorAlign.CENTER,
            x_expand: true,
            y_expand: true,
        });
        topChrome.add_child(dragPill);

        const closeBtn = new St.Button({
            style_class: 'winclip-close-btn',
            child: makeFluentIcon('close', 14, 14, () => this._isDarkMode()),
            x_align: Clutter.ActorAlign.END,
            y_align: Clutter.ActorAlign.CENTER,
            x_expand: true,
        });
        closeBtn.connect('clicked', () => this.hide());
        topChrome.add_child(closeBtn);

        topChrome.connect('button-press-event', (_actor, event) => {
            if (event.get_button() !== 1) return Clutter.EVENT_PROPAGATE;
            const [ex, ey] = event.get_coords();
            if (this._pointInActor(closeBtn, ex, ey)) return Clutter.EVENT_PROPAGATE;
            this._dragging = true;
            this._dragOffsetX = ex - this._panel.x;
            this._dragOffsetY = ey - this._panel.y;
            return Clutter.EVENT_STOP;
        });
        this._panel.add_child(topChrome);

        // 2. Fixed 6-Icon Top Tab Strip (360 × 40 px at y = 24, opaque, painted AFTER body)
        const navBar = new St.BoxLayout({
            style_class: 'winclip-nav-bar',
            x: 0,
            y: TOP_CHROME_H,
            width: PANEL_W,
            height: NAV_BAR_H,
            clip_to_allocation: true,
        });
        this._navIndicators = new Map();

        for (const tab of TABS) {
            const col = new St.BoxLayout({
                vertical: true,
                x_align: Clutter.ActorAlign.CENTER,
                y_align: Clutter.ActorAlign.CENTER,
            });
            const iconWidget = makeFluentIcon(tab.id, 20, 18, () => this._isDarkMode());
            const ind = new St.Widget({
                style_class: 'winclip-nav-indicator',
                x_align: Clutter.ActorAlign.CENTER,
            });
            col.add_child(iconWidget);
            col.add_child(ind);

            const btn = new St.Button({
                style_class: 'winclip-nav-btn',
                child: col,
                width: 56,
                height: 32,
            });
            btn.connect('clicked', () => this._selectTab(tab.id));
            navBar.add_child(btn);
            this._navIndicators.set(tab.id, ind);
        }
        this._panel.add_child(navBar);

        // Crisp 1px click-through outer border overlay always painted on top
        this._borderFrame = new St.Widget({
            style_class: 'winclip-border-frame',
            reactive: false,
            x: 0,
            y: 0,
            width: PANEL_W,
            height: PANEL_H,
        });
        this._panel.add_child(this._borderFrame);

        Main.uiGroup.add_child(this._backdrop);
    }

    _connectSignals() {
        const apply = () => this._applyTheme();
        this._themeSigIds.push(this._ifaceSettings.connect('changed::color-scheme', apply));
        this._themeSigIds.push(this._ifaceSettings.connect('changed::gtk-theme', apply));
        this._applyTheme();

        this._overviewShowingId = Main.overview.connect('showing', () => {
            if (this._visible) {
                this.hide();
            }
        });
    }

    _isDarkMode() {
        const mode = this._settings?.theme_mode || 'system';
        if (mode === 'dark') return true;
        if (mode === 'light') return false;
        try {
            const cs = this._ifaceSettings.get_string('color-scheme') || '';
            if (cs.includes('prefer-dark')) return true;
            if (cs.includes('prefer-light')) return false;
            const gt = this._ifaceSettings.get_string('gtk-theme') || '';
            return gt.toLowerCase().includes('dark');
        } catch (_e) {
            return true;
        }
    }

    _applyTheme() {
        const dark = this._isDarkMode();
        this._backdrop.remove_style_class_name('winclip-dark');
        this._backdrop.remove_style_class_name('winclip-light');
        this._backdrop.add_style_class_name(dark ? 'winclip-dark' : 'winclip-light');
        this._panel.queue_redraw();
    }

    isVisible() {
        return this._visible;
    }

    toggle(tab = 'clipboard') {
        if (this._visible && this._activeTab === tab) {
            this.hide();
        } else {
            this.show(tab);
        }
    }

    show(tab = 'clipboard') {
        this._closeContextMenu();
        this._renderGen += 1;
        const showGen = this._renderGen;

        this._targetWindow = global.display.focus_window;
        this._activeTab = tab || 'clipboard';
        this._searchOpen = false;
        this._selectedIdx = 0;

        this._backdrop.set_size(global.stage.width, global.stage.height);
        Main.uiGroup.set_child_above_sibling(this._backdrop, null);
        this._applyTheme();

        const pos = this._caretTracker.resolvePopupOrigin(
            this._targetWindow,
            PANEL_W,
            PANEL_H,
            this._settings.open_near_cursor !== false
        );
        this._panel.set_size(PANEL_W, PANEL_H);
        this._panel.set_position(snap4(pos.x), snap4(pos.y));

        this._backdrop.show();
        this._visible = true;
        this._setUnredirectDisabled(true);

        // Zero-focus-loss non-modal input filter (WS_EX_NOACTIVATE parity):
        // Never calls Main.pushModal or global.stage.set_key_focus, so the background Wayland/XWayland
        // window NEVER receives wl_keyboard.leave or FocusOut (zero background window blink/refresh!).
        if (global.stage.get_key_focus() !== null) {
            global.stage.set_key_focus(null);
        }
        if (!this._capturedEventId) {
            this._consumedKeycodes.clear();
            this._capturedEventId = global.stage.connect(
                'captured-event',
                this._onCapturedEvent.bind(this)
            );
        }
        this._selectTab(this._activeTab);

        this._daemonCall('GetSettings', null, '(s)', json => {
            if (!this._visible || showGen > this._renderGen) return;
            try {
                const fresh = JSON.parse(json);
                const themeChanged = fresh.theme_mode !== this._settings.theme_mode;
                const enabledChanged = fresh.history_enabled !== this._settings.history_enabled;
                this._settings = fresh;
                if (themeChanged) this._applyTheme();
                if (enabledChanged && this._activeTab === 'clipboard') {
                    this._renderClipboardTab();
                }
            } catch (_e) { /* keep current */ }
        });
    }

    hide() {
        const wasVisible = this._visible;
        this._renderGen += 1;
        this._closeContextMenu();
        this._dragging = false;
        this._clipCardsBox = null;
        this._clipClearBtn = null;
        this._clipScroll = null;
        this._activeSearchEntry = null;
        this._activeSearchActivateFn = null;
        if (this._capturedEventId) {
            global.stage.disconnect(this._capturedEventId);
            this._capturedEventId = 0;
        }
        this._consumedKeycodes.clear();
        this._backdrop.hide();
        this._visible = false;
        this._setUnredirectDisabled(false);
        if (wasVisible && this._onOverlayHidden) {
            this._onOverlayHidden();
        }
    }

    /**
     * Keep Mutter compositing active while our overlay is visible (supports GNOME 45-47 and 48+).
     */
    _setUnredirectDisabled(disabled) {
        if (disabled === this._unredirectDisabled) return;
        try {
            if (global.compositor?.disable_unredirect) {
                if (disabled) global.compositor.disable_unredirect();
                else global.compositor.enable_unredirect();
            } else if (Meta.disable_unredirect_for_display) {
                if (disabled) Meta.disable_unredirect_for_display(global.display);
                else Meta.enable_unredirect_for_display(global.display);
            }
            this._unredirectDisabled = disabled;
        } catch (e) {
            console.warn(`WinClip: unredirect toggle failed: ${e.message}`);
        }
    }

    /**
     * Non-modal stage key filter: intercepts user typing while the panel is open without
     * ever revoking Wayland/XWayland focus from the underlying application window, and
     * lets AutoPaster's synthetic Ctrl+V / Ctrl+Shift+V pass straight through.
     */
    _onCapturedEvent(_stage, event) {
        if (!this._visible) return Clutter.EVENT_PROPAGATE;

        const type = event.type();
        if (type !== Clutter.EventType.KEY_PRESS && type !== Clutter.EventType.KEY_RELEASE) {
            return Clutter.EVENT_PROPAGATE;
        }

        if (this._autoPaster?.isPassthroughEvent(event)) {
            return Clutter.EVENT_PROPAGATE;
        }

        const hw = event.get_hardware_keycode();
        const sym = event.get_key_symbol();

        const isModifierKey = (
            sym === Clutter.KEY_Super_L || sym === Clutter.KEY_Super_R ||
            sym === Clutter.KEY_Meta_L || sym === Clutter.KEY_Meta_R ||
            sym === Clutter.KEY_Control_L || sym === Clutter.KEY_Control_R ||
            sym === Clutter.KEY_Shift_L || sym === Clutter.KEY_Shift_R ||
            sym === Clutter.KEY_Alt_L || sym === Clutter.KEY_Alt_R ||
            sym === Clutter.KEY_ISO_Level3_Shift || sym === Clutter.KEY_Caps_Lock
        );
        if (isModifierKey || (event.get_state() & Clutter.ModifierType.MOD4_MASK)) {
            this._consumedKeycodes.delete(hw);
            return Clutter.EVENT_PROPAGATE;
        }

        if (type === Clutter.EventType.KEY_RELEASE) {
            if (this._consumedKeycodes.has(hw)) {
                this._consumedKeycodes.delete(hw);
                return Clutter.EVENT_STOP;
            }
            return Clutter.EVENT_PROPAGATE;
        }

        this._consumedKeycodes.add(hw);
        this._onKeyPress(event);
        return Clutter.EVENT_STOP;
    }

    _makeSearchEntry(hintText, widthPx, initialText = '', onActivate = null) {
        const entry = new St.Entry({
            style_class: 'winclip-search-entry',
            hint_text: hintText,
            text: initialText,
            width: widthPx,
            height: 32,
            can_focus: false,
            reactive: true,
        });
        entry.clutter_text.editable = false;
        entry.clutter_text.reactive = false;
        this._activeSearchEntry = entry;
        this._activeSearchActivateFn = onActivate;
        return entry;
    }

    refreshIfVisible() {
        if (this._visible && this._activeTab === 'clipboard' && this._clipCardsBox) {
            this._reloadClipboardItems();
        }
    }

    destroy() {
        this.hide();
        if (this._overviewShowingId) {
            Main.overview.disconnect(this._overviewShowingId);
            this._overviewShowingId = 0;
        }
        for (const id of this._themeSigIds) {
            this._ifaceSettings.disconnect(id);
        }
        this._themeSigIds = [];
        if (this._backdrop.get_parent()) {
            Main.uiGroup.remove_child(this._backdrop);
        }
        this._backdrop.destroy();
    }

    _selectTab(tabId) {
        this._renderGen += 1;
        this._closeContextMenu();
        if (tabId === 'clipboard' && this._activeTab !== 'clipboard') {
            this._onOverlayHidden?.();
        }
        this._activeTab = tabId;
        this._searchOpen = false;
        this._selectedIdx = 0;
        this._clipScroll = null;
        this._clipCardsBox = null;
        this._clipClearBtn = null;
        this._activeSearchEntry = null;
        this._activeSearchActivateFn = null;

        for (const [id, ind] of this._navIndicators.entries()) {
            if (id === tabId) {
                ind.add_style_class_name('winclip-nav-indicator-active');
            } else {
                ind.remove_style_class_name('winclip-nav-indicator-active');
            }
        }

        switch (tabId) {
            case 'recent':
                this._renderRecentTab();
                break;
            case 'emoji':
                this._renderEmojiTab();
                break;
            case 'gif':
                this._renderGifTab();
                break;
            case 'kaomoji':
                this._renderKaomojiTab();
                break;
            case 'symbols':
                this._renderSymbolsTab();
                break;
            default:
                this._renderClipboardTab();
                break;
        }
        this._panel.queue_redraw();
    }

    /**
     * Scroll area placed at exact multiple-of-4 (x=0, y=yPx, width=360, height=heightPx).
     * Mounted BEFORE opaque header/search/category bands in `_body` and triggers
     * `this._panel.queue_redraw()` on every scroll change so Mutter NEVER leaves stale
     * fractional-scaling ghost pixels on neighboring borders.
     */
    _makeScrollArea(yPx, heightPx, contentBox) {
        const container = new St.Widget({
            style_class: 'winclip-scroll-container',
            layout_manager: new Clutter.BinLayout(),
            x: 0,
            y: yPx,
            width: PANEL_W,
            height: heightPx,
            clip_to_allocation: true,
        });

        const scroll = new St.ScrollView({
            style_class: 'winclip-scroll',
            hscrollbar_policy: St.PolicyType.NEVER,
            vscrollbar_policy: St.PolicyType.EXTERNAL,
            enable_mouse_scrolling: false,
            reactive: true,
            width: PANEL_W,
            height: heightPx,
            x_expand: true,
            y_expand: true,
            clip_to_allocation: true,
        });
        scroll.set_child ? scroll.set_child(contentBox) : scroll.add_actor(contentBox);
        container.add_child(scroll);

        const trackLayer = new St.Widget({
            reactive: false,
            width: PANEL_W,
            height: heightPx,
            x_expand: true,
            y_expand: true,
            clip_to_allocation: true,
        });
        const pill = new St.Widget({
            style_class: 'winclip-scroll-pill',
            reactive: false,
            width: 2,
            height: 32,
            x: PANEL_W - 6,
            y: 4,
            opacity: 0,
        });
        trackLayer.add_child(pill);
        container.add_child(trackLayer);

        const getAdj = () => scroll.vadjustment || scroll.get_vscroll_bar?.()?.get_adjustment?.();

        scroll.connect('scroll-event', (_actor, event) => {
            if (event.is_pointer_emulated?.()) {
                return Clutter.EVENT_STOP;
            }
            const adj = getAdj();
            if (!adj) return Clutter.EVENT_PROPAGATE;
            const step = Math.max(44, adj.step_increment || 44);
            let delta = 0;
            switch (event.get_scroll_direction()) {
                case Clutter.ScrollDirection.UP:
                    delta = -step;
                    break;
                case Clutter.ScrollDirection.DOWN:
                    delta = step;
                    break;
                case Clutter.ScrollDirection.SMOOTH: {
                    const [, dy] = event.get_scroll_delta();
                    delta = dy * step;
                    break;
                }
                default:
                    return Clutter.EVENT_PROPAGATE;
            }
            if (delta !== 0) {
                const cur = Number.isNaN(adj.value) ? 0 : adj.value;
                const maxVal = Math.max(0, (adj.upper || 0) - (adj.page_size || heightPx));
                const next = Math.round(Math.max(0, Math.min(maxVal, cur + delta)));
                adj.set_value(next);
                this._panel.queue_redraw();
            }
            return Clutter.EVENT_STOP;
        });

        let fadeTimeoutId = 0;
        let destroyed = false;

        const updatePill = reveal => {
            if (destroyed) return;
            // Force full-panel damage rect on scroll ticks so Mutter clears any subpixel edge cleanly
            this._panel.queue_redraw();
            const adj = getAdj();
            if (!adj) return;
            const upper = adj.upper || 0;
            const page = adj.page_size || heightPx;
            const maxScroll = upper - page;
            if (maxScroll <= 2) {
                pill.opacity = 0;
                return;
            }
            const trackPad = 4;
            const trackH = Math.max(24, heightPx - trackPad * 2);
            const pillH = Math.max(24, Math.min(trackH, Math.round((page / upper) * trackH)));
            const ratio = Math.max(0, Math.min(1, (adj.value || 0) / maxScroll));
            const pillY = trackPad + Math.round(ratio * (trackH - pillH));
            pill.set_size(2, pillH);
            pill.set_position(PANEL_W - 6, pillY);

            if (reveal) {
                pill.remove_all_transitions();
                pill.opacity = 180;
                if (fadeTimeoutId) {
                    GLib.Source.remove(fadeTimeoutId);
                    fadeTimeoutId = 0;
                }
                fadeTimeoutId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 650, () => {
                    fadeTimeoutId = 0;
                    if (!destroyed) {
                        pill.ease({
                            opacity: 0,
                            duration: 200,
                            mode: Clutter.AnimationMode.EASE_OUT_QUAD,
                        });
                    }
                    return GLib.SOURCE_REMOVE;
                });
            }
        };

        const adj = getAdj();
        const sigIds = [];
        if (adj) {
            sigIds.push(adj.connect('notify::value', () => updatePill(true)));
            sigIds.push(adj.connect('notify::upper', () => updatePill(false)));
            sigIds.push(adj.connect('notify::page-size', () => updatePill(false)));
        }

        container.connect('destroy', () => {
            destroyed = true;
            if (fadeTimeoutId) {
                GLib.Source.remove(fadeTimeoutId);
                fadeTimeoutId = 0;
            }
            if (adj) {
                for (const id of sigIds) {
                    adj.disconnect(id);
                }
            }
        });

        return { container, scroll };
    }

    /* ==================== CLIPBOARD TAB (40 + 336 = 376 px; w/ search: 40 + 40 + 296 = 376 px) ==================== */
    _renderClipboardTab(searchQuery = '') {
        this._renderGen += 1;
        this._body.destroy_all_children();
        this._cardActors = [];
        this._clipSearchEntry = null;
        this._clipScroll = null;

        if (!this._settings.history_enabled) {
            this._renderOffState();
            return;
        }

        const scrollY = this._searchOpen ? (HEADER_H + SEARCH_H) : HEADER_H;
        const scrollH = BODY_H - scrollY; // 336 or 296 px exact

        // 1. Mount scroll FIRST so opaque header/search paint cleanly OVER any top clip edge
        const cardsBox = new St.BoxLayout({
            style_class: 'winclip-cards-box',
            vertical: true,
            width: PANEL_W,
        });
        const { container, scroll } = this._makeScrollArea(scrollY, scrollH, cardsBox);
        this._clipScroll = scroll;
        this._clipCardsBox = cardsBox;
        this._body.add_child(container);

        // 2. Mount opaque Header (y = 0..40) AFTER scroll
        const header = new St.BoxLayout({
            style_class: 'winclip-header',
            x: 0,
            y: 0,
            width: PANEL_W,
            height: HEADER_H,
            clip_to_allocation: true,
        });
        const title = new St.Label({
            text: 'Clipboard',
            style_class: 'winclip-header-title',
            x_expand: true,
            y_align: Clutter.ActorAlign.CENTER,
        });
        const clearBtn = new St.Button({
            label: 'Clear all',
            style_class: 'winclip-clear-btn',
            y_align: Clutter.ActorAlign.CENTER,
        });
        this._clipClearBtn = clearBtn;
        clearBtn.connect('clicked', () => {
            this._daemonCall('ClearUnpinned', null, '(u)', () => {
                if (!this._visible) return;
                this._reloadClipboardItems();
            });
        });
        header.add_child(title);
        header.add_child(clearBtn);
        this._body.add_child(header);

        if (this._searchOpen) {
            const wrap = new St.BoxLayout({
                style_class: 'winclip-search-wrap',
                x: 0,
                y: HEADER_H,
                width: PANEL_W,
                height: SEARCH_H,
                clip_to_allocation: true,
            });
            const entry = this._makeSearchEntry('Search clipboard history...', CONTENT_W, searchQuery);
            entry.clutter_text.connect('text-changed', () => {
                this._selectedIdx = 0;
                this._reloadClipboardItems();
            });
            wrap.add_child(entry);
            this._body.add_child(wrap);
            this._clipSearchEntry = entry;
        } else {
            this._activeSearchEntry = null;
            this._activeSearchActivateFn = null;
        }

        this._reloadClipboardItems(searchQuery);
    }

    _reloadClipboardItems(explicitQuery = null) {
        if (!this._visible || this._activeTab !== 'clipboard' || !this._clipCardsBox) return;
        const query = explicitQuery !== null
            ? explicitQuery
            : (this._clipSearchEntry ? this._clipSearchEntry.get_text() : '');
        const cardsBox = this._clipCardsBox;
        const clearBtn = this._clipClearBtn;
        const gen = ++this._renderGen;
        this._daemonCall(
            'ListItems',
            new GLib.Variant('(suu)', [query || '', 100, 0]),
            '(s)',
            json => {
                if (gen !== this._renderGen || !this._visible || cardsBox !== this._clipCardsBox) return;

                let items = [];
                try {
                    items = JSON.parse(json);
                } catch (_e) { /* empty */ }

                this._items = items;
                this._cardActors = [];
                cardsBox.destroy_all_children();

                const hasUnpinned = items.some(i => !i.pinned);
                if (clearBtn) {
                    clearBtn.reactive = hasUnpinned;
                    clearBtn.opacity = hasUnpinned ? 255 : 105;
                }

                if (items.length === 0) {
                    const emptyBox = new St.BoxLayout({
                        style_class: 'winclip-empty-box',
                        vertical: true,
                        width: CONTENT_W,
                        x_align: Clutter.ActorAlign.CENTER,
                        y_align: Clutter.ActorAlign.CENTER,
                    });
                    emptyBox.add_child(this._makeSmilingClipboard(64, 72));
                    const emptyTitle = new St.Label({
                        text: 'Nothing here',
                        style_class: 'winclip-empty-title',
                        width: CONTENT_W,
                        x_align: Clutter.ActorAlign.CENTER,
                    });
                    emptyTitle.clutter_text.line_alignment = Pango.Alignment.CENTER;
                    emptyBox.add_child(emptyTitle);
                    emptyBox.add_child(this._makeWrappedDesc(
                        "You'll see your clipboard history here once you've copied something."
                    ));
                    cardsBox.add_child(emptyBox);
                    this._panel.queue_redraw();
                    return;
                }

                this._selectedIdx = Math.min(this._selectedIdx, items.length - 1);

                items.forEach((item, idx) => {
                    const card = this._buildClipboardCard(item, idx);
                    cardsBox.add_child(card);
                    this._cardActors.push(card);
                });
                this._updateCardSelection(false);
                this._panel.queue_redraw();
            }
        );
    }

    _buildClipboardCard(item, idx) {
        const card = new St.BoxLayout({
            style_class: item.kind === 'image' ? 'winclip-card winclip-card-image' : 'winclip-card',
            reactive: true,
            width: CONTENT_W,
            clip_to_allocation: true,
        });

        const contentBox = new St.BoxLayout({
            style_class: 'winclip-card-content',
            vertical: true,
            width: 278,
            y_align: Clutter.ActorAlign.START,
            clip_to_allocation: true,
        });

        if (item.kind === 'image' && (item.thumb_path || item.blob_path)) {
            const imgPath = item.thumb_path || item.blob_path;
            const w = item.image_width || 266;
            const h = item.image_height || 96;
            const scale = Math.min(266 / w, 96 / h, 1);
            const tw = Math.max(48, Math.round(w * scale));
            const th = Math.max(48, Math.round(h * scale));
            const thumb = new St.Bin({
                style_class: 'winclip-card-thumb',
                style: `width: ${tw}px; height: ${th}px; background-image: url("file://${imgPath}"); background-size: ${tw}px ${th}px;`,
                x_align: Clutter.ActorAlign.START,
            });
            contentBox.add_child(thumb);
        } else if (item.kind === 'color') {
            const row = new St.BoxLayout({ y_align: Clutter.ActorAlign.CENTER });
            const hex = (item.text_content || item.preview_text || '#0078D4').trim();
            row.add_child(new St.Widget({
                style_class: 'winclip-color-swatch',
                style: `background-color: ${hex};`,
            }));
            row.add_child(new St.Label({
                text: hex,
                style_class: 'winclip-card-text',
                y_align: Clutter.ActorAlign.CENTER,
            }));
            contentBox.add_child(row);
        } else {
            const text = (item.preview_text || '').replace(/\r/g, '');
            const lbl = new St.Label({
                text: item.kind === 'files' ? `📄 ${text}` : text,
                style_class: 'winclip-card-text',
                width: 274,
            });
            lbl.clutter_text.line_wrap = true;
            lbl.clutter_text.line_wrap_mode = Pango.WrapMode.WORD_CHAR;
            lbl.clutter_text.ellipsize = Pango.EllipsizeMode.END;
            contentBox.add_child(lbl);
        }
        card.add_child(contentBox);

        const actionsCol = new St.BoxLayout({
            style_class: 'winclip-card-actions',
            vertical: true,
            width: 32,
            y_expand: true,
        });

        const moreBtn = new St.Button({
            child: makeFluentIcon('more', 16, 16, () => this._isDarkMode()),
            style_class: 'winclip-card-action-btn',
            y_align: Clutter.ActorAlign.START,
        });

        const spacer = new St.Widget({ y_expand: true });

        const pinBtn = new St.Button({
            child: makeFluentIcon(
                item.pinned ? 'pin-filled' : 'pin-outline',
                16,
                16,
                () => this._isDarkMode()
            ),
            style_class: 'winclip-card-action-btn',
            y_align: Clutter.ActorAlign.END,
        });

        actionsCol.add_child(moreBtn);
        actionsCol.add_child(spacer);
        actionsCol.add_child(pinBtn);
        card.add_child(actionsCol);

        card.connect('enter-event', () => {
            if (!this._contextMenu) {
                this._selectedIdx = idx;
                this._updateCardSelection(false);
            }
            return Clutter.EVENT_PROPAGATE;
        });

        card.connect('button-release-event', (_actor, event) => {
            if (event.get_button() !== 1) return Clutter.EVENT_PROPAGATE;
            const [ex, ey] = event.get_coords();
            if (this._pointInActor(moreBtn, ex, ey) || this._pointInActor(pinBtn, ex, ey)) {
                return Clutter.EVENT_PROPAGATE;
            }
            const shift = Boolean(event.get_state() & Clutter.ModifierType.SHIFT_MASK);
            this._activateClipboardItem(item, shift, true);
            return Clutter.EVENT_STOP;
        });

        pinBtn.connect('clicked', () => {
            this._daemonCall('TogglePin', new GLib.Variant('(x)', [item.id]), '(b)', () => {
                if (!this._visible) return;
                this._reloadClipboardItems();
            });
        });

        moreBtn.connect('clicked', () => {
            this._openContextMenu(item, moreBtn);
        });

        return card;
    }

    _openContextMenu(item, anchorActor) {
        this._closeContextMenu();

        const menu = new St.BoxLayout({
            style_class: 'winclip-context-menu',
            vertical: true,
            reactive: true,
        });

        const addRow = (label, onClick) => {
            const btn = new St.Button({
                label,
                style_class: 'winclip-menu-row',
                x_expand: true,
                x_align: Clutter.ActorAlign.START,
            });
            btn.connect('clicked', () => {
                this._closeContextMenu();
                onClick();
            });
            menu.add_child(btn);
        };

        if (item.kind !== 'image') {
            addRow('Paste as text', () => this._activateClipboardItem(item, true, true));
        }
        addRow('Copy', () => this._activateClipboardItem(item, false, false));
        addRow(item.pinned ? 'Unpin' : 'Pin', () => {
            this._daemonCall('TogglePin', new GLib.Variant('(x)', [item.id]), '(b)', () => {
                if (!this._visible) return;
                this._reloadClipboardItems();
            });
        });
        addRow('Delete', () => {
            this._daemonCall('DeleteItem', new GLib.Variant('(x)', [item.id]), '(b)', () => {
                if (!this._visible) return;
                this._reloadClipboardItems();
            });
        });
        addRow('Settings', () => {
            this.hide();
            this._onOpenSettings();
        });

        const [ax, ay] = anchorActor.get_transformed_position();
        const mx = Math.max(8, Math.min(ax - 130, global.stage.width - 170));
        const my = Math.max(8, Math.min(ay + 28, global.stage.height - 180));
        menu.set_position(snap4(mx), snap4(my));

        this._backdrop.add_child(menu);
        this._contextMenu = menu;
    }

    _closeContextMenu() {
        if (this._contextMenu) {
            this._backdrop.remove_child(this._contextMenu);
            this._contextMenu.destroy();
            this._contextMenu = null;
        }
    }

    _renderOffState() {
        const box = new St.BoxLayout({
            style_class: 'winclip-empty-box',
            vertical: true,
            x: 0,
            y: 0,
            width: PANEL_W,
            height: BODY_H,
            x_align: Clutter.ActorAlign.CENTER,
            y_align: Clutter.ActorAlign.CENTER,
        });
        box.add_child(this._makeSmilingClipboard(72, 82));
        const offTitle = new St.Label({
            text: "Can't show history",
            style_class: 'winclip-empty-title',
            width: CONTENT_W,
            x_align: Clutter.ActorAlign.CENTER,
        });
        offTitle.clutter_text.line_alignment = Pango.Alignment.CENTER;
        box.add_child(offTitle);
        box.add_child(this._makeWrappedDesc(
            'See all your copied items in one place!\nTurn on clipboard history now.'
        ));

        const turnOnBtn = new St.Button({
            label: 'Turn on',
            style_class: 'winclip-primary-btn',
            x_align: Clutter.ActorAlign.CENTER,
        });
        turnOnBtn.connect('clicked', () => {
            this._daemonCall('SetHistoryEnabled', new GLib.Variant('(b)', [true]), '(b)', () => {
                if (!this._visible) return;
                this._settings.history_enabled = true;
                this._renderClipboardTab();
            });
        });
        box.add_child(turnOnBtn);
        this._body.add_child(box);
    }

    _makeSmilingClipboard(w, h) {
        return makeFluentIcon('smiling-clipboard', w, h, () => this._isDarkMode());
    }

    _makeWrappedDesc(text) {
        const desc = new St.Label({
            text,
            style_class: 'winclip-empty-desc',
            width: 280,
            x_align: Clutter.ActorAlign.CENTER,
        });
        desc.clutter_text.line_wrap = true;
        desc.clutter_text.line_wrap_mode = Pango.WrapMode.WORD_CHAR;
        desc.clutter_text.ellipsize = Pango.EllipsizeMode.NONE;
        desc.clutter_text.line_alignment = Pango.Alignment.CENTER;
        return desc;
    }

    _activateClipboardItem(item, plainOnly, allowAutoPaste) {
        const autoPaste = allowAutoPaste && (this._settings.auto_paste !== false);
        const targetWin = this._targetWindow;

        this._daemonCall(
            'GetOfferedMimes',
            new GLib.Variant('(xb)', [item.id, Boolean(plainOnly)]),
            '(as)',
            mimes => {
                if (this._settings.move_pasted_to_top) {
                    this._daemonCall('TouchItem', new GLib.Variant('(x)', [item.id]), '(b)', () => {});
                }
                this.hide();
                this._onPasteStored(item.id, mimes, Boolean(plainOnly), targetWin, autoPaste);
            }
        );
    }

    _activateQuickText(kind, text, label = '') {
        const autoPaste = this._settings.auto_paste !== false;
        const targetWin = this._targetWindow;
        this._daemonCall('RecordRecent', new GLib.Variant('(sss)', [kind, text, label]), null, () => {});
        // Keep picker panel open (exact Windows 11 behavior for Emoji / Kaomoji / Symbols / Recent!)
        this._onPasteText(text, targetWin, autoPaste, true);
    }

    /* ==================== RECENT TAB (40 + 336 = 376 px) ==================== */
    _renderRecentTab() {
        const gen = ++this._renderGen;
        this._body.destroy_all_children();

        const box = new St.BoxLayout({
            style_class: 'winclip-grid-box',
            vertical: true,
            width: PANEL_W,
        });
        const { container } = this._makeScrollArea(HEADER_H, BODY_H - HEADER_H, box);
        this._body.add_child(container);

        const header = new St.BoxLayout({
            style_class: 'winclip-header',
            x: 0,
            y: 0,
            width: PANEL_W,
            height: HEADER_H,
            clip_to_allocation: true,
        });
        header.add_child(new St.Label({
            text: 'Most recently used',
            style_class: 'winclip-header-title',
            x_expand: true,
            y_align: Clutter.ActorAlign.CENTER,
        }));
        this._body.add_child(header);

        this._daemonCall('ListRecent', new GLib.Variant('(su)', ['all', 40]), '(s)', json => {
            if (gen !== this._renderGen || !this._visible) return;
            let recents = [];
            try { recents = JSON.parse(json); } catch (_e) {}

            const emojis = recents.filter(r => r.kind === 'emoji').map(r => r.value);
            const emojiShow = emojis.length > 0
                ? emojis.slice(0, 16)
                : ['😀', '😂', '❤️', '👍', '🔥', '🎉', '🙏', '😊', '✨', '🚀', '😎', '🤔', '💯', '👏', '🙌', '😍'];

            box.add_child(new St.Label({ text: 'Emojis', style_class: 'winclip-section-label' }));
            this._appendButtonGrid(box, emojiShow, 8, 'winclip-emoji-btn', 38, 38, g => {
                this._activateQuickText('emoji', g, '');
            });

            const kaomojis = recents.filter(r => r.kind === 'kaomoji').map(r => r.value);
            if (kaomojis.length > 0) {
                box.add_child(new St.Label({ text: 'Kaomoji', style_class: 'winclip-section-label' }));
                this._appendButtonGrid(
                    box,
                    kaomojis.slice(0, 6),
                    3,
                    'winclip-kaomoji-btn',
                    107,
                    36,
                    k => this._activateQuickText('kaomoji', k, ''),
                    'winclip-grid-row-kaomoji',
                    true
                );
            }

            const symbols = recents.filter(r => r.kind === 'symbol').map(r => r.value);
            if (symbols.length > 0) {
                box.add_child(new St.Label({ text: 'Symbols', style_class: 'winclip-section-label' }));
                this._appendButtonGrid(box, symbols.slice(0, 16), 8, 'winclip-symbol-btn', 38, 38, s => {
                    this._activateQuickText('symbol', s, '');
                });
            }
            this._panel.queue_redraw();
        });
    }

    /* ==================== EMOJI TAB (40 + 300 + 36 = 376 px) ==================== */
    _renderEmojiTab() {
        this._renderGen += 1;
        this._body.destroy_all_children();

        // 1. Mount Scroll FIRST (y = 40..340) so opaque search (y = 0..40) & catBar (y = 340..376) paint OVER edges
        const gridBox = new St.BoxLayout({
            style_class: 'winclip-grid-box',
            vertical: true,
            width: PANEL_W,
        });
        const { container, scroll } = this._makeScrollArea(SEARCH_H, BODY_H - SEARCH_H - CAT_BAR_H, gridBox);
        this._body.add_child(container);

        // 2. Opaque Search Row (y = 0..40)
        const wrap = new St.BoxLayout({
            style_class: 'winclip-search-wrap',
            x: 0,
            y: 0,
            width: PANEL_W,
            height: SEARCH_H,
            clip_to_allocation: true,
        });
        const entry = this._makeSearchEntry('Search emojis...', 294);
        const skinBtn = new St.Button({
            label: SKIN_SWATCHES[this._settings.emoji_skin_tone || 0] || '✋',
            style_class: 'winclip-skin-btn',
            width: 34,
            height: 32,
        });
        wrap.add_child(entry);
        wrap.add_child(skinBtn);
        this._body.add_child(wrap);

        // 3. Opaque Sticky Category Bar (y = 340..376)
        const catBar = new St.BoxLayout({
            style_class: 'winclip-cat-bar',
            x: 0,
            y: BODY_H - CAT_BAR_H,
            width: PANEL_W,
            height: CAT_BAR_H,
            clip_to_allocation: true,
        });
        const catBtns = new Map();

        const load = () => {
            const gen = ++this._renderGen;
            const q = entry.get_text();
            for (const [k, b] of catBtns.entries()) {
                if (!q.trim() && k === this._emojiCat) {
                    b.add_style_class_name('winclip-cat-btn-active');
                } else {
                    b.remove_style_class_name('winclip-cat-btn-active');
                }
            }
            const tone = this._settings.emoji_skin_tone || 0;
            this._daemonCall(
                'ListEmojis',
                new GLib.Variant('(ssy)', [this._emojiCat, q, tone]),
                '(s)',
                json => {
                    if (gen !== this._renderGen || !this._visible) return;
                    let list = [];
                    try { list = JSON.parse(json); } catch (_e) {}
                    gridBox.destroy_all_children();
                    (scroll.vadjustment || scroll.get_vadjustment?.())?.set_value(0);
                    this._appendButtonGrid(
                        gridBox,
                        list.map(e => e.glyph),
                        8,
                        'winclip-emoji-btn',
                        38,
                        38,
                        (g, i) => this._activateQuickText('emoji', g, list[i]?.name || '')
                    );
                    this._panel.queue_redraw();
                }
            );
        };

        for (const c of EMOJI_CATS) {
            const b = new St.Button({
                label: c.label,
                style_class: 'winclip-cat-btn',
                width: 35,
                height: 28,
            });
            b.connect('clicked', () => {
                this._emojiCat = c.key;
                entry.set_text('');
                load();
            });
            catBar.add_child(b);
            catBtns.set(c.key, b);
        }
        this._body.add_child(catBar);

        skinBtn.connect('clicked', () => {
            const next = ((this._settings.emoji_skin_tone || 0) + 1) % SKIN_SWATCHES.length;
            this._settings.emoji_skin_tone = next;
            skinBtn.set_label(SKIN_SWATCHES[next]);
            this._daemonCall('SetEmojiSkinTone', new GLib.Variant('(y)', [next]), '(b)', () => {});
            load();
        });

        entry.clutter_text.connect('text-changed', load);
        load();
    }

    /* ==================== KAOMOJI TAB (40 + 300 + 36 = 376 px) ==================== */
    _renderKaomojiTab() {
        this._renderGen += 1;
        this._body.destroy_all_children();

        const gridBox = new St.BoxLayout({
            style_class: 'winclip-grid-box-kaomoji',
            vertical: true,
            width: PANEL_W,
        });
        const { container, scroll } = this._makeScrollArea(SEARCH_H, BODY_H - SEARCH_H - CAT_BAR_H, gridBox);
        this._body.add_child(container);

        const wrap = new St.BoxLayout({
            style_class: 'winclip-search-wrap',
            x: 0,
            y: 0,
            width: PANEL_W,
            height: SEARCH_H,
            clip_to_allocation: true,
        });
        const entry = this._makeSearchEntry('Search kaomoji...', CONTENT_W);
        wrap.add_child(entry);
        this._body.add_child(wrap);

        const catBar = new St.BoxLayout({
            style_class: 'winclip-cat-bar',
            x: 0,
            y: BODY_H - CAT_BAR_H,
            width: PANEL_W,
            height: CAT_BAR_H,
            clip_to_allocation: true,
        });
        const catBtns = new Map();

        const load = () => {
            const gen = ++this._renderGen;
            const q = entry.get_text();
            for (const [k, b] of catBtns.entries()) {
                if (!q.trim() && k === this._kaomojiCat) {
                    b.add_style_class_name('winclip-cat-btn-active');
                } else {
                    b.remove_style_class_name('winclip-cat-btn-active');
                }
            }
            this._daemonCall(
                'ListKaomoji',
                new GLib.Variant('(ss)', [this._kaomojiCat, q]),
                '(s)',
                json => {
                    if (gen !== this._renderGen || !this._visible) return;
                    let list = [];
                    try { list = JSON.parse(json); } catch (_e) {}
                    gridBox.destroy_all_children();
                    (scroll.vadjustment || scroll.get_vadjustment?.())?.set_value(0);
                    this._appendButtonGrid(
                        gridBox,
                        list.map(k => k.text),
                        3,
                        'winclip-kaomoji-btn',
                        107,
                        36,
                        txt => this._activateQuickText('kaomoji', txt, ''),
                        'winclip-grid-row-kaomoji',
                        true
                    );
                    this._panel.queue_redraw();
                }
            );
        };

        for (const c of KAOMOJI_CATS) {
            const b = new St.Button({
                label: c.label,
                style_class: 'winclip-cat-btn',
                width: 40,
                height: 28,
                clip_to_allocation: true,
            });
            b.connect('clicked', () => {
                this._kaomojiCat = c.key;
                entry.set_text('');
                load();
            });
            catBar.add_child(b);
            catBtns.set(c.key, b);
        }
        this._body.add_child(catBar);

        entry.clutter_text.connect('text-changed', load);
        load();
    }

    /* ==================== SYMBOLS TAB (40 + 300 + 36 = 376 px, 7 categories) ==================== */
    _renderSymbolsTab() {
        this._renderGen += 1;
        this._body.destroy_all_children();

        const gridBox = new St.BoxLayout({
            style_class: 'winclip-grid-box',
            vertical: true,
            width: PANEL_W,
        });
        const { container, scroll } = this._makeScrollArea(SEARCH_H, BODY_H - SEARCH_H - CAT_BAR_H, gridBox);
        this._body.add_child(container);

        const wrap = new St.BoxLayout({
            style_class: 'winclip-search-wrap',
            x: 0,
            y: 0,
            width: PANEL_W,
            height: SEARCH_H,
            clip_to_allocation: true,
        });
        const entry = this._makeSearchEntry('Search symbols...', CONTENT_W);
        wrap.add_child(entry);
        this._body.add_child(wrap);

        const catBar = new St.BoxLayout({
            style_class: 'winclip-cat-bar',
            x: 0,
            y: BODY_H - CAT_BAR_H,
            width: PANEL_W,
            height: CAT_BAR_H,
            clip_to_allocation: true,
        });
        const catBtns = new Map();

        const load = () => {
            const gen = ++this._renderGen;
            const q = entry.get_text();
            for (const [k, b] of catBtns.entries()) {
                if (!q.trim() && k === this._symbolCat) {
                    b.add_style_class_name('winclip-cat-btn-active');
                } else {
                    b.remove_style_class_name('winclip-cat-btn-active');
                }
            }
            this._daemonCall(
                'ListSymbols',
                new GLib.Variant('(ss)', [this._symbolCat, q]),
                '(s)',
                json => {
                    if (gen !== this._renderGen || !this._visible) return;
                    let list = [];
                    try { list = JSON.parse(json); } catch (_e) {}
                    gridBox.destroy_all_children();
                    (scroll.vadjustment || scroll.get_vadjustment?.())?.set_value(0);
                    this._appendButtonGrid(
                        gridBox,
                        list.map(s => s.glyph),
                        8,
                        'winclip-symbol-btn',
                        38,
                        38,
                        (g, i) => this._activateQuickText('symbol', g, list[i]?.name || '')
                    );
                    this._panel.queue_redraw();
                }
            );
        };

        for (const c of SYMBOL_CATS) {
            const b = new St.Button({
                label: c.label,
                style_class: 'winclip-cat-btn',
                width: 46,
                height: 28,
            });
            b.connect('clicked', () => {
                this._symbolCat = c.key;
                entry.set_text('');
                load();
            });
            catBar.add_child(b);
            catBtns.set(c.key, b);
        }
        this._body.add_child(catBar);

        entry.clutter_text.connect('text-changed', load);
        load();
    }

    /* ==================== GIF TAB (40 + 336 = 376 px, 2 cols × 163×96 PNG frames) ==================== */
    _renderGifTab() {
        this._renderGen += 1;
        this._body.destroy_all_children();

        const gridBox = new St.BoxLayout({
            style_class: 'winclip-grid-box-gif',
            vertical: true,
            width: PANEL_W,
        });
        const { container, scroll } = this._makeScrollArea(SEARCH_H, BODY_H - SEARCH_H, gridBox);
        this._body.add_child(container);

        const wrap = new St.BoxLayout({
            style_class: 'winclip-search-wrap',
            x: 0,
            y: 0,
            width: PANEL_W,
            height: SEARCH_H,
            clip_to_allocation: true,
        });
        const entry = this._makeSearchEntry('Search GIFs (press Enter)...', CONTENT_W);
        wrap.add_child(entry);
        this._body.add_child(wrap);

        const search = () => {
            const gen = ++this._renderGen;
            gridBox.destroy_all_children();
            (scroll.vadjustment || scroll.get_vadjustment?.())?.set_value(0);
            gridBox.add_child(new St.Label({
                text: 'Loading GIFs...',
                style_class: 'winclip-empty-desc',
                x_align: Clutter.ActorAlign.CENTER,
            }));
            this._daemonCall(
                'SearchGifs',
                new GLib.Variant('(su)', [entry.get_text(), 12]),
                '(s)',
                json => {
                    if (gen !== this._renderGen || !this._visible) return;
                    let resp = { configured: false, items: [] };
                    try { resp = JSON.parse(json); } catch (_e) {}
                    gridBox.destroy_all_children();

                    if (!resp.configured) {
                        const setupBox = new St.BoxLayout({
                            style_class: 'winclip-empty-box',
                            vertical: true,
                            width: CONTENT_W,
                            x_align: Clutter.ActorAlign.CENTER,
                        });
                        const gifTitle = new St.Label({
                            text: 'Enable GIF search',
                            style_class: 'winclip-empty-title',
                            width: CONTENT_W,
                            x_align: Clutter.ActorAlign.CENTER,
                        });
                        gifTitle.clutter_text.line_alignment = Pango.Alignment.CENTER;
                        setupBox.add_child(gifTitle);
                        setupBox.add_child(this._makeWrappedDesc(
                            'Add a free Klipy or GIPHY API key in Clipboard Settings to search and paste GIFs.'
                        ));
                        const btn = new St.Button({
                            label: 'Open Settings',
                            style_class: 'winclip-primary-btn',
                            x_align: Clutter.ActorAlign.CENTER,
                        });
                        btn.connect('clicked', () => {
                            this.hide();
                            this._onOpenSettings();
                        });
                        setupBox.add_child(btn);
                        gridBox.add_child(setupBox);
                        this._panel.queue_redraw();
                        return;
                    }

                    const gifs = resp.items || [];
                    if (gifs.length === 0) {
                        gridBox.add_child(this._makeWrappedDesc(
                            resp.error ? `Error: ${resp.error}` : 'No GIFs found.'
                        ));
                        this._panel.queue_redraw();
                        return;
                    }

                    for (let i = 0; i < gifs.length; i += 2) {
                        const row = new St.BoxLayout({
                            style_class: 'winclip-grid-row-gif',
                            width: CONTENT_W,
                        });
                        for (let j = i; j < Math.min(i + 2, gifs.length); j++) {
                            const gif = gifs[j];
                            const phLabel = new St.Label({
                                text: gif.title || 'GIF',
                                style_class: 'winclip-gif-placeholder',
                                x_align: Clutter.ActorAlign.CENTER,
                                y_align: Clutter.ActorAlign.CENTER,
                            });
                            phLabel.clutter_text.ellipsize = Pango.EllipsizeMode.END;

                            const btn = new St.Button({
                                child: phLabel,
                                style_class: 'winclip-gif-btn',
                                width: 163,
                                height: 96,
                                clip_to_allocation: true,
                            });

                            this._daemonCall(
                                'DownloadGif',
                                new GLib.Variant('(ss)', [`prev_${gif.id}`, gif.preview_url]),
                                '(s)',
                                localPath => {
                                    if (gen !== this._renderGen || !this._visible || !localPath) return;
                                    btn.set_child(null);
                                    btn.set_style(
                                        `background-image: url("file://${localPath}"); background-size: 163px 96px;`
                                    );
                                    this._panel.queue_redraw();
                                }
                            );

                            btn.connect('clicked', () => {
                                const autoPaste = this._settings.auto_paste !== false;
                                const targetWin = this._targetWindow;
                                this._daemonCall(
                                    'RecordRecent',
                                    new GLib.Variant('(sss)', ['gif', gif.full_url, gif.title || '']),
                                    null,
                                    () => {}
                                );
                                this._daemonCall(
                                    'DownloadGif',
                                    new GLib.Variant('(ss)', [gif.id, gif.full_url]),
                                    '(s)',
                                    fullPath => {
                                        // Keep GIF picker open (only Clipboard History auto-closes on click)
                                        if (this._onPasteGif) {
                                            this._onPasteGif(fullPath, gif.full_url, targetWin, autoPaste);
                                        } else {
                                            this._onPasteText(gif.full_url, targetWin, autoPaste, false);
                                        }
                                    }
                                );
                            });
                            row.add_child(btn);
                        }
                        gridBox.add_child(row);
                    }
                    this._panel.queue_redraw();
                }
            );
        };

        this._activeSearchActivateFn = search;
        search();
    }

    /* ==================== KEYBOARD NAVIGATION (ZERO FOCUS STEAL) ==================== */
    _onKeyPress(event) {
        const sym = event.get_key_symbol();
        const state = event.get_state();
        const ctrl = Boolean(state & Clutter.ModifierType.CONTROL_MASK);
        const alt = Boolean(state & Clutter.ModifierType.MOD1_MASK);
        const shift = Boolean(state & Clutter.ModifierType.SHIFT_MASK);

        if (sym === Clutter.KEY_Escape) {
            if (this._contextMenu) {
                this._closeContextMenu();
                return Clutter.EVENT_STOP;
            }
            if (this._activeTab === 'clipboard' && this._searchOpen) {
                this._searchOpen = false;
                this._renderClipboardTab('');
                return Clutter.EVENT_STOP;
            }
            if (this._activeSearchEntry && this._activeSearchEntry.get_text().length > 0) {
                this._activeSearchEntry.set_text('');
                if (this._activeSearchActivateFn) {
                    this._activeSearchActivateFn();
                }
                return Clutter.EVENT_STOP;
            }
            this.hide();
            return Clutter.EVENT_STOP;
        }

        if (ctrl && sym === Clutter.KEY_comma) {
            this.hide();
            this._onOpenSettings();
            return Clutter.EVENT_STOP;
        }

        if (ctrl && sym === Clutter.KEY_Tab) {
            const idx = TABS.findIndex(t => t.id === this._activeTab);
            const next = shift
                ? (idx + TABS.length - 1) % TABS.length
                : (idx + 1) % TABS.length;
            this._selectTab(TABS[next].id);
            return Clutter.EVENT_STOP;
        }

        if (this._activeTab === 'clipboard' && this._settings.history_enabled) {
            if (sym === Clutter.KEY_Down && this._items.length > 0) {
                this._selectedIdx = Math.min(this._selectedIdx + 1, this._items.length - 1);
                this._updateCardSelection(true);
                return Clutter.EVENT_STOP;
            }
            if (sym === Clutter.KEY_Up && this._items.length > 0) {
                this._selectedIdx = Math.max(this._selectedIdx - 1, 0);
                this._updateCardSelection(true);
                return Clutter.EVENT_STOP;
            }
            if ((sym === Clutter.KEY_Return || sym === Clutter.KEY_KP_Enter) && this._items.length > 0) {
                const item = this._items[this._selectedIdx];
                if (item) {
                    this._activateClipboardItem(item, shift, true);
                }
                return Clutter.EVENT_STOP;
            }
            if (sym === Clutter.KEY_BackSpace && this._searchOpen && this._clipSearchEntry) {
                const cur = this._clipSearchEntry.get_text();
                if (ctrl || cur.length <= 1) {
                    this._searchOpen = false;
                    this._renderClipboardTab('');
                } else {
                    const chars = Array.from(cur);
                    chars.pop();
                    this._clipSearchEntry.set_text(chars.join(''));
                }
                return Clutter.EVENT_STOP;
            }
            if (sym === Clutter.KEY_Delete && !this._searchOpen && this._items.length > 0) {
                const item = this._items[this._selectedIdx];
                if (item) {
                    this._daemonCall('DeleteItem', new GLib.Variant('(x)', [item.id]), '(b)', () => {
                        if (!this._visible) return;
                        this._reloadClipboardItems();
                    });
                }
                return Clutter.EVENT_STOP;
            }
            if (ctrl && (sym === Clutter.KEY_p || sym === Clutter.KEY_P) && this._items.length > 0) {
                const item = this._items[this._selectedIdx];
                if (item) {
                    this._daemonCall('TogglePin', new GLib.Variant('(x)', [item.id]), '(b)', () => {
                        if (!this._visible) return;
                        this._reloadClipboardItems();
                    });
                }
                return Clutter.EVENT_STOP;
            }
            if ((ctrl && (sym === Clutter.KEY_f || sym === Clutter.KEY_F))
                || (!this._searchOpen && sym === Clutter.KEY_slash)) {
                if (!this._searchOpen) {
                    this._searchOpen = true;
                    this._renderClipboardTab('');
                }
                return Clutter.EVENT_STOP;
            }
            if (!ctrl && !alt) {
                const ch = event.get_key_unicode();
                if (ch && ch.codePointAt(0) >= 32 && ch.codePointAt(0) !== 127) {
                    if (!this._searchOpen) {
                        if (ch.trim().length > 0) {
                            this._searchOpen = true;
                            this._renderClipboardTab(ch);
                        }
                    } else if (this._clipSearchEntry) {
                        this._clipSearchEntry.set_text(this._clipSearchEntry.get_text() + ch);
                    }
                    return Clutter.EVENT_STOP;
                }
            }
            return Clutter.EVENT_STOP;
        }

        // Emoji / GIF / Kaomoji / Symbols non-modal search input handling
        if (this._activeSearchEntry) {
            if (sym === Clutter.KEY_Return || sym === Clutter.KEY_KP_Enter) {
                if (this._activeSearchActivateFn) {
                    this._activeSearchActivateFn();
                }
                return Clutter.EVENT_STOP;
            }
            if (sym === Clutter.KEY_BackSpace) {
                const cur = this._activeSearchEntry.get_text();
                if (cur.length > 0) {
                    if (ctrl) {
                        this._activeSearchEntry.set_text('');
                    } else {
                        const chars = Array.from(cur);
                        chars.pop();
                        this._activeSearchEntry.set_text(chars.join(''));
                    }
                }
                return Clutter.EVENT_STOP;
            }
            if (sym === Clutter.KEY_Delete || (ctrl && (sym === Clutter.KEY_u || sym === Clutter.KEY_U))) {
                this._activeSearchEntry.set_text('');
                return Clutter.EVENT_STOP;
            }
            if (!ctrl && !alt) {
                const ch = event.get_key_unicode();
                if (ch && ch.codePointAt(0) >= 32 && ch.codePointAt(0) !== 127) {
                    this._activeSearchEntry.set_text(this._activeSearchEntry.get_text() + ch);
                    return Clutter.EVENT_STOP;
                }
            }
        }

        return Clutter.EVENT_STOP;
    }

    _updateCardSelection(scrollIntoView = false) {
        this._cardActors.forEach((card, i) => {
            if (i === this._selectedIdx) {
                card.add_style_class_name('winclip-card-selected');
            } else {
                card.remove_style_class_name('winclip-card-selected');
            }
        });
        if (scrollIntoView && this._clipScroll && this._cardActors[this._selectedIdx]) {
            const adj = this._clipScroll.vadjustment || this._clipScroll.get_vadjustment?.();
            const card = this._cardActors[this._selectedIdx];
            if (adj && card) {
                const top = card.y - 4;
                const bottom = card.y + card.height + 6;
                const cur = adj.value || 0;
                const page = adj.page_size || 336;
                if (top < cur) {
                    adj.set_value(Math.max(0, Math.round(top)));
                } else if (bottom > cur + page) {
                    adj.set_value(Math.round(Math.min(adj.upper - page, bottom - page)));
                }
            }
        }
        this._panel.queue_redraw();
    }

    _appendButtonGrid(
        container,
        labels,
        cols,
        styleClass,
        cellW,
        cellH,
        onPick,
        rowClass = 'winclip-grid-row',
        ellipsize = false
    ) {
        for (let i = 0; i < labels.length; i += cols) {
            const row = new St.BoxLayout({ style_class: rowClass, width: CONTENT_W });
            for (let j = i; j < Math.min(i + cols, labels.length); j++) {
                const val = labels[j];
                const idx = j;
                const btnProps = {
                    style_class: styleClass,
                    width: cellW,
                    height: cellH,
                    clip_to_allocation: true,
                };
                if (ellipsize) {
                    const lbl = new St.Label({
                        text: val,
                        x_align: Clutter.ActorAlign.CENTER,
                        y_align: Clutter.ActorAlign.CENTER,
                    });
                    lbl.clutter_text.ellipsize = Pango.EllipsizeMode.END;
                    btnProps.child = lbl;
                } else {
                    btnProps.label = val;
                }
                const btn = new St.Button(btnProps);
                btn.connect('clicked', () => onPick(val, idx));
                row.add_child(btn);
            }
            container.add_child(row);
        }
    }

    _pointInActor(actor, px, py) {
        const [ax, ay] = actor.get_transformed_position();
        const [aw, ah] = actor.get_transformed_size();
        return px >= ax && px <= ax + aw && py >= ay && py <= ay + ah;
    }

    _daemonCall(method, params, replySig, onSuccess) {
        Gio.DBus.session.call(
            DAEMON_BUS,
            DAEMON_PATH,
            DAEMON_IFACE,
            method,
            params,
            replySig ? new GLib.VariantType(replySig) : null,
            Gio.DBusCallFlags.NONE,
            4000,
            null,
            (conn, res) => {
                try {
                    const out = conn.call_finish(res);
                    if (onSuccess) {
                        if (replySig) {
                            const unpacked = out.deep_unpack();
                            onSuccess(unpacked.length === 1 ? unpacked[0] : unpacked);
                        } else {
                            onSuccess();
                        }
                    }
                } catch (e) {
                    console.warn(`WinClip D-Bus ${method} failed: ${e.message}`);
                }
            }
        );
    }
}
