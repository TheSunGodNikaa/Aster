//! ASTER invoice viewer: a floating page over the workspace with its own
//! controls, continuous multi-page scrolling and an instant print panel.
//!
//! Shortcuts: Esc close · Ctrl+P print · Ctrl+wheel or +/- zoom ·
//! 0 fit page · W fit width · PgUp/PgDn change page · double-click zoom.

use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
};

use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, CursorIcon, FontId, Id, Key, Modifiers, Pos2,
    Rect, Response, ScrollArea, Sense, Shape, Stroke, StrokeKind, TextureHandle, TextureOptions,
    Ui, UiBuilder, Vec2, containers::scroll_area::ScrollBarVisibility, epaint::Shadow,
};

use self::printing::Paper;

// ───────────────────────── Theme ─────────────────────────
const INK: Color32 = Color32::from_rgb(22, 22, 24);
const BAR: Color32 = Color32::from_rgb(29, 28, 35);
const STAGE_BG: Color32 = Color32::from_rgb(58, 57, 64);
const ON_BAR: Color32 = Color32::from_rgb(244, 243, 248);
const ON_BAR_DIM: Color32 = Color32::from_rgb(160, 156, 172);
const ACCENT: Color32 = Color32::from_rgb(116, 82, 176);
const ACCENT_HOVER: Color32 = Color32::from_rgb(134, 98, 196);
const GREEN: Color32 = Color32::from_rgb(78, 190, 130);
const RED: Color32 = Color32::from_rgb(236, 112, 112);
const TEXT: Color32 = Color32::from_rgb(28, 25, 38);
const MUTED: Color32 = Color32::from_rgb(92, 86, 108);
const LINE: Color32 = Color32::from_rgb(219, 214, 229);
const SOFT: Color32 = Color32::from_rgb(241, 238, 248);

// ───────────────────────── Metrics ─────────────────────────
const TOP_SPACE: f32 = 84.0;
const BOTTOM_SPACE: f32 = 92.0;
const SIDE_SPACE: f32 = 24.0;
const RAIL_SPACE: f32 = 112.0;
const PAGE_GAP: f32 = 14.0;
const BORDER_W: f32 = 3.0;
const MIN_ZOOM: f32 = 0.25;
const MAX_ZOOM: f32 = 5.0;
const ZOOM_STEP: f32 = 1.2;
/// Pages are never rendered larger than this on either side (safe GPU texture limit).
const MAX_TEXTURE_SIDE: f32 = 8192.0;
/// A4 landscape in PDF points, used until the real page size is known.
const A4_LANDSCAPE: Vec2 = Vec2::new(842.0, 595.0);

