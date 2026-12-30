mod scrolling;
use eframe::egui::{self, Id};

use crate::{
    database::Database,
    date::local_date,
    screens::{self, WorkspacePage},
    theme,
};

const BACKGROUND_PNG: &[u8] = include_bytes!("../assets/aster-background.png");
const LOGO_PNG: &[u8] = include_bytes!("../assets/Aster-logo.png");

/// Smallest size the main workspace can be shrunk to before the layout breaks.
pub(crate) const MAIN_MIN_SIZE: [f32; 2] = [1100.0, 680.0];

#[derive(Clone)]
pub(crate) enum Stage {
    SelectYearAndDate,
    FirstRunSetup,
    Setup,
    Login,
    Main,
    RestoreComplete(String),
    Error(String),
}

pub(crate) struct AsterApp {
    pub(crate) db: Option<Database>,
    pub(crate) notification_center: crate::notifications::NotificationCenter,
    pub(crate) stage: Stage,
    pub(crate) background: Option<egui::TextureHandle>,
    pub(crate) background_error: Option<String>,
    pub(crate) financial_years: Vec<i32>,
    pub(crate) selected_year: i32,
    pub(crate) date_text: String,
    pub(crate) username: String,
    pub(crate) password: String,
    pub(crate) confirm_password: String,
    pub(crate) current_user: String,
    pub(crate) message: String,
    pub(crate) workspace_page: WorkspacePage,
    pub(crate) open_pages: Vec<WorkspacePage>,
    pub(crate) sidebar_collapsed: bool,
    pub(crate) display_name: String,
    pub(crate) profile_email: String,
    pub(crate) profile_message: String,
    pub(crate) updater: crate::updater::Updater,
    pub(crate) invoice_export: crate::invoice_export::InvoiceExportManager,
    pub(crate) pdf_viewer: crate::invoice_export::pdf_viewer::PdfViewer,
    pub(crate) document_viewer: crate::document_viewer::DocumentViewer,
    pub(crate) current_password: String,
    pub(crate) new_password: String,
    pub(crate) confirm_new_password: String,
    pub(crate) preferences: crate::preferences::Preferences,
    pub(crate) pending_center: u8,
    pub(crate) layout_ready: bool,
    pub(crate) logo: Option<egui::TextureHandle>,
}

impl AsterApp {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::set_light_theme(&cc.egui_ctx);
        let (year, month, day) = local_date();
        let current_start = if month >= 4 { year } else { year - 1 };
        let (db, years, stage) = match Database::open() {
            Ok(db) => match db.has_users() {
                Ok(has_users) => (
                    Some(db),
                    Vec::new(),
                    if has_users {
                        Stage::Login
                    } else {
                        Stage::FirstRunSetup
                    },
                ),
                Err(error) => {
                    crate::logging::log_message("ERROR", &error);
                    (None, Vec::new(), Stage::Error(error))
                }
            },
            Err(error) => {
                crate::logging::log_message("ERROR", &error);
                (None, Vec::new(), Stage::Error(error))
            }
        };

        let (background, background_error) = match image::load_from_memory(BACKGROUND_PNG) {
            Ok(image) => {
                let image = image.to_rgba8();
                let size = [image.width() as usize, image.height() as usize];
                let color_image = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
                (
                    Some(cc.egui_ctx.load_texture(
                        "aster-background",
                        color_image,
                        egui::TextureOptions::LINEAR,
                    )),
                    None,
                )
            }
            Err(error) => {
                crate::logging::log_message(
                    "ERROR",
                    &format!("Could not load ASTER background: {error}"),
                );
                (None, Some(error.to_string()))
            }
        };

