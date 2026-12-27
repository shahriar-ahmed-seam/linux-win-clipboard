use crate::clipboard_io;
use crate::daemon_client::{runtime, DaemonClient};
use gtk::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use winclip_core::gif::{download_cached_gif, fetch_gifs, resolve_gif_key, GifResult};
use winclip_core::RecentKind;

pub struct GifView {
    pub root: gtk::Box,
    pub search_entry: gtk::Entry,
    stack: gtk::Stack,
    flow: gtk::FlowBox,
    status_label: gtk::Label,
    search_gen: Rc<Cell<u64>>,
    daemon: DaemonClient,
    on_hide_and_paste: Rc<dyn Fn()>,
    on_open_settings: Rc<dyn Fn()>,
}

impl GifView {
    pub fn new(
        daemon: DaemonClient,
        on_hide_and_paste: Rc<dyn Fn()>,
        on_open_settings: Rc<dyn Fn()>,
    ) -> Rc<Self> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.set_vexpand(true);
        root.set_hexpand(true);

        let top_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        top_row.style_context().add_class("win11-search-box");
        let search_entry = gtk::Entry::new();
        search_entry.style_context().add_class("win11-search-entry");
        search_entry.set_placeholder_text(Some("Search GIFs..."));
        search_entry.set_hexpand(true);
        top_row.pack_start(&search_entry, true, true, 0);
        root.pack_start(&top_row, false, false, 4);

        let stack = gtk::Stack::new();
        stack.set_vexpand(true);
        stack.set_hexpand(true);

        // Page 1: GIF results grid
        let scrolled = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scrolled.set_overlay_scrolling(true);
        scrolled.set_vexpand(true);

        let flow = gtk::FlowBox::new();
        flow.set_selection_mode(gtk::SelectionMode::None);
        flow.set_max_children_per_line(2);
        flow.set_min_children_per_line(2);
        flow.set_homogeneous(true);
        flow.set_row_spacing(8);
        flow.set_column_spacing(8);
        flow.set_margin_start(12);
        flow.set_margin_end(12);
        flow.set_margin_bottom(12);
        scrolled.add(&flow);
        stack.add_named(&scrolled, "grid");

        // Page 2: Status / Loading
        let status_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        status_box.set_valign(gtk::Align::Center);
        status_box.set_halign(gtk::Align::Center);
        let status_label = gtk::Label::new(Some("Loading GIFs..."));
        status_label.style_context().add_class("win11-empty-desc");
        status_label.set_line_wrap(true);
        status_label.set_justify(gtk::Justification::Center);
        status_box.pack_start(&status_label, false, false, 0);
        stack.add_named(&status_box, "status");

        // Page 3: Configure free Klipy / GIPHY key
        let setup_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
        setup_box.set_valign(gtk::Align::Center);
        setup_box.set_halign(gtk::Align::Center);
        setup_box.set_margin_start(28);
        setup_box.set_margin_end(28);

        let setup_title = gtk::Label::new(Some("Enable GIF search"));
        setup_title.style_context().add_class("win11-empty-title");

        let setup_desc = gtk::Label::new(Some(
            "Add a free Klipy or GIPHY API key in Settings to browse and paste trending or searched GIFs.",
        ));
        setup_desc.style_context().add_class("win11-empty-desc");
        setup_desc.set_line_wrap(true);
        setup_desc.set_justify(gtk::Justification::Center);

        let cfg_btn = gtk::Button::with_label("Open Settings");
        cfg_btn.style_context().add_class("win11-primary-btn");
        cfg_btn.set_halign(gtk::Align::Center);

        setup_box.pack_start(&setup_title, false, false, 0);
        setup_box.pack_start(&setup_desc, false, false, 0);
        setup_box.pack_start(&cfg_btn, false, false, 4);
        stack.add_named(&setup_box, "setup");

        root.pack_start(&stack, true, true, 0);

        let view = Rc::new(Self {
            root,
            search_entry,
            stack,
            flow,
            status_label,
            search_gen: Rc::new(Cell::new(0)),
            daemon,
            on_hide_and_paste,
            on_open_settings,
        });

        {
            let v = Rc::downgrade(&view);
            cfg_btn.connect_clicked(move |_| {
                if let Some(v) = v.upgrade() {
                    (v.on_open_settings)();
                }
            });
        }

        {
            let v = Rc::downgrade(&view);
            view.search_entry.connect_activate(move |_| {
                if let Some(v) = v.upgrade() {
                    v.refresh();
                }
            });
        }