// ───────────────────────── State ─────────────────────────
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum FitMode {
    #[default]
    Page,
    Width,
    Custom,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum PageRange {
    #[default]
    All,
    Current,
    Custom,
}

struct RenderRequest {
    index: usize,
    thumbnail: bool,
    scale: f32,
}

enum RenderEvent {
    Sizes(Vec<Vec2>),
    Page {
        index: usize,
        thumbnail: bool,
        image: ColorImage,
    },
    Failed(String),
}

struct Page {
    /// Size in PDF points.
    size: Vec2,
    texture: Option<TextureHandle>,
    /// Highest render scale already requested (0 = none).
    asked: f32,
    thumbnail: Option<TextureHandle>,
    thumbnail_asked: bool,
}

struct Document {
    requests: Sender<RenderRequest>,
    events: Receiver<RenderEvent>,
    pages: Vec<Page>,
}

/// The document point that must stay under the pointer while zooming.
#[derive(Clone, Copy)]
struct Anchor {
    page: usize,
    uv: Vec2,
    screen: Pos2,
}

/// Geometry of the previous frame, used to anchor zooming.
struct Snapshot {
    stage: Rect,
    pages: Vec<Rect>,
}

struct Toast {
    text: String,
    success: bool,
    since: Option<f64>,
}

enum PrintEvent {
    Progress(usize, usize),
    Done(Result<(), String>),
}

/// Printer choices are remembered while the app is running.
#[derive(Default)]
struct PrintSetup {
    printers: Vec<String>,
    printers_error: Option<String>,
    printer: String,
    paper: Paper,
    portrait: bool,
    monochrome: bool,
    copies: u32,
    range: PageRange,
    custom_range: String,
    preview: usize,
}

#[derive(Default)]
pub(crate) struct PdfViewer {
    open: bool,
    pdf_path: Option<PathBuf>,
    xlsx_path: Option<PathBuf>,
    title: String,
    document: Option<Document>,
    error: Option<String>,
    opened_at: Option<f64>,

    fit_mode: FitMode,
    zoom: f32,
    scale: f32,
    scale_changed_at: f64,
    offset: Vec2,
    current_page: usize,
    jump_to: Option<usize>,
    anchor: Option<Anchor>,
    snapshot: Option<Snapshot>,
    rail_page: usize,

    print_panel: bool,
    setup: PrintSetup,
    printer_list: Option<Receiver<Result<Vec<String>, String>>>,
    print_events: Option<Receiver<PrintEvent>>,
    print_progress: Option<(usize, usize)>,
    toast: Option<Toast>,
}

// ───────────────────────── Lifecycle ─────────────────────────
impl PdfViewer {
    pub(crate) fn open(
        &mut self,
        ctx: &egui::Context,
        pdf_path: PathBuf,
        xlsx_path: PathBuf,
        title: String,
    ) {
        self.open = true;
        self.title = title;
        self.document = None;
        self.error = None;
        self.opened_at = None;
        self.fit_mode = FitMode::Page;
        self.zoom = 1.0;
        self.scale = 1.0;
        self.offset = Vec2::ZERO;
        self.current_page = 0;
        self.jump_to = Some(0);
        self.anchor = None;
        self.snapshot = None;
        self.rail_page = usize::MAX;
        self.print_panel = false;
        self.toast = None;
        self.setup.copies = 1;
        self.setup.range = PageRange::All;
        self.setup.custom_range.clear();

        if pdf_path.is_file() {
            self.document = Some(spawn_renderer(ctx.clone(), pdf_path.clone()));
        } else {
            self.error = Some(format!(
                "The PDF for this invoice has not been generated yet.\nExpected file: {}",
                pdf_path.display()
            ));
        }
        self.pdf_path = Some(pdf_path);
        self.xlsx_path = Some(xlsx_path);

        // Look printers up now so the print panel opens instantly.
        let (sender, receiver) = mpsc::channel();
        self.printer_list = Some(receiver);
        let repaint = ctx.clone();
        thread::spawn(move || {
            let _ = sender.send(printing::list_printers());
            repaint.request_repaint();
        });
        ctx.request_repaint();
    }

    pub(crate) fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        self.poll(ctx);
        self.handle_keys(ctx);
        if !self.open {
            self.document = None; // stops the render thread and frees textures
            return;
        }

        let screen = ctx.content_rect();
        egui::Modal::new(Id::new("aster_pdf_viewer"))
            .backdrop_color(Color32::from_black_alpha(125))
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.draw(ui, screen));

        if !self.open {
            self.document = None;
            ctx.request_repaint();
        }
    }

    fn draw(&mut self, ui: &mut Ui, screen: Rect) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let opened_at = *self.opened_at.get_or_insert(now);
        let fade = ((now - opened_at) / 0.18).clamp(0.0, 1.0) as f32;
        if fade < 1.0 {
            ctx.request_repaint();
        }

        let (area, _) = ui.allocate_exact_size(screen.size(), Sense::hover());
        // Clicking the dimmed workspace closes the viewer.
        let outside = ui.interact(area, Id::new("aster_pdf_outside"), Sense::click());
        ui.set_opacity(fade);

        if self.print_panel {
            self.draw_print_panel(ui, screen);
        } else {
            let stage = self.draw_stage(ui, screen, now);
            self.draw_header(ui, screen);
            self.draw_rail(ui, screen);
            self.draw_bottom_bar(ui, screen);
            if self.page_count() > 0 {
                self.draw_page_tools(ui, stage);
            }
            let in_margin = outside.interact_pointer_pos().is_some_and(|pointer| {
                !stage.expand(24.0).contains(pointer)
                    && pointer.x > screen.left() + rail_width(self.page_count(), screen)
                    && pointer.y > screen.top() + TOP_SPACE
                    && pointer.y < screen.bottom() - BOTTOM_SPACE
            });
            if outside.clicked() && in_margin {
                self.open = false;
            }
        }
        self.draw_toast(ui, screen, now);
    }

    fn page_count(&self) -> usize {
        self.document.as_ref().map_or(0, |d| d.pages.len())
    }

    // ───────────── Background results ─────────────
    fn poll(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        let mut stopped = false;
        if let Some(document) = self.document.as_ref() {
            loop {
                match document.events.try_recv() {
                    Ok(event) => events.push(event),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        stopped = true;
                        break;
                    }
                }
            }
        }
        for event in events {
            let Some(document) = self.document.as_mut() else {
                break;
            };
            match event {
                RenderEvent::Sizes(sizes) => {
                    document.pages = sizes
                        .into_iter()
                        .map(|size| Page {
                            size,
                            texture: None,
                            asked: 0.0,
                            thumbnail: None,
                            thumbnail_asked: false,
                        })
                        .collect();
                }
                RenderEvent::Page {
                    index,
                    thumbnail,
                    image,
                } => {
                    if let Some(page) = document.pages.get_mut(index) {
                        let kind = if thumbnail { "thumb" } else { "page" };
                        let texture = ctx.load_texture(
                            format!("aster_pdf_{kind}_{index}"),
                            image,
                            TextureOptions::LINEAR,
                        );
                        if thumbnail {
                            page.thumbnail = Some(texture);
                        } else {
                            page.texture = Some(texture);
                        }
                    }
                }
                RenderEvent::Failed(error) => self.error = Some(error),
            }
        }
        if stopped && self.error.is_none() {
            self.error = Some("The PDF rendering worker stopped unexpectedly.".to_owned());
        }

        if let Some(result) = self.printer_list.as_ref().and_then(|r| r.try_recv().ok()) {
            self.printer_list = None;
            match result {
                Ok(printers) => {
                    if !printers.contains(&self.setup.printer) {
                        self.setup.printer = printers.first().cloned().unwrap_or_default();
                    }
                    self.setup.printers_error = printers
                        .is_empty()
                        .then(|| "No printers are installed.".to_owned());
                    self.setup.printers = printers;
                }
                Err(error) => self.setup.printers_error = Some(error),
            }
        }

        let mut finished = None;
        if let Some(receiver) = self.print_events.as_ref() {
            loop {
                match receiver.try_recv() {
                    Ok(PrintEvent::Progress(done, total)) => {
                        self.print_progress = Some((done, total));
                    }
                    Ok(PrintEvent::Done(result)) => {
                        finished = Some(result);
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        finished = Some(Err("The print worker stopped unexpectedly.".to_owned()));
                        break;
                    }
                }
            }
        }
        if let Some(result) = finished {
            self.print_events = None;
            self.print_progress = None;
            let (text, success) = match result {
                Ok(()) => (format!("Sent to {}", self.setup.printer), true),
                Err(error) if error == printing::CANCELLED => {
                    ("Printing was cancelled.".to_owned(), false)
                }
                Err(error) => (error, false),
            };
            self.notify(text, success);
        }
    }

    fn notify(&mut self, text: String, success: bool) {
        self.toast = Some(Toast {
            text,
            success,
            since: None,
        });
    }

    // ───────────── Input ─────────────
    fn handle_keys(&mut self, ctx: &egui::Context) {
        let press = |modifiers: Modifiers, key: Key| {
            ctx.input_mut(|input| input.consume_key(modifiers, key))
        };
        if press(Modifiers::NONE, Key::Escape) {
            if self.print_panel {
                self.print_panel = false;
            } else {
                self.open = false;
            }
            return;
        }
        if self.print_panel {
            let typing = ctx.memory(|memory| memory.focused().is_some());
            if !typing && press(Modifiers::NONE, Key::Enter) {
                self.start_print(ctx);
            }
            return;
        }
        if press(Modifiers::COMMAND, Key::P) {
            self.open_print_panel();
        }
        if press(Modifiers::NONE, Key::Plus) || press(Modifiers::NONE, Key::Equals) {
            self.zoom_to(self.scale * ZOOM_STEP, None);
        }
        if press(Modifiers::NONE, Key::Minus) {
            self.zoom_to(self.scale / ZOOM_STEP, None);
        }
        if press(Modifiers::NONE, Key::Num0) {
            self.set_fit(FitMode::Page);
        }
        if press(Modifiers::NONE, Key::W) {
            self.set_fit(FitMode::Width);
        }
        if press(Modifiers::NONE, Key::PageDown) || press(Modifiers::NONE, Key::ArrowRight) {
            self.go_to_page(self.current_page + 1);
        }
        if press(Modifiers::NONE, Key::PageUp) || press(Modifiers::NONE, Key::ArrowLeft) {
            self.go_to_page(self.current_page.saturating_sub(1));
        }
        if press(Modifiers::NONE, Key::Home) {
            self.go_to_page(0);
        }
        if press(Modifiers::NONE, Key::End) {
            self.go_to_page(usize::MAX);
        }
    }

    fn go_to_page(&mut self, index: usize) {
        let count = self.page_count();
        if count > 0 {
            self.current_page = index.min(count - 1);
            self.jump_to = Some(self.current_page);
        }
    }

    fn set_fit(&mut self, mode: FitMode) {
        self.fit_mode = mode;
        self.anchor = None;
        self.jump_to = Some(self.current_page);
    }

    /// Zooms while keeping the point under `pointer` (or the centre) in place.
    fn zoom_to(&mut self, scale: f32, pointer: Option<Pos2>) {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let screen = pointer.unwrap_or_else(|| snapshot.stage.center());
        let point = (self.offset + (screen - snapshot.stage.min)).to_pos2();
        let distance = |r: &Rect| (r.top() - point.y).max(point.y - r.bottom()).max(0.0);
        let nearest = snapshot
            .pages
            .iter()
            .enumerate()
            .min_by(|a, b| distance(a.1).total_cmp(&distance(b.1)));
        if let Some((page, rect)) = nearest {
            self.anchor = Some(Anchor {
                page,
                uv: Vec2::new(
                    (point.x - rect.left()) / rect.width(),
                    (point.y - rect.top()) / rect.height(),
                ),
                screen,
            });
        }
        self.zoom = scale.clamp(MIN_ZOOM, MAX_ZOOM);
        self.fit_mode = FitMode::Custom;
        self.jump_to = None;
    }

    // ───────────── Page stage ─────────────
    fn draw_stage(&mut self, ui: &mut Ui, screen: Rect, now: f64) -> Rect {
        let ctx = ui.ctx().clone();
        let sizes: Vec<Vec2> = self
            .document
            .as_ref()
            .map(|d| d.pages.iter().map(|p| p.size).collect())
            .unwrap_or_default();

        let rail = rail_width(sizes.len(), screen);
        let bounds = Rect::from_min_max(
            Pos2::new(screen.left() + SIDE_SPACE + rail, screen.top() + TOP_SPACE),
            Pos2::new(
                screen.right() - SIDE_SPACE - rail,
                screen.bottom() - BOTTOM_SPACE,
            ),
        );
        let room = bounds.size() - Vec2::splat(BORDER_W * 2.0);
        let first = sizes.first().copied().unwrap_or(A4_LANDSCAPE);
        let fit_page = (room.x / first.x).min(room.y / first.y).max(0.05);

        if self.error.is_some() || sizes.is_empty() {
            let stage = Rect::from_center_size(bounds.center(), first * fit_page);
            self.draw_placeholder(ui, stage);
            return stage;
        }

        // Wheel zoom (Ctrl + scroll or touchpad pinch).
        let (zoom_delta, pointer) = ctx.input(|i| (i.zoom_delta(), i.pointer.hover_pos()));
        if let Some(pointer) = pointer {
            let over_page = self
                .snapshot
                .as_ref()
                .is_some_and(|s| s.stage.contains(pointer));
            if over_page && (zoom_delta - 1.0).abs() > 0.001 {
                self.zoom_to(self.scale * zoom_delta, Some(pointer));
            }
        }

        let widest = sizes.iter().map(|s| s.x).fold(1.0, f32::max);
        let scale = match self.fit_mode {
            FitMode::Page => fit_page,
            FitMode::Width => (room.x / widest).max(0.05),
            FitMode::Custom => self.zoom,
        };
        if (scale - self.scale).abs() > 0.001 {
            self.scale = scale;
            self.scale_changed_at = now;
        }

        let total_height: f32 =
            sizes.iter().map(|s| s.y * scale).sum::<f32>() + PAGE_GAP * (sizes.len() - 1) as f32;
        let wanted = match self.fit_mode {
            FitMode::Page => first * scale,
            _ => Vec2::new(widest * scale, total_height),
        };
        let stage_size = wanted.max(Vec2::new(360.0, 240.0)).min(room);
        let stage = Rect::from_center_size(bounds.center(), stage_size);
        let content = Vec2::new(
            stage.width().max(widest * scale),
            stage.height().max(total_height),
        );

        let mut y = ((content.y - total_height) * 0.5).max(0.0);
        let rects: Vec<Rect> = sizes
            .iter()
            .map(|size| {
                let scaled = *size * scale;
                let rect = Rect::from_min_size(Pos2::new((content.x - scaled.x) * 0.5, y), scaled);
                y += scaled.y + PAGE_GAP;
                rect
            })
            .collect();

        // Programmatic scrolling: zoom anchoring or page jumps.
        let limit = (content - stage.size()).max(Vec2::ZERO);
        let mut forced = None;
        if let Some(anchor) = self.anchor.take() {
            if let Some(rect) = rects.get(anchor.page) {
                let point =
                    rect.min + Vec2::new(anchor.uv.x * rect.width(), anchor.uv.y * rect.height());
                let offset = point.to_vec2() - (anchor.screen - stage.min);
                forced = Some(offset.max(Vec2::ZERO).min(limit));
            }
        } else if let Some(index) = self.jump_to.take() {
            if let Some(rect) = rects.get(index) {
                forced = Some(Vec2::new(limit.x * 0.5, rect.top().min(limit.y)));
            }
        }

        // Soft halo and frame around the paper.
        let halo = Shadow {
            offset: [0, 14],
            blur: 110,
            spread: 8,
            color: Color32::from_black_alpha(165),
        };
        ui.painter().add(halo.as_shape(stage, CornerRadius::ZERO));
        ui.painter().rect_filled(stage, 0.0, STAGE_BG);

        let mut child = ui.new_child(UiBuilder::new().max_rect(stage));
        child.set_clip_rect(stage.intersect(ui.clip_rect()));
        let mut area = ScrollArea::both()
            .id_salt("aster_pdf_stage")
            .auto_shrink([false, false])
            .scroll_source(egui::scroll_area::ScrollSource {
                drag: egui::scroll_area::DragScroll::Always,
                ..Default::default()
            })
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden);
        if let Some(offset) = forced {
            area = area.scroll_offset(offset);
        }
        let pages = self.document.as_ref().map(|d| d.pages.as_slice());
        let output = area.show(&mut child, |ui| {
            let (canvas, response) = ui.allocate_exact_size(content, Sense::click());
            let painter = ui.painter();
            for (index, local) in rects.iter().enumerate() {
                let rect = local.translate(canvas.min.to_vec2());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                painter.rect_filled(rect, 0.0, Color32::WHITE);
                match pages
                    .and_then(|p| p.get(index))
                    .and_then(|p| p.texture.as_ref())
                {
                    Some(texture) => {
                        painter.image(texture.id(), rect, full_uv(), Color32::WHITE);
                    }
                    None => {
                        painter.text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            format!("Rendering page {}…", index + 1),
                            FontId::proportional(14.0),
                            MUTED,
                        );
                    }
                }
            }
            response
        });

        let offset = output.state.offset();
        let scrolled = forced.is_none() && (offset.y - self.offset.y).abs() > 0.5;
        self.offset = offset;
        if scrolled {
            let middle = offset.y + stage.height() * 0.5;
            self.current_page = rects
                .iter()
                .rposition(|r| r.top() - PAGE_GAP <= middle)
                .unwrap_or(0);
        }

        let response = output.inner;
        let pannable = limit.x > 1.0 || limit.y > 1.0;
        if pannable && ui.rect_contains_pointer(stage) {
            let down = ctx.input(|i| i.pointer.primary_down());
            ctx.set_cursor_icon(if down {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            });
        }

        ui.painter()
            .rect_stroke(stage, 0.0, Stroke::new(BORDER_W, INK), StrokeKind::Outside);

        self.request_pages(&ctx, &rects, stage.size(), rail > 0.0, now);
        self.snapshot = Some(Snapshot {
            stage,
            pages: rects,
        });

        if response.double_clicked() {
            if self.fit_mode == FitMode::Page {
                self.zoom_to(scale * 2.0, response.interact_pointer_pos());
            } else {
                self.set_fit(FitMode::Page);
            }
            ctx.request_repaint();
        }
        if forced.is_some() {
            ctx.request_repaint();
        }
        stage
    }

    /// Renders only pages near the view, sharper as you zoom in, and frees far ones.
    fn request_pages(
        &mut self,
        ctx: &egui::Context,
        rects: &[Rect],
        view: Vec2,
        thumbnails: bool,
        now: f64,
    ) {
        let wanted = (self.scale * ctx.pixels_per_point()).clamp(1.5, 4.5);
        let wanted = (wanted * 2.0).ceil() / 2.0;
        let max_side = MAX_TEXTURE_SIDE;
        let settled = now - self.scale_changed_at > 0.15;
        if !settled {
            ctx.request_repaint_after(std::time::Duration::from_millis(160));
        }
        let top = self.offset.y - view.y;
        let bottom = self.offset.y + view.y * 2.0;
        let current = self.current_page;
        let Some(document) = self.document.as_mut() else {
            return;
        };
        for (index, (page, rect)) in document.pages.iter_mut().zip(rects).enumerate() {
            let longest = page.size.x.max(page.size.y);
            if rect.bottom() >= top && rect.top() <= bottom {
                let scale = wanted.min(max_side / longest);
                if page.asked == 0.0 || (settled && scale > page.asked + 0.01) {
                    page.asked = scale;
                    let _ = document.requests.send(RenderRequest {
                        index,
                        thumbnail: false,
                        scale,
                    });
                }
            } else if index.abs_diff(current) > 2 {
                page.texture = None;
                page.asked = 0.0;
            }
            if thumbnails && !page.thumbnail_asked {
                page.thumbnail_asked = true;
                let _ = document.requests.send(RenderRequest {
                    index,
                    thumbnail: true,
                    scale: 180.0 / longest,
                });
            }
        }
    }

    fn draw_placeholder(&self, ui: &mut Ui, stage: Rect) {
        float_card(ui, stage, Color32::WHITE, 4);
        let center = stage.center();
        if let Some(error) = self.error.as_ref() {
            let icon = Rect::from_center_size(center - Vec2::new(0.0, 62.0), Vec2::splat(40.0));
            paint_icon(ui, icon, icons::ALERT, RED);
            ui.painter().text(
                center - Vec2::new(0.0, 18.0),
                Align2::CENTER_CENTER,
                "Invoice preview unavailable",
                FontId::proportional(19.0),
                TEXT,
            );
            let galley = ui.painter().layout(
                error.clone(),
                FontId::proportional(13.0),
                MUTED,
                stage.width() - 80.0,
            );
            let position = Pos2::new(center.x - galley.size().x * 0.5, center.y + 8.0);
            ui.painter().galley(position, galley, MUTED);
        } else {
            ui.put(
                Rect::from_center_size(center - Vec2::new(0.0, 24.0), Vec2::splat(30.0)),
                egui::Spinner::new().size(30.0).color(ACCENT),
            );
            ui.painter().text(
                center + Vec2::new(0.0, 16.0),
                Align2::CENTER_CENTER,
                "Preparing invoice preview…",
                FontId::proportional(15.0),
                MUTED,
            );
        }
    }

    // ───────────── Floating controls ─────────────
    /// Hand, zoom and print tools on the paper's top-right corner.
    fn draw_page_tools(&mut self, ui: &mut Ui, stage: Rect) {
        let size = Vec2::new(186.0, 46.0);
        let rect = Rect::from_min_size(
            Pos2::new(stage.right() - size.x - 8.0, stage.top() + 8.0),
            size,
        );
        let near = ui.rect_contains_pointer(stage);
        let t = ui
            .ctx()
            .animate_bool_with_time(Id::new("aster_pdf_tools"), near, 0.2);

        let mut tools = ui.new_child(UiBuilder::new().max_rect(rect));
        tools.set_opacity(0.78 + 0.22 * t);

        // Dark vignette so the white icons stay readable over white paper.
        let glow = Shadow {
            offset: [0, 0],
            blur: 56,
            spread: 12,
            color: Color32::from_black_alpha(215),
        };
        tools
            .painter()
            .with_clip_rect(stage)
            .add(glow.as_shape(rect.shrink(4.0), CornerRadius::same(18)));
        tools
            .painter()
            .rect_filled(rect, CornerRadius::same(14), Color32::from_black_alpha(150));

        let slot =
            |x: f32| Rect::from_min_size(rect.min + Vec2::new(x, 3.0), Vec2::new(40.0, 40.0));
        let dragging = ui.ctx().input(|i| i.pointer.primary_down()) && near;
        if icon_button(
            &mut tools,
            slot(4.0),
            "hand",
            icons::HAND,
            "Drag the page to move it · click to re-centre",
            true,
            dragging,
        ) {
            self.set_fit(FitMode::Page);
        }
        if icon_button(
            &mut tools,
            slot(48.0),
            "zoom_in",
            icons::PLUS,
            "Zoom in (+)",
            true,
            false,
        ) {
            self.zoom_to(self.scale * ZOOM_STEP, None);
        }
        if icon_button(
            &mut tools,
            slot(90.0),
            "zoom_out",
            icons::MINUS,
            "Zoom out (-)",
            true,
            false,
        ) {
            self.zoom_to(self.scale / ZOOM_STEP, None);
        }
        tools.painter().vline(
            rect.left() + 135.0,
            rect.top() + 11.0..=rect.bottom() - 11.0,
            Stroke::new(1.0_f32, Color32::from_white_alpha(70)),
        );
        let busy = self.print_events.is_some();
        if icon_button(
            &mut tools,
            slot(141.0),
            "print",
            icons::PRINTER,
            "Print (Ctrl+P)",
            !busy,
            false,
        ) {
            self.open_print_panel();
        }
    }

    /// Invoice name on the left; Open PDF, Open Excel and Close on the right.
    fn draw_header(&mut self, ui: &mut Ui, screen: Rect) {
        let width = (screen.width() - 48.0).min(1160.0);
        let row = Rect::from_min_size(
            Pos2::new(screen.center().x - width * 0.5, screen.top() + 22.0),
            Vec2::new(width, 44.0),
        );

        let subtitle = self.document.as_ref().and_then(|d| {
            let first = d.pages.first()?;
            let count = d.pages.len();
            let noun = if count == 1 { "page" } else { "pages" };
            Some(format!("{}  ·  {count} {noun}", paper_name(first.size)))
        });
        let subtitle = subtitle.unwrap_or_else(|| "Tax invoice".to_owned());
        let title_width = text_width(ui, &self.title, 15.0).max(text_width(ui, &subtitle, 11.5));
        let chip = Rect::from_min_size(row.min, Vec2::new(title_width + 64.0, 44.0));
        float_card(ui, chip, BAR, 12);
        paint_icon(
            ui,
            Rect::from_center_size(chip.left_center() + Vec2::new(26.0, 0.0), Vec2::splat(20.0)),
            icons::FILE_TEXT,
            Color32::from_rgb(180, 156, 232),
        );
        ui.painter().text(
            chip.min + Vec2::new(48.0, 14.0),
            Align2::LEFT_CENTER,
            &self.title,
            FontId::proportional(15.0),
            ON_BAR,
        );
        ui.painter().text(
            chip.min + Vec2::new(48.0, 31.0),
            Align2::LEFT_CENTER,
            subtitle,
            FontId::proportional(11.5),
            ON_BAR_DIM,
        );

        let close =
            Rect::from_min_size(Pos2::new(row.right() - 44.0, row.top()), Vec2::splat(44.0));
        let group = Rect::from_min_max(
            Pos2::new(close.left() - 288.0, row.top()),
            Pos2::new(close.left() - 10.0, row.bottom()),
        );
        float_card(ui, group, BAR, 12);
        float_card(ui, close, BAR, 12);
        if icon_button(
            ui,
            close.shrink(2.0),
            "close",
            icons::CLOSE,
            "Close (Esc)",
            true,
            false,
        ) {
            self.open = false;
        }

        let pdf = self.pdf_path.clone().filter(|p| p.is_file());
        let excel = self.xlsx_path.clone().filter(|p| p.is_file());
        let left = Rect::from_min_size(group.min + Vec2::splat(4.0), Vec2::new(132.0, 36.0));
        let right = left.translate(Vec2::new(138.0, 0.0));
        let mut to_open = None;
        if text_button(
            ui,
            left,
            "open_pdf",
            Some(icons::FILE_TEXT),
            "Open PDF",
            pdf.is_some(),
            false,
        ) {
            to_open = pdf;
        }
        if text_button(
            ui,
            right,
            "open_excel",
            Some(icons::SHEET),
            "Open Excel",
            excel.is_some(),
            false,
        ) {
            to_open = excel;
        }
        if let Some(path) = to_open {
            if let Err(error) = crate::invoice_export::open_invoice_file(&path) {
                self.notify(error, false);
            }
        }
    }

    /// Page navigation and zoom, floating under the paper.
    fn draw_bottom_bar(&mut self, ui: &mut Ui, screen: Rect) {
        let count = self.page_count();
        let ready = count > 0 && self.error.is_none();
        let size = Vec2::new(700.0, 50.0);
        let bar = Rect::from_min_size(
            Pos2::new(screen.center().x - size.x * 0.5, screen.bottom() - 72.0),
            size,
        );
        float_card(ui, bar, BAR, 25);

        let mut x = bar.left() + 12.0;
        let mut take = |width: f32| {
            let rect = Rect::from_min_size(Pos2::new(x, bar.top() + 7.0), Vec2::new(width, 36.0));
            x += width + 4.0;
            rect
        };
        let previous = take(104.0);
        let page_label = take(94.0);
        let next = take(80.0);
        let first_line = take(9.0);
        let minus = take(36.0);
        let percent = take(60.0);
        let plus = take(36.0);
        let second_line = take(9.0);
        let fit_width = take(108.0);
        let fit_page = take(104.0);

        for line in [first_line, second_line] {
            ui.painter().vline(
                line.center().x,
                line.top() + 6.0..=line.bottom() - 6.0,
                Stroke::new(1.0_f32, Color32::from_white_alpha(45)),
            );
        }

        let can_back = ready && self.current_page > 0;
        if text_button(
            ui,
            previous,
            "previous",
            Some(icons::LEFT),
            "Previous",
            can_back,
            false,
        ) {
            self.go_to_page(self.current_page - 1);
        }
        ui.painter().text(
            page_label.center(),
            Align2::CENTER_CENTER,
            if ready {
                format!("Page {} / {count}", self.current_page + 1)
            } else {
                "Page – / –".to_owned()
            },
            FontId::proportional(13.0),
            ON_BAR,
        );
        let can_forward = ready && self.current_page + 1 < count;
        if text_button(
            ui,
            next,
            "next",
            Some(icons::RIGHT),
            "Next",
            can_forward,
            false,
        ) {
            self.go_to_page(self.current_page + 1);
        }

        if icon_button(
            ui,
            minus,
            "bar_minus",
            icons::MINUS,
            "Zoom out (-)",
            ready,
            false,
        ) {
            self.zoom_to(self.scale / ZOOM_STEP, None);
        }
        let value = if ready {
            format!("{:.0}%", self.scale * 100.0)
        } else {
            "–".to_owned()
        };
        if text_button(ui, percent, "percent", None, &value, ready, false) {
            self.zoom_to(1.0, None);
        }
        if icon_button(
            ui,
            plus,
            "bar_plus",
            icons::PLUS,
            "Zoom in (+)",
            ready,
            false,
        ) {
            self.zoom_to(self.scale * ZOOM_STEP, None);
        }

        let wide = self.fit_mode == FitMode::Width;
        if text_button(
            ui,
            fit_width,
            "fit_width",
            Some(icons::FIT_WIDTH),
            "Fit width",
            ready,
            wide,
        ) {
            self.set_fit(FitMode::Width);
        }
        let whole = self.fit_mode == FitMode::Page;
        if text_button(
            ui,
            fit_page,
            "fit_page",
            Some(icons::FIT_PAGE),
            "Fit page",
            ready,
            whole,
        ) {
            self.set_fit(FitMode::Page);
        }
    }

    /// Thumbnail strip, only for documents with more than one page.
    fn draw_rail(&mut self, ui: &mut Ui, screen: Rect) {
        let count = self.page_count();
        if rail_width(count, screen) == 0.0 || self.error.is_some() {
            return;
        }
        let Some(document) = self.document.as_ref() else {
            return;
        };
        let height_of = |p: &Page| 76.0 * p.size.y / p.size.x + 24.0;
        let wanted: f32 = document.pages.iter().map(height_of).sum::<f32>() + 16.0;
        let height = wanted.min(screen.height() - TOP_SPACE - BOTTOM_SPACE);
        let rail = Rect::from_min_size(
            Pos2::new(screen.left() + 16.0, screen.center().y - height * 0.5),
            Vec2::new(92.0, height),
        );
        float_card(ui, rail, BAR, 12);

        let current = self.current_page;
        let follow = self.rail_page != current;
        let mut clicked = None;
        let mut child = ui.new_child(UiBuilder::new().max_rect(rail.shrink(8.0)));
        ScrollArea::vertical()
            .id_salt("aster_pdf_rail")
            .auto_shrink([false, false])
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
            .show(&mut child, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (index, page) in document.pages.iter().enumerate() {
                    let (cell, response) =
                        ui.allocate_exact_size(Vec2::new(76.0, height_of(page)), Sense::click());
                    let sheet = Rect::from_min_size(
                        cell.min + Vec2::new(0.0, 3.0),
                        Vec2::new(76.0, cell.height() - 24.0),
                    );
                    ui.painter().rect_filled(sheet, 2.0, Color32::WHITE);
                    if let Some(texture) = page.thumbnail.as_ref() {
                        ui.painter()
                            .image(texture.id(), sheet, full_uv(), Color32::WHITE);
                    }
                    let selected = index == current;
                    if selected || response.hovered() {
                        ui.painter().rect_stroke(
                            sheet,
                            2.0,
                            Stroke::new(2.0_f32, if selected { ACCENT_HOVER } else { ON_BAR_DIM }),
                            StrokeKind::Outside,
                        );
                    }
                    ui.painter().text(
                        Pos2::new(sheet.center().x, sheet.bottom() + 10.0),
                        Align2::CENTER_CENTER,
                        (index + 1).to_string(),
                        FontId::proportional(11.0),
                        if selected { ON_BAR } else { ON_BAR_DIM },
                    );
                    if selected && follow {
                        response.scroll_to_me(None);
                    }
                    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        clicked = Some(index);
                    }
                }
            });
        self.rail_page = current;
        if let Some(index) = clicked {
            self.go_to_page(index);
        }
    }

    fn draw_toast(&mut self, ui: &mut Ui, screen: Rect, now: f64) {
        let (text, success, busy) = if let Some((done, total)) = self.print_progress {
            let text = format!(
                "Sending page {} of {total} to {}…",
                done.max(1),
                self.setup.printer
            );
            (text, true, true)
        } else if let Some(toast) = self.toast.as_mut() {
            let since = *toast.since.get_or_insert(now);
            if now - since > if toast.success { 4.0 } else { 8.0 } {
                self.toast = None;
                return;
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
            (toast.text.clone(), toast.success, false)
        } else {
            return;
        };

        let width = (text_width(ui, &text, 13.0) + 66.0).min(screen.width() - 40.0);
        let rect = Rect::from_center_size(
            Pos2::new(screen.center().x, screen.bottom() - 112.0),
            Vec2::new(width, 40.0),
        );
        float_card(ui, rect, BAR, 20);
        let icon =
            Rect::from_center_size(rect.left_center() + Vec2::new(26.0, 0.0), Vec2::splat(18.0));
        if busy {
            ui.put(icon, egui::Spinner::new().size(18.0).color(ON_BAR));
        } else if success {
            paint_icon(ui, icon, icons::CHECK, GREEN);
        } else {
            paint_icon(ui, icon, icons::ALERT, RED);
        }
        ui.painter().with_clip_rect(rect.shrink(8.0)).text(
            rect.left_center() + Vec2::new(46.0, 0.0),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(13.0),
            ON_BAR,
        );
    }

    // ───────────── Printing ─────────────
    fn open_print_panel(&mut self) {
        if self.page_count() == 0 || self.error.is_some() || self.print_events.is_some() {
            return;
        }
        self.print_panel = true;
        self.toast = None;
        self.setup.preview = self.current_page;
    }

    /// Pages selected in the panel, or `None` when the typed range is invalid.
    fn selected_pages(&self) -> Option<Vec<usize>> {
        let count = self.page_count();
        match self.setup.range {
            PageRange::All => (count > 0).then(|| (0..count).collect()),
            PageRange::Current => (self.current_page < count).then(|| vec![self.current_page]),
            PageRange::Custom => parse_range(&self.setup.custom_range, count),
        }
    }

    fn start_print(&mut self, ctx: &egui::Context) {
        if self.print_events.is_some() || self.setup.printer.is_empty() {
            return;
        }
        let (Some(path), Some(pages)) = (self.pdf_path.clone(), self.selected_pages()) else {
            return;
        };
        let job = printing::Job {
            printer: self.setup.printer.clone(),
            document_name: self.title.clone(),
            paper: self.setup.paper,
            landscape: !self.setup.portrait,
            color: !self.setup.monochrome,
            copies: self.setup.copies.max(1),
            pages,
        };
        let total = job.pages.len() * job.copies as usize;
        let (sender, receiver) = mpsc::channel();
        self.print_events = Some(receiver);
        self.print_progress = Some((0, total));
        self.print_panel = false;

        let repaint = ctx.clone();
        thread::spawn(move || {
            let result = print_document(&path, &job, |done, total| {
                let _ = sender.send(PrintEvent::Progress(done, total));
                repaint.request_repaint();
            });
            let _ = sender.send(PrintEvent::Done(result));
            repaint.request_repaint();
        });
    }

    fn draw_print_panel(&mut self, ui: &mut Ui, screen: Rect) {
        let size = Vec2::new(
            (screen.width() - 48.0).min(960.0),
            (screen.height() - 48.0).min(640.0),
        );
        let panel = Rect::from_center_size(screen.center(), size);
        float_card(ui, panel, Color32::WHITE, 16);

        let split = panel.right() - 344.0;
        let preview = Rect::from_min_max(panel.min, Pos2::new(split, panel.bottom()));
        let side = Rect::from_min_max(Pos2::new(split, panel.top()), panel.max).shrink(22.0);
        self.draw_print_preview(ui, preview);

        let footer = Rect::from_min_max(Pos2::new(side.left(), side.bottom() - 40.0), side.max);
        let body = Rect::from_min_max(side.min, Pos2::new(side.right(), footer.top() - 12.0));
        let mut column = ui.new_child(UiBuilder::new().max_rect(body));
        column.set_clip_rect(body.intersect(ui.clip_rect()));
        column.style_mut().visuals = egui::Visuals::light();

        let valid = self.selected_pages().is_some();
        let setup = &mut self.setup;
        ScrollArea::vertical()
            .id_salt("aster_pdf_print_settings")
            .auto_shrink([false, false])
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
            .show(&mut column, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(
                    egui::RichText::new("Print invoice")
                        .size(21.0)
                        .strong()
                        .color(TEXT),
                );
                ui.label(
                    egui::RichText::new("Pages are scaled to fit the sheet.")
                        .size(12.5)
                        .color(MUTED),
                );

                section(ui, "PRINTER");
                if let Some(error) = setup.printers_error.as_ref() {
                    ui.label(egui::RichText::new(error).size(12.5).color(RED));
                } else {
                    let shown = if setup.printer.is_empty() {
                        "Looking for printers…".to_owned()
                    } else {
                        setup.printer.clone()
                    };
                    egui::ComboBox::from_id_salt("aster_pdf_printer")
                        .width(ui.available_width() - 8.0)
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            for name in &setup.printers {
                                ui.selectable_value(&mut setup.printer, name.clone(), name);
                            }
                        });
                }

                section(ui, "PAPER SIZE");
                let papers = [Paper::A4, Paper::A5, Paper::Letter];
                let chosen = papers.iter().position(|p| *p == setup.paper).unwrap_or(0);
                setup.paper = papers[segmented(ui, "paper", &["A4", "A5", "Letter"], chosen)];

                section(ui, "ORIENTATION");
                setup.portrait = segmented(
                    ui,
                    "orientation",
                    &["Landscape", "Portrait"],
                    usize::from(setup.portrait),
                ) == 1;

                section(ui, "COLOUR");
                setup.monochrome = segmented(
                    ui,
                    "colour",
                    &["Colour", "Black & white"],
                    usize::from(setup.monochrome),
                ) == 1;

                section(ui, "PAGES");
                let ranges = [PageRange::All, PageRange::Current, PageRange::Custom];
                let chosen = ranges.iter().position(|r| *r == setup.range).unwrap_or(0);
                setup.range = ranges[segmented(ui, "range", &["All", "Current", "Range"], chosen)];
                if setup.range == PageRange::Custom {
                    ui.add_sized(
                        [ui.available_width(), 32.0],
                        egui::TextEdit::singleline(&mut setup.custom_range)
                            .hint_text("For example 1-3, 5"),
                    );
                    if !valid {
                        ui.label(
                            egui::RichText::new("Enter page numbers that exist in this invoice.")
                                .size(12.0)
                                .color(RED),
                        );
                    }
                }

                section(ui, "COPIES");
                ui.horizontal(|ui| {
                    let step = Vec2::new(36.0, 32.0);
                    if ui.add_sized(step, egui::Button::new("−")).clicked() {
                        setup.copies = setup.copies.saturating_sub(1).max(1);
                    }
                    ui.add_sized(
                        [44.0, 32.0],
                        egui::Label::new(
                            egui::RichText::new(setup.copies.to_string())
                                .size(15.0)
                                .strong(),
                        ),
                    );
                    if ui.add_sized(step, egui::Button::new("+")).clicked() {
                        setup.copies = (setup.copies + 1).min(99);
                    }
                });
            });

        let cancel = Rect::from_min_size(footer.min, Vec2::new(104.0, 40.0));
        let confirm =
            Rect::from_min_max(Pos2::new(cancel.right() + 10.0, footer.top()), footer.max);
        if solid_button(ui, cancel, "print_cancel", "Cancel", true, false) {
            self.print_panel = false;
        }
        let ready = !self.setup.printer.is_empty() && self.selected_pages().is_some();
        if solid_button(ui, confirm, "print_confirm", "Print  (Enter)", ready, true) {
            let ctx = ui.ctx().clone();
            self.start_print(&ctx);
        }
    }

    fn draw_print_preview(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(
            area,
            CornerRadius {
                nw: 16,
                sw: 16,
                ne: 0,
                se: 0,
            },
            SOFT,
        );
        let pages = self.selected_pages().unwrap_or_default();
        let position = pages
            .iter()
            .position(|p| *p == self.setup.preview)
            .unwrap_or(0);
        let index = pages.get(position).copied().unwrap_or(self.current_page);

        let (short, long) = self.setup.paper.size_mm();
        let sheet_mm = if self.setup.portrait {
            Vec2::new(short, long)
        } else {
            Vec2::new(long, short)
        };
        let room = area.size() - Vec2::new(56.0, 128.0);
        let scale = (room.x / sheet_mm.x).min(room.y / sheet_mm.y).max(0.1);
        let sheet = Rect::from_center_size(area.center() - Vec2::new(0.0, 12.0), sheet_mm * scale);
        float_card(ui, sheet, Color32::WHITE, 2);

        let page = self.document.as_mut().and_then(|document| {
            let page = document.pages.get_mut(index)?;
            Some((page, &document.requests))
        });
        if let Some((page, requests)) = page {
            if page.texture.is_none() && page.asked == 0.0 {
                page.asked = 1.5;
                let _ = requests.send(RenderRequest {
                    index,
                    thumbnail: false,
                    scale: 1.5,
                });
            }
            let usable = sheet.shrink(printing::SAFE_MARGIN_MM * scale);
            let fit = (usable.width() / page.size.x).min(usable.height() / page.size.y);
            let target = Rect::from_center_size(usable.center(), page.size * fit);
            if let Some(texture) = page.texture.as_ref().or(page.thumbnail.as_ref()) {
                ui.painter()
                    .image(texture.id(), target, full_uv(), Color32::WHITE);
            }
        }

        ui.painter().text(
            Pos2::new(area.center().x, area.top() + 26.0),
            Align2::CENTER_CENTER,
            format!(
                "{} mm × {} mm  ·  {}",
                sheet_mm.x.round(),
                sheet_mm.y.round(),
                if self.setup.portrait {
                    "Portrait"
                } else {
                    "Landscape"
                }
            ),
            FontId::proportional(12.5),
            MUTED,
        );

        if pages.len() > 1 {
            let center = Pos2::new(area.center().x, area.bottom() - 30.0);
            let back = Rect::from_center_size(center - Vec2::new(80.0, 0.0), Vec2::new(40.0, 32.0));
            let forward = back.translate(Vec2::new(160.0, 0.0));
            if solid_button(ui, back, "preview_back", "<", position > 0, false) {
                self.setup.preview = pages[position - 1];
            }
            if solid_button(
                ui,
                forward,
                "preview_next",
                ">",
                position + 1 < pages.len(),
                false,
            ) {
                self.setup.preview = pages[position + 1];
            }
            ui.painter().text(
                center,
                Align2::CENTER_CENTER,
                format!("{} of {}", position + 1, pages.len()),
                FontId::proportional(13.0),
                TEXT,
            );
        }
    }
}

