pub(crate) mod amount_words;
pub(crate) mod cgst_sgst;
pub(crate) mod excel_pdf;
pub(crate) mod igst;
pub(crate) mod pdf_viewer;
pub(crate) mod xlsx_template;

use std::path::{Path, PathBuf};

use crate::database::{GstType, InvoiceDocument};

pub(crate) fn create_cgst_sgst_xlsx(
    source: crate::database::SalesInvoiceDetail,
    template_path: &Path,
    output_path: &Path,
) -> Result<(), String> {
    let document = InvoiceDocument::from_sales_invoice_detail(source)?;

    let (selected_template, laid_out_xml): (PathBuf, String) = match document.tax_mode {
        GstType::IntraState => {
            let invoice = cgst_sgst::prepare_invoice(&document)?;
            let xml = xlsx_template::read_invoice_sheet(template_path)?;
            let updated_xml = cgst_sgst::fill_invoice_sheet(xml, &invoice)?;
            let laid_out_xml =
                xlsx_template::apply_invoice_layout(&updated_xml, invoice.lines.len())?;
            (template_path.to_path_buf(), laid_out_xml)
        }
        GstType::InterState => {
            let template_directory = template_path
                .parent()
                .ok_or_else(|| "The invoice template folder could not be determined.".to_owned())?;
            let igst_template = template_directory.join("igst_invoice_final.xlsx");
            if !igst_template.is_file() {
                return Err(format!(
                    "The IGST invoice template was not found: {}",
                    igst_template.display()
                ));
            }

            let invoice = igst::prepare_invoice(&document)?;
            let xml = xlsx_template::read_invoice_sheet(&igst_template)?;
            let updated_xml = igst::fill_invoice_sheet(xml, &invoice)?;
            let laid_out_xml = igst::apply_invoice_layout(&updated_xml, invoice.lines.len())?;
            (igst_template, laid_out_xml)
        }
    };

    xlsx_template::write_invoice_copy(&selected_template, output_path, &laid_out_xml)?;

    // Keep the same proven Excel COM PDF conversion for both invoice types.
    let pdf_path = output_path.with_extension("pdf");
    if pdf_path.exists() {
        std::fs::remove_file(&pdf_path)
            .map_err(|error| format!("Could not replace the previous invoice PDF: {error}"))?;
    }
    excel_pdf::convert_xlsx_to_pdf(output_path, &pdf_path)?;

    Ok(())
}

#[derive(Clone)]
pub(crate) struct InvoiceExportRequest {
    pub year: i32,
    pub invoice: crate::database::SalesInvoiceDetail,
}

#[derive(Default)]
pub(crate) struct InvoiceExportManager {
    running: bool,
    receiver: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    retry_request: Option<InvoiceExportRequest>,
}

impl InvoiceExportManager {
    pub(crate) fn is_running(&self) -> bool {
        self.running
    }

    pub(crate) fn can_retry(&self) -> bool {
        !self.running && self.retry_request.is_some()
    }

    pub(crate) fn has_pending(&self) -> bool {
        self.running || self.retry_request.is_some()
    }

    pub(crate) fn start(&mut self, request: InvoiceExportRequest) {
        if self.running {
            return;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        self.running = true;
        self.retry_request = Some(request.clone());
        self.receiver = Some(receiver);
        std::thread::spawn(move || {
            let result = export_posted_invoice(request);
            let _ = sender.send(result);
        });
    }

    pub(crate) fn retry(&mut self) {
        if let Some(request) = self.retry_request.clone() {
            self.start(request);
        }
    }

    pub(crate) fn poll(&mut self) -> Option<Result<String, String>> {
        let result = self
            .receiver
            .as_ref()
            .and_then(|receiver| match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err(
                    "Invoice document generation stopped unexpectedly. You can retry it."
                        .to_owned(),
                )),
            });
        if let Some(result) = result.as_ref() {
            self.running = false;
            self.receiver = None;
            if result.is_ok() {
                self.retry_request = None;
            }
        }
        result
    }
}