        Self {
            db,
            notification_center: crate::notifications::NotificationCenter::default(),
            stage,
            background,
            background_error,
            financial_years: years,
            selected_year: current_start,
            date_text: format!("{day:02}/{month:02}/{year}"),
            username: String::new(),
            password: String::new(),
            confirm_password: String::new(),
            current_user: String::new(),
            message: String::new(),
            workspace_page: WorkspacePage::Dashboard,
            open_pages: vec![WorkspacePage::Dashboard],
            sidebar_collapsed: false,
            display_name: String::new(),
            profile_email: String::new(),
            profile_message: String::new(),
            updater: Default::default(),
            invoice_export: crate::invoice_export::InvoiceExportManager::default(),
            pdf_viewer: crate::invoice_export::pdf_viewer::PdfViewer::default(),
            document_viewer: crate::document_viewer::DocumentViewer::default(),
            current_password: String::new(),
            new_password: String::new(),
            confirm_new_password: String::new(),
            preferences: crate::preferences::Preferences::load(),
            pending_center: 0,
            layout_ready: false,
            logo: image::load_from_memory(LOGO_PNG).ok().map(|img| {
                let img = img.to_rgba8();
                let size = [img.width() as usize, img.height() as usize];
                cc.egui_ctx.load_texture(
                    "aster-logo",
                    egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()),
                    egui::TextureOptions::LINEAR,
                )
            }),
        }
    }

    pub(crate) fn refresh_notifications(&mut self) {
        self.notification_center
            .refresh(self.db.as_ref(), &self.current_user);
    }

    pub(crate) fn open_page(&mut self, page: WorkspacePage) {
        self.workspace_page = page;
        if !self.open_pages.contains(&page) {
            self.open_pages.push(page);
        }
    }

    pub(crate) fn close_page(&mut self, page: WorkspacePage) {
        if page == WorkspacePage::Dashboard || self.open_pages.len() == 1 {
            return;
        }
        self.open_pages.retain(|open| *open != page);
        if self.workspace_page == page {
            self.workspace_page = *self.open_pages.last().unwrap_or(&WorkspacePage::Dashboard);
        }
    }

    pub(crate) fn set_stage(&mut self, stage: Stage, ctx: &egui::Context) {
        self.stage = stage;
        let title = match self.stage {
            Stage::SelectYearAndDate => "ASTER · Financial Year and Date",
            Stage::FirstRunSetup => "ASTER · Account Setup",
            Stage::Setup => "ASTER - Workspace setup",
            Stage::Login => "ASTER · Sign In",
            Stage::Main => {
                let now = ctx.input(|i| i.time);
                ctx.data_mut(|d| d.insert_temp(Id::unique("aster_main_entered_at"), now));
                "ASTER Billing · Workspace"
            }
            Stage::RestoreComplete(_) => {
                self.resize_small(ctx, "ASTER - Restore complete", [580., 360.]);
                return;
            }
            Stage::Error(_) => {
                self.resize_small(ctx, "ASTER · Startup Error", [540.0, 300.0]);
                return;
            }
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(crate::storage::title(title)));
    }

    fn resize_small(&mut self, ctx: &egui::Context, title: &str, size: [f32; 2]) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(false));
        // Reset the minimum first so a previous workspace minimum can't block shrinking.
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::Vec2::new(
            size[0], size[1],
        )));
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(crate::storage::title(title)));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::Vec2::new(
            size[0], size[1],
        )));
        // Centre once the new size has been applied (retried for a few frames).
        self.pending_center = 8;
        ctx.request_repaint();
    }
}

impl eframe::App for AsterApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        scrolling::collect(ctx, input, matches!(self.stage, Stage::Main | Stage::Setup));
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Sync design-system motion/density preferences for all screens.
        crate::theme::motion::set_context(
            ctx,
            self.preferences.reduced_motion,
            self.preferences.compact_density,
        );
        // The first stage never goes through set_stage, so size/centre it here.
        if !self.layout_ready {
            self.layout_ready = true;
            let stage = self.stage.clone();
            self.set_stage(stage, ctx);
        }
        if self.pending_center > 0 {
            self.pending_center -= 1;
            if let Some(command) = egui::ViewportCommand::center_on_screen(ctx) {
                ctx.send_viewport_cmd(command);
            }
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        scrolling::apply(ui.ctx(), self.preferences.reduced_motion);
        let previous = self.preferences;
        match self.stage.clone() {
            Stage::SelectYearAndDate => self.show_year_and_date(ui),
            Stage::FirstRunSetup => self.show_first_run_setup(ui),
            Stage::Login => self.show_login(ui),
            Stage::Setup => screens::company_settings::setup::show(ui, self),
            Stage::Main => self.show_main(ui),
            Stage::RestoreComplete(path) => {
                egui::CentralPanel::default().show(ui,|ui|{
                    ui.vertical_centered(|ui|{
                        ui.add_space(28.);
                        ui.heading("Restore complete");
                        ui.add_space(12.);
                        ui.label("Your session has ended. Reopen ASTER and sign in with the account saved in the backup.");
                        ui.add_space(14.);
                        ui.label("Safety backup of the previous data");
                        egui::ScrollArea::vertical().max_height(82.).show(ui,|ui|{
                            ui.add(egui::Label::new(&path).selectable(true).wrap());
                        });
                        ui.add_space(12.);
                        if ui.button("Copy backup path").clicked(){ui.ctx().copy_text(path.clone());}
                        if crate::widgets::button_primary(ui,"Close ASTER").clicked(){
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
            }
            Stage::Error(error) => screens::show_error(ui, &error),
        }
        if previous != self.preferences && matches!(self.stage, Stage::Main) {
            match self.preferences.save() {
                Ok(()) => self.notification_center.success_toast("Preferences saved."),
                Err(error) => self.notification_center.error_toast(format!(
                    "Applied for this session. Could not save preferences: {error}"
                )),
            }
            ui.ctx().request_repaint();
        }
    }
}