// ───────────────────────── Workers ─────────────────────────
fn spawn_renderer(ctx: egui::Context, path: PathBuf) -> Document {
    let (request_sender, request_receiver) = mpsc::channel();
    let (event_sender, event_receiver) = mpsc::channel();
    thread::spawn(move || {
        if let Err(error) = render_worker(&ctx, &path, &request_receiver, &event_sender) {
            let _ = event_sender.send(RenderEvent::Failed(error));
            ctx.request_repaint();
        }
    });
    Document {
        requests: request_sender,
        events: event_receiver,
        pages: Vec::new(),
    }
}

/// Parses the PDF once, then renders pages on demand until the viewer closes.
fn render_worker(
    ctx: &egui::Context,
    path: &Path,
    requests: &Receiver<RenderRequest>,
    events: &Sender<RenderEvent>,
) -> Result<(), String> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::hayro_syntax::Pdf;
    use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

    let bytes =
        std::fs::read(path).map_err(|error| format!("Could not read invoice PDF: {error}"))?;
    let pdf = Pdf::new(bytes).map_err(|error| format!("Could not parse invoice PDF: {error:?}"))?;
    let pages = pdf.pages();
    if pages.is_empty() {
        return Err("The invoice PDF contains no pages.".to_owned());
    }
    let sizes = pages
        .iter()
        .map(|page| {
            let (width, height) = page.render_dimensions();
            Vec2::new(width.max(1.0), height.max(1.0))
        })
        .collect();
    let _ = events.send(RenderEvent::Sizes(sizes));
    ctx.request_repaint();

    let cache = RenderCache::new();
    let interpreter = InterpreterSettings::default();
    let settings = RenderSettings::default();
    let mut queue: Vec<RenderRequest> = Vec::new();
    loop {
        if queue.is_empty() {
            match requests.recv() {
                Ok(request) => queue.push(request),
                Err(_) => return Ok(()),
            }
        }
        loop {
            match requests.try_recv() {
                Ok(new) => {
                    // A newer request for the same page replaces the older one.
                    queue.retain(|old| (old.index, old.thumbnail) != (new.index, new.thumbnail));
                    queue.push(new);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
        // Visible pages come before thumbnails.
        let next = queue.iter().position(|r| !r.thumbnail).unwrap_or(0);
        let request = queue.remove(next);
        let Some(page) = pages.iter().nth(request.index) else {
            continue;
        };
        let pixmap_settings = PixmapSettings {
            x_scale: request.scale,
            y_scale: request.scale,
            bg_color: hayro::vello_cpu::color::palette::css::WHITE,
        };
        let pixmap = render(page, &cache, &interpreter, &settings, &pixmap_settings);
        let size = [pixmap.width() as usize, pixmap.height() as usize];
        let rgba = pixmap.data_as_u8_slice();
        if size[0] == 0 || size[1] == 0 || rgba.len() != size[0] * size[1] * 4 {
            return Err("The PDF contains a page that could not be rendered.".to_owned());
        }
        let _ = events.send(RenderEvent::Page {
            index: request.index,
            thumbnail: request.thumbnail,
            image: ColorImage::from_rgba_premultiplied(size, rgba),
        });
        ctx.request_repaint();
    }
}

fn print_document(
    path: &Path,
    job: &printing::Job,
    progress: impl FnMut(usize, usize),
) -> Result<(), String> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::hayro_syntax::Pdf;
    use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

    let bytes = std::fs::read(path)
        .map_err(|error| format!("Could not read invoice PDF for printing: {error}"))?;
    let pdf = Pdf::new(bytes).map_err(|error| format!("Could not parse invoice PDF: {error:?}"))?;
    let pages = pdf.pages();
    let cache = RenderCache::new();
    let interpreter = InterpreterSettings::default();
    let settings = RenderSettings::default();

    printing::print(
        job,
        |index, dpi| {
            let page = pages
                .iter()
                .nth(index)
                .ok_or_else(|| format!("Invoice page {} does not exist.", index + 1))?;
            let (width, height) = page.render_dimensions();
            let scale = (dpi / 72.0).min(65_000.0 / width.max(height));
            let pixmap_settings = PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: hayro::vello_cpu::color::palette::css::WHITE,
            };
            let pixmap = render(page, &cache, &interpreter, &settings, &pixmap_settings);
            Ok(printing::Bitmap {
                width: u32::from(pixmap.width()),
                height: u32::from(pixmap.height()),
                rgba: pixmap.data_as_u8_slice().to_vec(),
                points: (width, height),
            })
        },
        progress,
    )
}

