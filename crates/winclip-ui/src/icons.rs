use crate::theme::ResolvedTheme;
use gtk::prelude::*;
use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FluentIcon {
    Close,
    TabRecent,
    TabEmoji,
    TabGif,
    TabKaomoji,
    TabSymbols,
    TabClipboard,
    MoreDots,
    PinOutline,
    PinFilled,
    PasteAsText,
    Trash,
    Copy,
    FileItem,
    SmilingClipboard,
}

pub fn make_icon(
    kind: FluentIcon,
    width: i32,
    height: i32,
    theme: Rc<RefCell<ResolvedTheme>>,
) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_size_request(width, height);
    area.connect_draw(move |widget, cr| {
        let alloc = widget.allocation();
        let w = alloc.width() as f64;
        let h = alloc.height() as f64;
        let t = theme.borrow();
        let (fr, fg, fb) = t.fg_rgb();
        let (mr, mg, mb) = t.muted_rgb();
        let (ar, ag, ab) = t.accent_rgb();

        cr.set_antialias(cairo::Antialias::Best);
        cr.set_line_cap(cairo::LineCap::Round);
        cr.set_line_join(cairo::LineJoin::Round);

        match kind {
            FluentIcon::Close => {
                cr.set_source_rgb(fr, fg, fb);
                cr.set_line_width(1.3);
                let pad = (w.min(h) - 10.0) / 2.0;
                cr.move_to(pad, pad);
                cr.line_to(w - pad, h - pad);
                cr.move_to(w - pad, pad);
                cr.line_to(pad, h - pad);
                let _ = cr.stroke();
            }
            FluentIcon::TabRecent => {
                // Rounded square with small filled heart badge at top-right (Windows 11 Home/Recent icon)
                cr.set_source_rgb(fr, fg, fb);
                cr.set_line_width(1.35);
                let cx = w / 2.0;
                let cy = h / 2.0;
                rounded_rect(cr, cx - 7.5, cy - 6.5, 14.0, 14.0, 3.0);
                let _ = cr.stroke();

                // Small solid heart on upper-right corner
                cr.save().ok();
                cr.translate(cx + 3.5, cy - 3.0);
                cr.move_to(0.0, 4.2);
                cr.curve_to(-4.5, 1.2, -4.5, -2.5, -1.8, -2.5);
                cr.curve_to(-0.5, -2.5, 0.0, -1.4, 0.0, -1.0);
                cr.curve_to(0.0, -1.4, 0.5, -2.5, 1.8, -2.5);
                cr.curve_to(4.5, -2.5, 4.5, 1.2, 0.0, 4.2);
                cr.close_path();
                let _ = cr.fill();
                cr.restore().ok();
            }
            FluentIcon::TabEmoji => {
                cr.set_source_rgb(fr, fg, fb);
                cr.set_line_width(1.35);
                let cx = w / 2.0;
                let cy = h / 2.0;
                cr.arc(cx, cy, 8.0, 0.0, 2.0 * PI);
                let _ = cr.stroke();
                // Eyes
                cr.arc(cx - 2.7, cy - 1.8, 1.15, 0.0, 2.0 * PI);
                let _ = cr.fill();
                cr.arc(cx + 2.7, cy - 1.8, 1.15, 0.0, 2.0 * PI);
                let _ = cr.fill();
                // Smile arc
                cr.arc(cx, cy + 0.3, 4.2, 0.2 * PI, 0.8 * PI);
                let _ = cr.stroke();
            }
            FluentIcon::TabGif => {
                cr.set_source_rgb(fr, fg, fb);
                cr.set_line_width(1.3);
                let cx = w / 2.0;
                let cy = h / 2.0;
                rounded_rect(cr, cx - 9.5, cy - 6.0, 19.0, 12.0, 2.6);
                let _ = cr.stroke();
                cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
                cr.set_font_size(7.8);
                if let Ok(ext) = cr.text_extents("GIF") {
                    cr.move_to(cx - ext.width() / 2.0 - ext.x_bearing(), cy + ext.height() / 2.0);
                    let _ = cr.show_text("GIF");
                }
            }
            FluentIcon::TabKaomoji => {
                cr.set_source_rgb(fr, fg, fb);
                cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
                cr.set_font_size(12.5);
                let label = ";-)";
                if let Ok(ext) = cr.text_extents(label) {
                    cr.move_to(
                        (w - ext.width()) / 2.0 - ext.x_bearing(),
                        (h + ext.height()) / 2.0 - 1.0,
                    );
                    let _ = cr.show_text(label);
                }
            }
            FluentIcon::TabSymbols => {
                // Exact Windows 11 2x2 symbol cluster: %  Ω / Δ  +
                cr.set_source_rgb(fr, fg, fb);
                cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
                cr.set_font_size(7.8);
                let cx = w / 2.0;
                let cy = h / 2.0;
                draw_centered_char(cr, "%", cx - 4.3, cy - 3.6);
                draw_centered_char(cr, "Ω", cx + 4.3, cy - 3.6);
                draw_centered_char(cr, "Δ", cx - 4.3, cy + 4.4);
                draw_centered_char(cr, "+", cx + 4.3, cy + 4.4);
            }
            FluentIcon::TabClipboard => {
                cr.set_source_rgb(fr, fg, fb);
                cr.set_line_width(1.35);
                let cx = w / 2.0;
                let cy = h / 2.0;
                // Board outline
                rounded_rect(cr, cx - 6.5, cy - 6.8, 13.0, 15.0, 2.0);
                let _ = cr.stroke();
                // Top clip tab
                rounded_rect(cr, cx - 3.0, cy - 8.5, 6.0, 3.2, 1.2);
                let _ = cr.fill();
                // 3 neat horizontal lines inside
                cr.set_line_width(1.15);
                for dy in [-1.2, 2.0, 5.0] {
                    cr.move_to(cx - 3.5, cy + dy);
                    cr.line_to(cx + 3.5, cy + dy);
                    let _ = cr.stroke();
                }
            }
            FluentIcon::MoreDots => {
                cr.set_source_rgb(mr, mg, mb);
                let cy = h / 2.0;
                let cx = w / 2.0;
                for dx in [-4.5, 0.0, 4.5] {
                    cr.arc(cx + dx, cy, 1.2, 0.0, 2.0 * PI);
                    let _ = cr.fill();
                }
            }
            FluentIcon::PinOutline => {
                draw_pushpin(cr, w / 2.0, h / 2.0, false, (mr, mg, mb));
            }
            FluentIcon::PinFilled => {
                draw_pushpin(cr, w / 2.0, h / 2.0, true, (fr, fg, fb));
            }
            FluentIcon::PasteAsText => {
                cr.set_source_rgb(fr, fg, fb);
                cr.set_line_width(1.2);
                let cx = w / 2.0;
                let cy = h / 2.0;
                rounded_rect(cr, cx - 5.5, cy - 6.5, 11.0, 13.0, 1.6);
                let _ = cr.stroke();
                cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
                cr.set_font_size(8.0);
                draw_centered_char(cr, "T", cx, cy + 0.8);
            }
            FluentIcon::Trash => {
                cr.set_source_rgb(fr, fg, fb);
                cr.set_line_width(1.2);
                let cx = w / 2.0;
                let cy = h / 2.0;
                cr.move_to(cx - 5.5, cy - 3.5);
                cr.line_to(cx + 5.5, cy - 3.5);
                cr.move_to(cx - 2.2, cy - 3.5);
                cr.line_to(cx - 2.2, cy - 5.5);
                cr.line_to(cx + 2.2, cy - 5.5);
                cr.line_to(cx + 2.2, cy - 3.5);
                let _ = cr.stroke();
                rounded_rect(cr, cx - 4.2, cy - 3.5, 8.4, 9.5, 1.2);
                let _ = cr.stroke();
                cr.move_to(cx - 1.5, cy - 1.0);
                cr.line_to(cx - 1.5, cy + 3.8);
                cr.move_to(cx + 1.5, cy - 1.0);
                cr.line_to(cx + 1.5, cy + 3.8);
                let _ = cr.stroke();
            }
            FluentIcon::Copy => {
                cr.set_source_rgb(fr, fg, fb);
                cr.set_line_width(1.2);
                let cx = w / 2.0;
                let cy = h / 2.0;
                rounded_rect(cr, cx - 5.5, cy - 3.5, 8.5, 9.5, 1.4);
                let _ = cr.stroke();
                cr.move_to(cx - 2.5, cy - 3.5);
                cr.line_to(cx - 2.5, cy - 6.0);
                cr.line_to(cx + 5.5, cy - 6.0);
                cr.line_to(cx + 5.5, cy + 3.0);
                cr.line_to(cx + 3.0, cy + 3.0);
                let _ = cr.stroke();
            }
            FluentIcon::FileItem => {
                cr.set_source_rgb(ar, ag, ab);
                cr.set_line_width(1.3);
                let cx = w / 2.0;
                let cy = h / 2.0;
                cr.move_to(cx - 5.0, cy - 6.5);
                cr.line_to(cx + 1.5, cy - 6.5);
                cr.line_to(cx + 5.0, cy - 3.0);
                cr.line_to(cx + 5.0, cy + 6.5);
                cr.line_to(cx - 5.0, cy + 6.5);
                cr.close_path();
                let _ = cr.stroke();
            }
            FluentIcon::SmilingClipboard => {
                // Exact Windows Clipboard Off-State smiling clipboard illustration (Screenshot 3!)
                cr.set_source_rgb(ar, ag, ab);
                cr.set_line_width(2.6);
                let cx = w / 2.0;
                let cy = h / 2.0 + 4.0;
                // Outer clipboard frame
                rounded_rect(cr, cx - 26.0, cy - 30.0, 52.0, 62.0, 3.0);
                let _ = cr.stroke();
                // Top clip arch + bar
                cr.move_to(cx - 15.0, cy - 30.0);
                cr.line_to(cx - 15.0, cy - 23.0);
                cr.line_to(cx + 15.0, cy - 23.0);
                cr.line_to(cx + 15.0, cy - 30.0);
                let _ = cr.stroke();
                cr.arc(cx, cy - 31.0, 7.0, PI, 2.0 * PI);
                let _ = cr.stroke();
                // Zig-zag top paper edge inside clip
                cr.set_line_width(1.8);
                let mut x = cx - 18.0;
                cr.move_to(x, cy - 17.0);
                let mut up = true;
                while x < cx + 18.0 {
                    x += 4.5;
                    let y = if up { cy - 12.5 } else { cy - 17.0 };
                    cr.line_to(x.min(cx + 18.0), y);
                    up = !up;
                }
                let _ = cr.stroke();
                // Cute eyes
                cr.arc(cx - 10.0, cy + 1.0, 2.6, 0.0, 2.0 * PI);
                let _ = cr.fill();
                cr.arc(cx + 10.0, cy + 1.0, 2.6, 0.0, 2.0 * PI);
                let _ = cr.fill();
                // Cute smile
                cr.set_line_width(2.4);
                cr.arc(cx, cy + 5.0, 12.0, 0.22 * PI, 0.78 * PI);
                let _ = cr.stroke();
            }
        }

        glib::Propagation::Proceed
    });
    area
}