pub(crate) fn invoice_file_paths(
    year: i32,
    invoice_no: &str,
) -> Result<(PathBuf, PathBuf), String> {
    let root = std::env::current_exe()
        .map_err(|error| format!("Locate ASTER executable: {error}"))?
        .parent()
        .ok_or_else(|| "ASTER executable folder could not be determined.".to_owned())?
        .to_path_buf();
    let year_folder = format!("{year}-{:02}", (year + 1) % 100);
    let filename = safe_invoice_filename(invoice_no);
    let base = root.join(year_folder).join("invoices");
    Ok((
        base.join("Pdf").join(format!("{filename}.pdf")),
        base.join("xlsx").join(format!("{filename}.xlsx")),
    ))
}

pub(crate) fn open_invoice_file(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("Invoice file was not found: {}", path.display()));
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .arg("/C")
            .arg("start")
            .arg("")
            .arg(path)
            .spawn()
            .map_err(|error| format!("Could not open invoice file: {error}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Err("Opening invoice files is currently supported on Windows only.".to_owned())
    }
}

fn export_posted_invoice(request: InvoiceExportRequest) -> Result<String, String> {
    let exe_dir = std::env::current_exe()
        .map_err(|error| format!("Locate ASTER executable: {error}"))?
        .parent()
        .ok_or_else(|| "ASTER executable folder could not be determined.".to_owned())?
        .to_path_buf();
    let template = resolve_invoice_template(&exe_dir)?;
    let (pdf_output, xlsx_output) = invoice_file_paths(request.year, &request.invoice.invoice_no)?;
    let invoice_dir = xlsx_output
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| "Invoice output folder could not be determined.".to_owned())?;
    let staging = invoice_dir.join(".staging");
    std::fs::create_dir_all(&staging)
        .map_err(|error| format!("Create invoice staging folder: {error}"))?;
    std::fs::create_dir_all(xlsx_output.parent().unwrap())
        .map_err(|error| format!("Create Excel invoice folder: {error}"))?;
    std::fs::create_dir_all(pdf_output.parent().unwrap())
        .map_err(|error| format!("Create PDF invoice folder: {error}"))?;

    let filename = safe_invoice_filename(&request.invoice.invoice_no);
    let staged_xlsx = staging.join(format!("{filename}.xlsx"));
    let staged_pdf = staging.join(format!("{filename}.pdf"));
    for path in [&staged_xlsx, &staged_pdf] {
        if path.exists() {
            std::fs::remove_file(path)
                .map_err(|error| format!("Clear previous staging file: {error}"))?;
        }
    }

    create_cgst_sgst_xlsx(request.invoice, &template, &staged_xlsx)?;
    if !staged_pdf.is_file() || !staged_xlsx.is_file() {
        return Err("The invoice exporter did not create both Excel and PDF files.".to_owned());
    }

    replace_file(&staged_xlsx, &xlsx_output)?;
    replace_file(&staged_pdf, &pdf_output)?;
    let _ = std::fs::remove_dir(&staging);

    Ok(format!("Excel and PDF saved for invoice {}", filename))
}

fn resolve_invoice_template(exe_dir: &Path) -> Result<PathBuf, String> {
    let mut candidates = vec![exe_dir.join("invoice_templates")];
    if let Some(parent) = exe_dir.parent() {
        candidates.push(parent.join("invoice_templates"));
        if let Some(project_root) = parent.parent() {
            candidates.push(project_root.join("invoice_templates"));
        }
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("invoice_templates"));
    if let Ok(current) = std::env::current_dir() {
        candidates.push(current.join("invoice_templates"));
    }
    candidates.dedup();
    for directory in candidates {
        let cgst = directory.join("cgst_sgst_template.xlsx");
        let igst = directory.join("igst_invoice_final.xlsx");
        if cgst.is_file() && igst.is_file() {
            return Ok(cgst);
        }
    }
    Err("Invoice templates were not found. Place cgst_sgst_template.xlsx and igst_invoice_final.xlsx in the invoice_templates folder beside Aster.exe (or the project folder while developing).".to_owned())
}

fn safe_invoice_filename(invoice_no: &str) -> String {
    invoice_no
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect()
}

fn replace_file(source: &Path, destination: &Path) -> Result<(), String> {
    if destination.exists() {
        std::fs::remove_file(destination)
            .map_err(|error| format!("Replace existing invoice file: {error}"))?;
    }
    std::fs::rename(source, destination)
        .map_err(|error| format!("Move generated invoice file into place: {error}"))
}