// ───────────────────────── Helpers ─────────────────────────
/// "1-3, 5" -> zero based indices. `None` if empty or out of range.
fn parse_range(text: &str, count: usize) -> Option<Vec<usize>> {
    let mut pages = Vec::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (from, to) = part.split_once('-').unwrap_or((part, part));
        let from: usize = from.trim().parse().ok()?;
        let to: usize = to.trim().parse().ok()?;
        if from == 0 || from > to || to > count {
            return None;
        }
        for number in from..=to {
            if !pages.contains(&(number - 1)) {
                pages.push(number - 1);
            }
        }
    }
    (!pages.is_empty()).then_some(pages)
}

fn paper_name(points: Vec2) -> String {
    let (short, long) = (points.x.min(points.y), points.x.max(points.y));
    let near = |a: f32, b: f32| (a - b).abs() < 6.0;
    let paper = if near(short, 595.0) && near(long, 842.0) {
        "A4"
    } else if near(short, 420.0) && near(long, 595.0) {
        "A5"
    } else if near(short, 612.0) && near(long, 792.0) {
        "Letter"
    } else {
        "Custom size"
    };
    let way = if points.x >= points.y {
        "landscape"
    } else {
        "portrait"
    };
    format!("{paper} {way}")
}

fn rail_width(pages: usize, screen: Rect) -> f32 {
    if pages > 1 && screen.width() > 900.0 {
        RAIL_SPACE
    } else {
        0.0
    }
}

