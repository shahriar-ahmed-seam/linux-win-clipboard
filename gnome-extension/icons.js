import Cairo from 'gi://cairo';
import Clutter from 'gi://Clutter';
import St from 'gi://St';

function roundedRect(cr, x, y, w, h, r) {
    cr.newSubPath();
    cr.arc(x + w - r, y + r, r, -Math.PI / 2, 0);
    cr.arc(x + w - r, y + h - r, r, 0, Math.PI / 2);
    cr.arc(x + r, y + h - r, r, Math.PI / 2, Math.PI);
    cr.arc(x + r, y + r, r, Math.PI, 1.5 * Math.PI);
    cr.closePath();
}

/**
 * Pixel-sharp pure-vector Cairo monochrome Windows 11 Fluent icons for GNOME Shell St.Widget.
 * 100% font-independent so every tab icon renders identically and crisply on every Linux distro.
 */
export function drawFluentIcon(cr, kind, w, h, dark) {
    const fg = dark ? [0.94, 0.94, 0.95] : [0.13, 0.13, 0.14];
    const muted = dark ? [0.72, 0.72, 0.75] : [0.38, 0.39, 0.42];
    const accent = dark ? [0.38, 0.80, 1.0] : [0.0, 0.40, 0.75];

    cr.setLineCap(Cairo.LineCap.ROUND);
    cr.setLineJoin(Cairo.LineJoin.ROUND);

    const cx = w / 2;
    const cy = h / 2;

    if (kind === 'close') {
        cr.setSourceRGB(...fg);
        cr.setLineWidth(1.3);
        const r = 4.6;
        cr.moveTo(cx - r, cy - r);
        cr.lineTo(cx + r, cy + r);
        cr.moveTo(cx + r, cy - r);
        cr.lineTo(cx - r, cy + r);
        cr.stroke();
    } else if (kind === 'recent') {
        cr.setSourceRGB(...fg);
        cr.setLineWidth(1.35);
        roundedRect(cr, cx - 7.5, cy - 6.5, 14, 14, 3);
        cr.stroke();
        cr.save();
        cr.translate(cx + 3.5, cy - 3.0);
        cr.moveTo(0, 4.2);
        cr.curveTo(-4.5, 1.2, -4.5, -2.5, -1.8, -2.5);
        cr.curveTo(-0.5, -2.5, 0, -1.4, 0, -1.0);
        cr.curveTo(0, -1.4, 0.5, -2.5, 1.8, -2.5);
        cr.curveTo(4.5, -2.5, 4.5, 1.2, 0, 4.2);
        cr.closePath();
        cr.fill();
        cr.restore();
    } else if (kind === 'emoji') {
        cr.setSourceRGB(...fg);
        cr.setLineWidth(1.35);
        cr.arc(cx, cy, 7.8, 0, 2 * Math.PI);
        cr.stroke();
        cr.arc(cx - 2.6, cy - 1.8, 1.15, 0, 2 * Math.PI);
        cr.fill();
        cr.arc(cx + 2.6, cy - 1.8, 1.15, 0, 2 * Math.PI);
        cr.fill();
        cr.arc(cx, cy + 0.3, 4.1, 0.2 * Math.PI, 0.8 * Math.PI);
        cr.stroke();
    } else if (kind === 'gif') {
        // Windows 11 rounded GIF badge + crisp pure-vector G, I, F glyphs
        cr.setSourceRGB(...fg);
        cr.setLineWidth(1.25);
        roundedRect(cr, cx - 9.2, cy - 5.8, 18.4, 11.6, 2.5);
        cr.stroke();

        cr.setLineWidth(1.15);
        // Letter 'G' (left)
        cr.newSubPath();
        cr.moveTo(cx - 2.4, cy - 1.7);
        cr.curveTo(cx - 3.0, cy - 2.9, cx - 6.0, cy - 2.9, cx - 6.0, cy);
        cr.curveTo(cx - 6.0, cy + 2.9, cx - 3.0, cy + 2.9, cx - 2.3, cy + 1.8);
        cr.lineTo(cx - 2.3, cy + 0.2);
        cr.lineTo(cx - 4.1, cy + 0.2);
        cr.stroke();

        // Letter 'I' (center)
        cr.moveTo(cx + 0.4, cy - 2.4);
        cr.lineTo(cx + 0.4, cy + 2.4);
        cr.stroke();

        // Letter 'F' (right)
        cr.moveTo(cx + 2.9, cy + 2.4);
        cr.lineTo(cx + 2.9, cy - 2.4);
        cr.lineTo(cx + 6.1, cy - 2.4);
        cr.moveTo(cx + 2.9, cy - 0.1);
        cr.lineTo(cx + 5.4, cy - 0.1);
        cr.stroke();
    } else if (kind === 'kaomoji') {
        // Windows 11 ;-) kaomoji glyph (pure vector)
        cr.setSourceRGB(...fg);
        // Semicolon upper dot
        cr.arc(cx - 5.4, cy - 2.5, 1.1, 0, 2 * Math.PI);
        cr.fill();
        // Semicolon lower dot + comma tail
        cr.arc(cx - 5.4, cy + 1.5, 1.1, 0, 2 * Math.PI);
        cr.fill();
        cr.setLineWidth(1.15);
        cr.moveTo(cx - 4.7, cy + 1.9);
        cr.curveTo(cx - 4.8, cy + 3.2, cx - 5.5, cy + 4.1, cx - 6.5, cy + 4.5);
        cr.stroke();

        // Middle dash '-'
        cr.setLineWidth(1.35);
        cr.moveTo(cx - 1.9, cy + 0.4);
        cr.lineTo(cx + 1.4, cy + 0.4);
        cr.stroke();

        // Right smile parenthesis ')'
        cr.setLineWidth(1.35);
        cr.moveTo(cx + 3.6, cy - 5.2);
        cr.curveTo(cx + 6.6, cy - 2.1, cx + 6.6, cy + 2.1, cx + 3.6, cy + 5.2);
        cr.stroke();
    } else if (kind === 'symbols') {
        // Windows 11 2x2 symbols icon: %  Ω  /  Δ  +  (pure vector)
        cr.setSourceRGB(...fg);

        // Top-left: '%'
        cr.setLineWidth(1.1);
        cr.moveTo(cx - 6.6, cy - 1.4);
        cr.lineTo(cx - 2.4, cy - 6.4);
        cr.stroke();
        cr.setLineWidth(1.0);
        cr.arc(cx - 6.0, cy - 5.4, 1.1, 0, 2 * Math.PI);
        cr.stroke();
        cr.arc(cx - 3.0, cy - 2.4, 1.1, 0, 2 * Math.PI);
        cr.stroke();

        // Top-right: 'Ω'
        cr.setLineWidth(1.15);
        cr.newSubPath();
        cr.moveTo(cx + 2.0, cy - 1.5);
        cr.lineTo(cx + 3.1, cy - 1.5);
        cr.arc(cx + 4.6, cy - 4.1, 2.35, 0.72 * Math.PI, 2.28 * Math.PI);
        cr.lineTo(cx + 6.1, cy - 1.5);
        cr.lineTo(cx + 7.2, cy - 1.5);
        cr.stroke();

        // Bottom-left: 'Δ'
        cr.setLineWidth(1.15);
        cr.moveTo(cx - 4.5, cy + 1.5);
        cr.lineTo(cx - 2.0, cy + 6.3);
        cr.lineTo(cx - 7.0, cy + 6.3);
        cr.closePath();
        cr.stroke();

        // Bottom-right: '+'
        cr.setLineWidth(1.25);
        cr.moveTo(cx + 2.2, cy + 4.0);
        cr.lineTo(cx + 7.0, cy + 4.0);
        cr.moveTo(cx + 4.6, cy + 1.6);
        cr.lineTo(cx + 4.6, cy + 6.4);
        cr.stroke();
    } else if (kind === 'clipboard') {
        cr.setSourceRGB(...fg);
        cr.setLineWidth(1.35);
        roundedRect(cr, cx - 6.5, cy - 6.4, 13, 14.4, 2);
        cr.stroke();
        roundedRect(cr, cx - 3, cy - 8.1, 6, 3.1, 1.2);
        cr.fill();
        cr.setLineWidth(1.15);
        for (const dy of [-1.0, 2.0, 4.9]) {
            cr.moveTo(cx - 3.5, cy + dy);
            cr.lineTo(cx + 3.5, cy + dy);
            cr.stroke();
        }
    } else if (kind === 'more') {
        cr.setSourceRGB(...muted);
        for (const dx of [-4.5, 0, 4.5]) {
            cr.arc(cx + dx, cy, 1.25, 0, 2 * Math.PI);
            cr.fill();
        }
    } else if (kind === 'pin-outline' || kind === 'pin-filled') {
        const filled = kind === 'pin-filled';
        cr.save();
        cr.translate(cx, cy);
        cr.rotate(Math.PI / 4);
        cr.setSourceRGB(...(filled ? fg : muted));
        cr.setLineWidth(1.25);
        cr.moveTo(-3.5, -5.8);
        cr.lineTo(3.5, -5.8);
        cr.lineTo(2.6, -1.2);
        cr.lineTo(4.4, 1.4);
        cr.lineTo(-4.4, 1.4);
        cr.lineTo(-2.6, -1.2);
        cr.closePath();
        if (filled) {
            cr.fillPreserve();
        }
        cr.stroke();
        cr.setLineWidth(1.4);
        cr.moveTo(0, 1.4);
        cr.lineTo(0, 6.4);
        cr.stroke();
        cr.restore();
    } else if (kind === 'smiling-clipboard') {
        cr.setSourceRGB(...accent);
        cr.setLineWidth(2.6);
        const y0 = cy + 4;
        roundedRect(cr, cx - 25, y0 - 29, 50, 60, 3);
        cr.stroke();
        cr.moveTo(cx - 14, y0 - 29);
        cr.lineTo(cx - 14, y0 - 22);
        cr.lineTo(cx + 14, y0 - 22);
        cr.lineTo(cx + 14, y0 - 29);
        cr.stroke();
        cr.arc(cx, y0 - 30, 6.8, Math.PI, 2 * Math.PI);
        cr.stroke();
        cr.setLineWidth(1.8);
        let x = cx - 17;
        cr.moveTo(x, y0 - 16);
        let up = true;
        while (x < cx + 17) {
            x += 4.3;
            cr.lineTo(Math.min(x, cx + 17), up ? y0 - 11.5 : y0 - 16);
            up = !up;
        }
        cr.stroke();
        cr.arc(cx - 9.5, y0 + 1, 2.5, 0, 2 * Math.PI);
        cr.fill();
        cr.arc(cx + 9.5, y0 + 1, 2.5, 0, 2 * Math.PI);
        cr.fill();
        cr.setLineWidth(2.4);
        cr.arc(cx, y0 + 5, 11.5, 0.22 * Math.PI, 0.78 * Math.PI);
        cr.stroke();
    }
}

export function makeFluentIcon(kind, width, height, isDarkFn) {
    const area = new St.DrawingArea({
        width,
        height,
        x_align: Clutter.ActorAlign.CENTER,
        y_align: Clutter.ActorAlign.CENTER,
    });

    area.connect('repaint', a => {
        const cr = a.get_context();
        const [w, h] = a.get_surface_size();
        drawFluentIcon(cr, kind, w, h, isDarkFn());
        cr.$dispose();
    });

    return area;
}