fn draw_pushpin(cr: &cairo::Context, cx: f64, cy: f64, filled: bool, rgb: (f64, f64, f64)) {
    cr.save().ok();
    cr.translate(cx, cy);
    cr.rotate(PI / 4.0); // 45-degree classic Windows 11 pushpin tilt
    cr.set_source_rgb(rgb.0, rgb.1, rgb.2);
    cr.set_line_width(1.25);

    // Pin head + body silhouette
    cr.move_to(-3.5, -5.8);
    cr.line_to(3.5, -5.8);
    cr.line_to(2.6, -1.2);
    cr.line_to(4.4, 1.4);
    cr.line_to(-4.4, 1.4);
    cr.line_to(-2.6, -1.2);
    cr.close_path();

    if filled {
        let _ = cr.fill_preserve();
    }
    let _ = cr.stroke();

    // Needle stem
    cr.set_line_width(1.4);
    cr.move_to(0.0, 1.4);
    cr.line_to(0.0, 6.4);
    let _ = cr.stroke();
    cr.restore().ok();
}

fn draw_centered_char(cr: &cairo::Context, ch: &str, cx: f64, cy: f64) {
    if let Ok(ext) = cr.text_extents(ch) {
        cr.move_to(
            cx - ext.width() / 2.0 - ext.x_bearing(),
            cy + ext.height() / 2.0,
        );
        let _ = cr.show_text(ch);
    }
}

fn rounded_rect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 3.0 * PI / 2.0);
    cr.close_path();
}