fn full_uv() -> Rect {
    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))
}

fn float_card(ui: &Ui, rect: Rect, fill: Color32, radius: u8) {
    let shadow = Shadow {
        offset: [0, 8],
        blur: 30,
        spread: 0,
        color: Color32::from_black_alpha(95),
    };
    ui.painter()
        .add(shadow.as_shape(rect, CornerRadius::same(radius)));
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius), fill);
}

fn paint_icon(ui: &Ui, rect: Rect, icon: icons::Icon, color: Color32) {
    let unit = rect.width() / 24.0;
    let width = 2.0 * unit;
    for line in icon {
        let points: Vec<Pos2> = line
            .iter()
            .map(|&(x, y)| rect.min + Vec2::new(x, y) * unit)
            .collect();
        // Round line caps.
        for end in [points.first(), points.last()].into_iter().flatten() {
            ui.painter().circle_filled(*end, width * 0.5, color);
        }
        ui.painter()
            .add(Shape::line(points, Stroke::new(width, color)));
    }
}

fn text_width(ui: &Ui, text: &str, size: f32) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(size), Color32::WHITE)
        .size()
        .x
}

/// Shared interaction and hover animation for the custom buttons.
fn hit(ui: &mut Ui, rect: Rect, id: &str, enabled: bool) -> (Response, f32) {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let mut response = ui.interact(rect, Id::new(("aster_pdf_button", id)), sense);
    if enabled {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
    }
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, enabled && response.hovered(), 0.12);
    (response, hover)
}