        view
    }

    pub fn refresh(self: &Rc<Self>) {
        let settings = self.daemon.get_settings();
        let Some((provider, key)) = resolve_gif_key(&settings) else {
            self.stack.set_visible_child_name("setup");
            self.root.show_all();
            return;
        };

        let gen = self.search_gen.get().wrapping_add(1);
        self.search_gen.set(gen);

        let query = self.search_entry.text().to_string();
        self.status_label.set_text("Searching GIFs...");
        self.stack.set_visible_child_name("status");
        self.root.show_all();

        let (tx, rx) = async_channel::bounded::<Result<Vec<GifResult>, String>>(1);

        runtime().spawn(async move {
            let res = fetch_gifs(provider, &key, &query, 16)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });

        let v_weak = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let Ok(result) = rx.recv().await else { return };
            let Some(v) = v_weak.upgrade() else { return };
            if v.search_gen.get() != gen {
                return;
            }
            match result {
                Ok(gifs) if !gifs.is_empty() => {
                    v.populate_gifs(gifs);
                    v.stack.set_visible_child_name("grid");
                }
                Ok(_) => {
                    v.status_label.set_text("No GIFs found.");
                    v.stack.set_visible_child_name("status");
                }
                Err(e) => {
                    v.status_label
                        .set_text(&format!("Could not fetch GIFs:\n{e}"));
                    v.stack.set_visible_child_name("status");
                }
            }
            v.root.show_all();
        });
    }

    fn populate_gifs(self: &Rc<Self>, gifs: Vec<GifResult>) {
        for child in self.flow.children() {
            self.flow.remove(&child);
        }

        for gif in gifs {
            let btn = gtk::Button::new();
            btn.style_context().add_class("win11-kaomoji-btn");
            btn.set_size_request(164, 96);
            btn.set_tooltip_text(Some(&gif.title));

            let img = gtk::Image::new();
            let placeholder = gtk::Label::new(Some(if gif.title.is_empty() {
                "GIF"
            } else {
                &gif.title
            }));
            placeholder.set_ellipsize(pango::EllipsizeMode::End);
            placeholder.set_max_width_chars(16);

            let box_inner = gtk::Box::new(gtk::Orientation::Vertical, 2);
            box_inner.set_valign(gtk::Align::Center);
            box_inner.pack_start(&img, true, true, 0);
            box_inner.pack_start(&placeholder, false, false, 0);
            btn.add(&box_inner);

            // Async download thumbnail preview
            let (tx, rx) = async_channel::bounded::<std::path::PathBuf>(1);
            let gid = format!("prev_{}", gif.id);
            let purl = gif.preview_url.clone();
            runtime().spawn(async move {
                if let Ok(path) = download_cached_gif(&gid, &purl).await {
                    let _ = tx.send(path).await;
                }
            });

            let img_weak = img.downgrade();
            let ph_weak = placeholder.downgrade();
            glib::MainContext::default().spawn_local(async move {
                let Ok(path) = rx.recv().await else { return };
                if let Some(img) = img_weak.upgrade() {
                    if let Ok(anim) = gdk_pixbuf::PixbufAnimation::from_file(&path) {
                        if let Some(static_pb) = anim.static_image() {
                            if let Some(scaled) =
                                static_pb.scale_simple(144, 86, gdk_pixbuf::InterpType::Bilinear)
                            {
                                img.set_from_pixbuf(Some(&scaled));
                                if let Some(ph) = ph_weak.upgrade() {
                                    ph.hide();
                                }
                            }
                        }
                    }
                }
            });

            // Click -> download full GIF, put on clipboard, hide & auto-paste!
            let d = self.daemon.clone();
            let cb = self.on_hide_and_paste.clone();
            let full_id = gif.id.clone();
            let full_url = gif.full_url.clone();
            let title = gif.title.clone();
            btn.connect_clicked(move |_| {
                let (tx2, rx2) = async_channel::bounded::<Option<std::path::PathBuf>>(1);
                let id_c = full_id.clone();
                let url_c = full_url.clone();
                runtime().spawn(async move {
                    let res = download_cached_gif(&id_c, &url_c).await.ok();
                    let _ = tx2.send(res).await;
                });
                let d2 = d.clone();
                let cb2 = cb.clone();
                let url2 = full_url.clone();
                let title2 = title.clone();
                glib::MainContext::default().spawn_local(async move {
                    let Ok(path_opt) = rx2.recv().await else { return };
                    let settings = d2.get_settings();
                    d2.record_recent(RecentKind::Gif, &url2, &title2);
                    if let Some(path) = path_opt {
                        clipboard_io::write_gif_to_clipboard(&path, &url2, &d2);
                    } else {
                        clipboard_io::write_plain_text(&url2, &d2);
                    }
                    cb2();
                    if settings.auto_paste {
                        d2.trigger_paste_async();
                    }
                });
            });

            self.flow.add(&btn);
        }
    }
}