fn icon_button(
    ui: &mut Ui,
    rect: Rect,
    id: &str,
    icon: icons::Icon,
    tooltip: &str,
    enabled: bool,
    active: bool,
) -> bool {
    let (response, hover) = hit(ui, rect, id, enabled);
    let glow = (hover * 34.0) as u8 + if active { 34 } else { 0 };
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(10),
        Color32::from_white_alpha(glow),
    );
    let color = if enabled {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(60)
    };
    let side = (rect.width() * 0.56).min(23.0);
    paint_icon(
        ui,
        Rect::from_center_size(rect.center(), Vec2::splat(side)),
        icon,
        color,
    );
    response.on_hover_text(tooltip).clicked()
}

/// Labelled button used on the dark floating bars.
fn text_button(
    ui: &mut Ui,
    rect: Rect,
    id: &str,
    icon: Option<icons::Icon>,
    label: &str,
    enabled: bool,
    selected: bool,
) -> bool {
    let (response, hover) = hit(ui, rect, id, enabled);
    let fill = if selected {
        ACCENT
    } else {
        Color32::from_white_alpha((hover * 30.0) as u8)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    let color = if enabled {
        ON_BAR
    } else {
        Color32::from_white_alpha(70)
    };
    let text = text_width(ui, label, 13.0);
    let total = text + if icon.is_some() { 22.0 } else { 0.0 };
    let left = rect.center().x - total * 0.5;
    let trailing = id == "next";
    let text_x = if icon.is_some() && !trailing {
        left + 22.0
    } else {
        left
    };
    if let Some(icon) = icon {
        let icon_x = if trailing {
            left + total - 8.0
        } else {
            left + 8.0
        };
        let center = Pos2::new(icon_x, rect.center().y);
        paint_icon(
            ui,
            Rect::from_center_size(center, Vec2::splat(16.0)),
            icon,
            color,
        );
    }
    ui.painter().text(
        Pos2::new(text_x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        color,
    );
    response.clicked()
}

/// Button for the light print panel.
fn solid_button(
    ui: &mut Ui,
    rect: Rect,
    id: &str,
    label: &str,
    enabled: bool,
    primary: bool,
) -> bool {
    let (response, hover) = hit(ui, rect, id, enabled);
    let (fill, color) = match (primary, enabled) {
        (true, true) => (
            if hover > 0.5 { ACCENT_HOVER } else { ACCENT },
            Color32::WHITE,
        ),
        (true, false) => (LINE, Color32::WHITE),
        (false, true) => (if hover > 0.5 { LINE } else { Color32::WHITE }, TEXT),
        (false, false) => (SOFT, LINE),
    };
    ui.painter().rect_filled(rect, CornerRadius::same(9), fill);
    if !primary {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(9),
            Stroke::new(1.0_f32, LINE),
            StrokeKind::Inside,
        );
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(14.0),
        color,
    );
    response.clicked()
}

fn section(ui: &mut Ui, label: &str) {
    ui.add_space(8.0);
    ui.label(egui::RichText::new(label).size(11.0).strong().color(MUTED));
}

/// A row of mutually exclusive choices; returns the selected index.
fn segmented(ui: &mut Ui, id: &str, labels: &[&str], mut selected: usize) -> usize {
    let (track, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
    ui.painter().rect_filled(track, CornerRadius::same(9), SOFT);
    let width = track.width() / labels.len() as f32;
    for (index, label) in labels.iter().enumerate() {
        let rect = Rect::from_min_size(
            track.min + Vec2::new(width * index as f32, 0.0),
            Vec2::new(width, track.height()),
        )
        .shrink(3.0);
        let response = ui
            .interact(
                rect,
                Id::new(("aster_pdf_segment", id, index)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        if response.clicked() {
            selected = index;
        }
        let active = selected == index;
        if active {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(7), ACCENT);
        }
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(13.0),
            if active { Color32::WHITE } else { TEXT },
        );
    }
    selected
}

/// Direct Windows printing through winspool + GDI. No PowerShell, no PNG files,
/// no system dialog. Declared by hand, so no new crate is required.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod printing {
    #[derive(Clone, Copy, PartialEq, Eq, Default)]
    pub(super) enum Paper {
        #[default]
        A4,
        A5,
        Letter,
    }

    impl Paper {
        /// Portrait size in millimetres.
        pub(super) fn size_mm(self) -> (f32, f32) {
            match self {
                Paper::A4 => (210.0, 297.0),
                Paper::A5 => (148.0, 210.0),
                Paper::Letter => (215.9, 279.4),
            }
        }
    }

    /// Smallest white border kept around the sheet, in millimetres.
    pub(super) const SAFE_MARGIN_MM: f32 = 4.0;

    #[derive(Clone)]
    pub(super) struct Job {
        pub(super) printer: String,
        pub(super) document_name: String,
        pub(super) paper: Paper,
        pub(super) landscape: bool,
        pub(super) color: bool,
        pub(super) copies: u32,
        /// Zero based page indices, in print order.
        pub(super) pages: Vec<usize>,
    }

    /// A rendered page, 8-bit RGBA, top row first.
    pub(super) struct Bitmap {
        pub(super) width: u32,
        pub(super) height: u32,
        pub(super) rgba: Vec<u8>,
        /// Physical page size in PDF points (1/72 inch).
        pub(super) points: (f32, f32),
    }

    pub(super) const CANCELLED: &str = "PRINT_CANCELLED";

    /// Installed printers, default printer first.
    #[cfg(not(target_os = "windows"))]
    pub(super) fn list_printers() -> Result<Vec<String>, String> {
        Err("Direct printing is only supported on Windows.".to_owned())
    }

    #[cfg(not(target_os = "windows"))]
    pub(super) fn print(
        _job: &Job,
        _render: impl FnMut(usize, f32) -> Result<Bitmap, String>,
        _progress: impl FnMut(usize, usize),
    ) -> Result<(), String> {
        Err("Direct printing is only supported on Windows.".to_owned())
    }

    #[cfg(target_os = "windows")]
    pub(super) use gdi::{list_printers, print};

    #[cfg(target_os = "windows")]
    mod gdi {
        use super::{Bitmap, CANCELLED, Job, Paper, SAFE_MARGIN_MM};
        use std::ffi::c_void;
        use std::ptr::{null, null_mut};

        type Handle = *mut c_void;

        #[repr(C)]
        struct PrinterInfo4 {
            printer_name: *mut u16,
            server_name: *mut u16,
            attributes: u32,
        }

        /// Leading part of DEVMODEW; the driver owns the rest of the buffer.
        #[repr(C)]
        struct DevModeHead {
            device_name: [u16; 32],
            spec_version: u16,
            driver_version: u16,
            size: u16,
            driver_extra: u16,
            fields: u32,
            orientation: i16,
            paper_size: i16,
            paper_length: i16,
            paper_width: i16,
            scale: i16,
            copies: i16,
            default_source: i16,
            print_quality: i16,
            color: i16,
            duplex: i16,
            y_resolution: i16,
            tt_option: i16,
            collate: i16,
        }

        #[repr(C)]
        struct DocInfo {
            size: i32,
            doc_name: *const u16,
            output: *const u16,
            datatype: *const u16,
            fw_type: u32,
        }

        #[repr(C)]
        struct BitmapInfoHeader {
            size: u32,
            width: i32,
            height: i32,
            planes: u16,
            bit_count: u16,
            compression: u32,
            size_image: u32,
            x_pels_per_meter: i32,
            y_pels_per_meter: i32,
            clr_used: u32,
            clr_important: u32,
        }

        #[link(name = "winspool")]
        unsafe extern "system" {
            fn EnumPrintersW(
                flags: u32,
                name: *const u16,
                level: u32,
                buffer: *mut u8,
                size: u32,
                needed: *mut u32,
                returned: *mut u32,
            ) -> i32;
            fn GetDefaultPrinterW(buffer: *mut u16, length: *mut u32) -> i32;
            fn OpenPrinterW(name: *const u16, printer: *mut Handle, defaults: *const c_void)
            -> i32;
            fn ClosePrinter(printer: Handle) -> i32;
            fn DocumentPropertiesW(
                window: Handle,
                printer: Handle,
                device: *const u16,
                output: *mut c_void,
                input: *const c_void,
                mode: u32,
            ) -> i32;
        }

        #[link(name = "gdi32")]
        unsafe extern "system" {
            fn CreateDCW(
                driver: *const u16,
                device: *const u16,
                port: *const u16,
                devmode: *const c_void,
            ) -> Handle;
            fn DeleteDC(dc: Handle) -> i32;
            fn GetDeviceCaps(dc: Handle, index: i32) -> i32;
            fn StartDocW(dc: Handle, info: *const DocInfo) -> i32;
            fn EndDoc(dc: Handle) -> i32;
            fn AbortDoc(dc: Handle) -> i32;
            fn StartPage(dc: Handle) -> i32;
            fn EndPage(dc: Handle) -> i32;
            fn SetStretchBltMode(dc: Handle, mode: i32) -> i32;
            fn SetBrushOrgEx(dc: Handle, x: i32, y: i32, previous: *mut c_void) -> i32;
            fn StretchDIBits(
                dc: Handle,
                x_dest: i32,
                y_dest: i32,
                dest_width: i32,
                dest_height: i32,
                x_src: i32,
                y_src: i32,
                src_width: i32,
                src_height: i32,
                bits: *const c_void,
                info: *const BitmapInfoHeader,
                usage: u32,
                rop: u32,
            ) -> i32;
        }

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLastError() -> u32;
        }

        fn wide(text: &str) -> Vec<u16> {
            text.encode_utf16().chain(std::iter::once(0)).collect()
        }

        unsafe fn from_wide(pointer: *const u16) -> String {
            if pointer.is_null() {
                return String::new();
            }
            let mut length = 0;
            while unsafe { *pointer.add(length) } != 0 {
                length += 1;
            }
            String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(pointer, length) })
        }

        fn default_printer() -> Option<String> {
            let mut length = 0u32;
            unsafe { GetDefaultPrinterW(null_mut(), &mut length) };
            if length == 0 {
                return None;
            }
            let mut buffer = vec![0u16; length as usize];
            if unsafe { GetDefaultPrinterW(buffer.as_mut_ptr(), &mut length) } == 0 {
                return None;
            }
            Some(unsafe { from_wide(buffer.as_ptr()) })
        }

        pub(in super::super) fn list_printers() -> Result<Vec<String>, String> {
            const LOCAL_AND_CONNECTIONS: u32 = 0x2 | 0x4;
            let (mut needed, mut count) = (0u32, 0u32);
            unsafe {
                EnumPrintersW(
                    LOCAL_AND_CONNECTIONS,
                    null(),
                    4,
                    null_mut(),
                    0,
                    &mut needed,
                    &mut count,
                )
            };
            if needed == 0 {
                return Ok(Vec::new());
            }
            // u64 storage keeps the returned structures correctly aligned.
            let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
            let ok = unsafe {
                EnumPrintersW(
                    LOCAL_AND_CONNECTIONS,
                    null(),
                    4,
                    buffer.as_mut_ptr().cast(),
                    needed,
                    &mut needed,
                    &mut count,
                )
            };
            if ok == 0 {
                return Err(format!(
                    "Could not list printers (Windows error {}).",
                    unsafe { GetLastError() }
                ));
            }
            let entries = unsafe {
                std::slice::from_raw_parts(buffer.as_ptr().cast::<PrinterInfo4>(), count as usize)
            };
            let mut names: Vec<String> = entries
                .iter()
                .map(|entry| unsafe { from_wide(entry.printer_name) })
                .collect();
            if let Some(default) = default_printer() {
                if let Some(index) = names.iter().position(|name| *name == default) {
                    let name = names.remove(index);
                    names.insert(0, name);
                }
            }
            Ok(names)
        }

        /// The driver's DEVMODE with paper, orientation and colour applied.
        fn device_mode(job: &Job, name: &[u16]) -> Result<Vec<u64>, String> {
            const OUT: u32 = 2;
            const IN: u32 = 8;
            let mut printer: Handle = null_mut();
            if unsafe { OpenPrinterW(name.as_ptr(), &mut printer, null()) } == 0 {
                return Err(format!("Could not open printer \"{}\".", job.printer));
            }
            let result = (|| {
                let size = unsafe {
                    DocumentPropertiesW(null_mut(), printer, name.as_ptr(), null_mut(), null(), 0)
                };
                if size < size_of::<DevModeHead>() as i32 {
                    return Err("The printer driver returned no settings.".to_owned());
                }
                let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
                let pointer: *mut c_void = buffer.as_mut_ptr().cast();
                if unsafe {
                    DocumentPropertiesW(null_mut(), printer, name.as_ptr(), pointer, null(), OUT)
                } < 0
                {
                    return Err("Could not read the printer settings.".to_owned());
                }

                let head = unsafe { &mut *pointer.cast::<DevModeHead>() };
                // orientation | paper size | copies | colour
                head.fields |= 0x1 | 0x2 | 0x100 | 0x800;
                // A custom length or width would override the paper size.
                head.fields &= !(0x4 | 0x8);
                head.orientation = if job.landscape { 2 } else { 1 };
                head.paper_size = match job.paper {
                    Paper::A4 => 9,
                    Paper::A5 => 11,
                    Paper::Letter => 1,
                };
                head.copies = 1; // copies are looped below so every driver honours them
                head.color = if job.color { 2 } else { 1 };

                // Let the driver validate and merge the changes.
                if unsafe {
                    DocumentPropertiesW(
                        null_mut(),
                        printer,
                        name.as_ptr(),
                        pointer,
                        pointer,
                        IN | OUT,
                    )
                } < 0
                {
                    return Err("The printer rejected these settings.".to_owned());
                }
                Ok(buffer)
            })();
            unsafe { ClosePrinter(printer) };
            result
        }

        struct DeviceContext(Handle);

        impl Drop for DeviceContext {
            fn drop(&mut self) {
                unsafe { DeleteDC(self.0) };
            }
        }

        pub(in super::super) fn print(
            job: &Job,
            mut render: impl FnMut(usize, f32) -> Result<Bitmap, String>,
            mut progress: impl FnMut(usize, usize),
        ) -> Result<(), String> {
            let name = wide(&job.printer);
            let mode = device_mode(job, &name)?;
            let dc = unsafe { CreateDCW(null(), name.as_ptr(), null(), mode.as_ptr().cast()) };
            if dc.is_null() {
                return Err(format!("Could not connect to \"{}\".", job.printer));
            }
            let dc = DeviceContext(dc);

            let title = wide(&job.document_name);
            let info = DocInfo {
                size: size_of::<DocInfo>() as i32,
                doc_name: title.as_ptr(),
                output: null(),
                datatype: null(),
                fw_type: 0,
            };
            if unsafe { StartDocW(dc.0, &info) } <= 0 {
                // "Microsoft Print to PDF" lands here when its Save dialog is cancelled.
                let code = unsafe { GetLastError() };
                return Err(if code == 1223 {
                    CANCELLED.to_owned()
                } else {
                    format!("Windows could not start the print job (error {code}).")
                });
            }

            let result = draw_pages(dc.0, job, &mut render, &mut progress);
            match &result {
                Ok(()) => {
                    if unsafe { EndDoc(dc.0) } <= 0 {
                        return Err("The print job could not be completed.".to_owned());
                    }
                }
                Err(_) => {
                    unsafe { AbortDoc(dc.0) };
                }
            }
            result
        }

        fn draw_pages(
            dc: Handle,
            job: &Job,
            render: &mut impl FnMut(usize, f32) -> Result<Bitmap, String>,
            progress: &mut impl FnMut(usize, usize),
        ) -> Result<(), String> {
            let caps = |index| unsafe { GetDeviceCaps(dc, index) };
            let (area_w, area_h) = (caps(8), caps(10)); // printable pixels
            let (dpi_x, dpi_y) = (caps(88) as f32, caps(90) as f32);
            let (sheet_w, sheet_h) = (caps(110), caps(111));
            let (offset_x, offset_y) = (caps(112), caps(113));
            if area_w <= 0 || area_h <= 0 || dpi_x <= 0.0 || dpi_y <= 0.0 {
                return Err("The printer reported an invalid page size.".to_owned());
            }

            // Usable rectangle, relative to the printable origin.
            let margin_x = (SAFE_MARGIN_MM / 25.4 * dpi_x) as i32;
            let margin_y = (SAFE_MARGIN_MM / 25.4 * dpi_y) as i32;
            let left = (margin_x - offset_x).max(0);
            let top = (margin_y - offset_y).max(0);
            let right = (sheet_w - margin_x - offset_x).min(area_w);
            let bottom = (sheet_h - margin_y - offset_y).min(area_h);
            let (usable_w, usable_h) = ((right - left).max(1), (bottom - top).max(1));

            let total = job.pages.len() * job.copies.max(1) as usize;
            let mut done = 0;
            for _ in 0..job.copies.max(1) {
                for &index in &job.pages {
                    progress(done + 1, total);
                    let mut page = render(index, dpi_x.min(300.0))?;
                    for pixel in page.rgba.chunks_exact_mut(4) {
                        pixel.swap(0, 2); // RGBA -> BGRA
                    }

                    // Fit the whole page inside the usable rectangle.
                    let natural_w = page.points.0 / 72.0 * dpi_x;
                    let natural_h = page.points.1 / 72.0 * dpi_y;
                    let scale = (usable_w as f32 / natural_w).min(usable_h as f32 / natural_h);
                    let width = (natural_w * scale) as i32;
                    let height = (natural_h * scale) as i32;
                    let x = left + (usable_w - width) / 2;
                    let y = top + (usable_h - height) / 2;

                    let header = BitmapInfoHeader {
                        size: size_of::<BitmapInfoHeader>() as u32,
                        width: page.width as i32,
                        height: -(page.height as i32), // top-down
                        planes: 1,
                        bit_count: 32,
                        compression: 0,
                        size_image: 0,
                        x_pels_per_meter: 0,
                        y_pels_per_meter: 0,
                        clr_used: 0,
                        clr_important: 0,
                    };

                    if unsafe { StartPage(dc) } <= 0 {
                        return Err("The printer could not start a page.".to_owned());
                    }
                    let drawn = unsafe {
                        SetStretchBltMode(dc, 4); // HALFTONE
                        SetBrushOrgEx(dc, 0, 0, null_mut());
                        StretchDIBits(
                            dc,
                            x,
                            y,
                            width,
                            height,
                            0,
                            0,
                            page.width as i32,
                            page.height as i32,
                            page.rgba.as_ptr().cast(),
                            &header,
                            0,
                            0x00CC_0020, // SRCCOPY
                        )
                    };
                    if drawn <= 0 {
                        return Err("The printer could not draw the page.".to_owned());
                    }
                    if unsafe { EndPage(dc) } <= 0 {
                        return Err("The printer could not finish a page.".to_owned());
                    }
                    done += 1;
                }
            }
            Ok(())
        }
    }
}

/// Icon geometry from Lucide (https://lucide.dev), ISC License, 24 x 24 grid.
/// Stored as polylines so no icon font, SVG loader or extra crate is needed.
#[rustfmt::skip]
mod icons {
    pub(super) type Icon = &'static [&'static [(f32, f32)]];
    pub(super) const HAND: Icon = &[
        &[(18.0, 11.0), (18.0, 6.0), (17.93, 5.48), (17.73, 5.0), (17.41, 4.59), (17.0, 4.27), (16.52, 4.07), (16.0, 4.0), (15.48, 4.07), (15.0, 4.27), (14.59, 4.59), (14.27, 5.0), (14.07, 5.48), (14.0, 6.0)],
        &[(14.0, 10.0), (14.0, 4.0), (13.93, 3.48), (13.73, 3.0), (13.41, 2.59), (13.0, 2.27), (12.52, 2.07), (12.0, 2.0), (11.48, 2.07), (11.0, 2.27), (10.59, 2.59), (10.27, 3.0), (10.07, 3.48), (10.0, 4.0), (10.0, 6.0)],
        &[(10.0, 10.5), (10.0, 6.0), (9.93, 5.48), (9.73, 5.0), (9.41, 4.59), (9.0, 4.27), (8.52, 4.07), (8.0, 4.0), (7.48, 4.07), (7.0, 4.27), (6.59, 4.59), (6.27, 5.0), (6.07, 5.48), (6.0, 6.0), (6.0, 14.0)],
        &[(18.0, 8.0), (18.08, 7.44), (18.32, 6.92), (18.69, 6.49), (19.17, 6.18), (19.72, 6.02), (20.28, 6.02), (20.83, 6.18), (21.31, 6.49), (21.68, 6.92), (21.92, 7.44), (22.0, 8.0), (22.0, 14.0), (21.73, 16.07), (20.93, 18.0), (19.66, 19.66), (18.0, 20.93), (16.07, 21.73), (14.0, 22.0), (12.0, 22.0), (11.0, 21.96), (10.09, 21.84), (9.27, 21.65), (8.51, 21.39), (7.82, 21.05), (7.18, 20.65), (6.58, 20.19), (6.01, 19.66), (2.41, 16.06), (2.08, 15.55), (1.91, 14.97), (1.93, 14.36), (2.12, 13.79), (2.48, 13.3), (2.97, 12.95), (3.55, 12.75), (4.15, 12.74), (4.73, 12.9), (5.24, 13.24), (7.0, 15.0)],
    ];
    pub(super) const PLUS: Icon = &[
        &[(5.0, 12.0), (19.0, 12.0)],
        &[(12.0, 5.0), (12.0, 19.0)],
    ];
    pub(super) const MINUS: Icon = &[
        &[(5.0, 12.0), (19.0, 12.0)],
    ];
    pub(super) const PRINTER: Icon = &[
        &[(6.0, 18.0), (4.0, 18.0), (3.48, 17.93), (3.0, 17.73), (2.59, 17.41), (2.27, 17.0), (2.07, 16.52), (2.0, 16.0), (2.0, 11.0), (2.07, 10.48), (2.27, 10.0), (2.59, 9.59), (3.0, 9.27), (3.48, 9.07), (4.0, 9.0), (20.0, 9.0), (20.52, 9.07), (21.0, 9.27), (21.41, 9.59), (21.73, 10.0), (21.93, 10.48), (22.0, 11.0), (22.0, 16.0), (21.93, 16.52), (21.73, 17.0), (21.41, 17.41), (21.0, 17.73), (20.52, 17.93), (20.0, 18.0), (18.0, 18.0)],
        &[(6.0, 9.0), (6.0, 3.0), (6.03, 2.74), (6.13, 2.5), (6.29, 2.29), (6.5, 2.13), (6.74, 2.03), (7.0, 2.0), (17.0, 2.0), (17.26, 2.03), (17.5, 2.13), (17.71, 2.29), (17.87, 2.5), (17.97, 2.74), (18.0, 3.0), (18.0, 9.0)],
        &[(7.0, 14.0), (17.0, 14.0), (17.26, 14.03), (17.5, 14.13), (17.71, 14.29), (17.87, 14.5), (17.97, 14.74), (18.0, 15.0), (18.0, 21.0), (17.97, 21.26), (17.87, 21.5), (17.71, 21.71), (17.5, 21.87), (17.26, 21.97), (17.0, 22.0), (7.0, 22.0), (6.74, 21.97), (6.5, 21.87), (6.29, 21.71), (6.13, 21.5), (6.03, 21.26), (6.0, 21.0), (6.0, 15.0), (6.03, 14.74), (6.13, 14.5), (6.29, 14.29), (6.5, 14.13), (6.74, 14.03), (7.0, 14.0), (7.0, 14.0)],
    ];
    pub(super) const CLOSE: Icon = &[
        &[(18.0, 6.0), (6.0, 18.0)],
        &[(6.0, 6.0), (18.0, 18.0)],
    ];
    pub(super) const FILE_TEXT: Icon = &[
        &[(15.0, 2.0), (6.0, 2.0), (5.48, 2.07), (5.0, 2.27), (4.59, 2.59), (4.27, 3.0), (4.07, 3.48), (4.0, 4.0), (4.0, 20.0), (4.07, 20.52), (4.27, 21.0), (4.59, 21.41), (5.0, 21.73), (5.48, 21.93), (6.0, 22.0), (18.0, 22.0), (18.52, 21.93), (19.0, 21.73), (19.41, 21.41), (19.73, 21.0), (19.93, 20.52), (20.0, 20.0), (20.0, 7.0), (15.0, 2.0)],
        &[(14.0, 2.0), (14.0, 6.0), (14.07, 6.52), (14.27, 7.0), (14.59, 7.41), (15.0, 7.73), (15.48, 7.93), (16.0, 8.0), (20.0, 8.0)],
        &[(10.0, 9.0), (8.0, 9.0)],
        &[(16.0, 13.0), (8.0, 13.0)],
        &[(16.0, 17.0), (8.0, 17.0)],
    ];
    pub(super) const SHEET: Icon = &[
        &[(15.0, 2.0), (6.0, 2.0), (5.48, 2.07), (5.0, 2.27), (4.59, 2.59), (4.27, 3.0), (4.07, 3.48), (4.0, 4.0), (4.0, 20.0), (4.07, 20.52), (4.27, 21.0), (4.59, 21.41), (5.0, 21.73), (5.48, 21.93), (6.0, 22.0), (18.0, 22.0), (18.52, 21.93), (19.0, 21.73), (19.41, 21.41), (19.73, 21.0), (19.93, 20.52), (20.0, 20.0), (20.0, 7.0), (15.0, 2.0)],
        &[(14.0, 2.0), (14.0, 6.0), (14.07, 6.52), (14.27, 7.0), (14.59, 7.41), (15.0, 7.73), (15.48, 7.93), (16.0, 8.0), (20.0, 8.0)],
        &[(8.0, 13.0), (10.0, 13.0)],
        &[(14.0, 13.0), (16.0, 13.0)],
        &[(8.0, 17.0), (10.0, 17.0)],
        &[(14.0, 17.0), (16.0, 17.0)],
    ];
    pub(super) const LEFT: Icon = &[
        &[(15.0, 18.0), (9.0, 12.0), (15.0, 6.0)],
    ];
    pub(super) const RIGHT: Icon = &[
        &[(9.0, 18.0), (15.0, 12.0), (9.0, 6.0)],
    ];
    pub(super) const FIT_PAGE: Icon = &[
        &[(8.0, 3.0), (5.0, 3.0), (4.48, 3.07), (4.0, 3.27), (3.59, 3.59), (3.27, 4.0), (3.07, 4.48), (3.0, 5.0), (3.0, 8.0)],
        &[(21.0, 8.0), (21.0, 5.0), (20.93, 4.48), (20.73, 4.0), (20.41, 3.59), (20.0, 3.27), (19.52, 3.07), (19.0, 3.0), (16.0, 3.0)],
        &[(3.0, 16.0), (3.0, 19.0), (3.07, 19.52), (3.27, 20.0), (3.59, 20.41), (4.0, 20.73), (4.48, 20.93), (5.0, 21.0), (8.0, 21.0)],
        &[(16.0, 21.0), (19.0, 21.0), (19.52, 20.93), (20.0, 20.73), (20.41, 20.41), (20.73, 20.0), (20.93, 19.52), (21.0, 19.0), (21.0, 16.0)],
    ];
    pub(super) const FIT_WIDTH: Icon = &[
        &[(18.0, 8.0), (22.0, 12.0), (18.0, 16.0)],
        &[(2.0, 12.0), (22.0, 12.0)],
        &[(6.0, 8.0), (2.0, 12.0), (6.0, 16.0)],
    ];
    pub(super) const CHECK: Icon = &[
        &[(20.0, 6.0), (9.0, 17.0), (4.0, 12.0)],
    ];
    pub(super) const ALERT: Icon = &[
        &[(21.73, 18.0), (13.73, 4.0), (13.36, 3.53), (12.86, 3.19), (12.29, 3.01), (11.69, 3.01), (11.12, 3.19), (10.62, 3.53), (10.25, 4.0), (2.25, 18.0), (2.03, 18.56), (1.99, 19.15), (2.12, 19.74), (2.42, 20.26), (2.87, 20.66), (3.41, 20.92), (4.0, 21.0), (20.0, 21.0), (20.59, 20.91), (21.13, 20.65), (21.56, 20.25), (21.86, 19.73), (21.99, 19.15), (21.95, 18.55), (21.73, 18.0)],
        &[(12.0, 9.0), (12.0, 13.0)],
        &[(12.0, 17.0), (12.01, 17.0)],
    ];
}

#[cfg(test)]
mod tests {
    use super::parse_range;

    #[test]
    fn page_ranges() {
        assert_eq!(parse_range("1-3, 5", 6), Some(vec![0, 1, 2, 4]));
        assert_eq!(parse_range("2,2", 3), Some(vec![1]));
        assert_eq!(parse_range("", 3), None);
        assert_eq!(parse_range("0", 3), None);
        assert_eq!(parse_range("3-1", 3), None);
        assert_eq!(parse_range("4", 3), None);
        assert_eq!(parse_range("a", 3), None);
    }
}

#[cfg(test)]
pub(crate) fn verify_preview(path: &Path) {
    verify_pages(path, 1)
}
#[cfg(test)]
pub(super) fn verify_pages(path: &Path, pages: usize) {
    let (tx, rx) = std::sync::mpsc::channel();
    let (events, out) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(move || render_worker(&egui::Context::default(), path, &rx, &events).unwrap());
        assert!(matches!(out.recv().unwrap(),RenderEvent::Sizes(s) if s.len()==pages));
        for index in 0..pages {
            tx.send(RenderRequest {
                index,
                thumbnail: false,
                scale: 1.,
            })
            .unwrap();
            let RenderEvent::Page { image, .. } = out.recv().unwrap() else {
                panic!("No preview")
            };
            if let Some(folder) = std::env::var_os("ASTER_RENDER_REVIEW") {
                let file = std::path::PathBuf::from(folder).join(format!(
                    "{}-{index}.png",
                    path.file_stem().unwrap().to_string_lossy()
                ));
                let raw: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                image::save_buffer(
                    file,
                    &raw,
                    image.size[0] as u32,
                    image.size[1] as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
            assert!(image.pixels.iter().filter(|p| p.r() < 200).count() > 1000);
        }
        drop(tx);
    });
}
