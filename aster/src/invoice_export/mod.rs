pub(crate) mod amount_words;
pub(crate) mod cgst_sgst;
pub(crate) mod excel_pdf;
pub(crate) mod igst;
pub(crate) mod pdf_viewer;
mod sheet_pdf;
pub(crate) mod xlsx_template;

use std::path::{Path, PathBuf};

use crate::database::{GstType, InvoiceDocument};

pub(crate) fn create_cgst_sgst_xlsx(
    source: crate::database::SalesInvoiceDetail,
    template_path: &Path,
    output_path: &Path,
) -> Result<(), String> {
    let pdf_path = output_path.with_extension("pdf");
    if pdf_path.exists() {
        return Err("The staged PDF already exists.".into());
    }
    write_workbook(source.clone(), template_path, output_path)?;
    finish_pdf(
        &source,
        output_path,
        &pdf_path,
        excel_pdf::convert_xlsx_to_pdf,
    )
}

fn finish_pdf(
    source: &crate::database::SalesInvoiceDetail,
    xlsx: &Path,
    pdf: &Path,
    excel: impl FnOnce(&Path, &Path) -> Result<(), String>,
) -> Result<(), String> {
    if pdf.exists() {
        return Err("The staged PDF already exists.".into());
    }
    if let Err(_error) = excel(xlsx, pdf) {
        #[cfg(not(test))]
        crate::logging::log_message("INFO", &format!("Using workbook PDF renderer. {_error}"));
        // Only the staging file is eligible for replacement here.
        let bytes = sheet_pdf::render(source, xlsx)?;
        std::fs::write(pdf, bytes).map_err(|e| format!("Save invoice PDF: {e}"))?;
    }
    Ok(())
}

pub(crate) fn write_workbook(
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

    Ok(())
}

#[derive(Clone)]
pub(crate) struct InvoiceExportRequest {
    pub year: i32,
    pub recover_missing: bool,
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

    pub(crate) fn defer(&mut self) {
        if !self.running {
            self.retry_request = None;
        }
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
    let root = crate::storage::documents()?;
    Ok(paths_in(&root, year, invoice_no))
}

pub(crate) fn invoice_view_paths(
    year: i32,
    invoice_no: &str,
) -> Result<(PathBuf, PathBuf), String> {
    let current = invoice_file_paths(year, invoice_no)?;
    // Read older exports beside this executable without moving or replacing them.
    if !crate::storage::test_shop() && !current.0.try_exists().map_err(|e| e.to_string())? {
        if let Some(parent) = std::env::current_exe()
            .ok()
            .as_deref()
            .and_then(Path::parent)
        {
            let legacy = paths_in(parent, year, invoice_no);
            if legacy.0.is_file() {
                return Ok(legacy);
            }
        }
    }
    Ok(current)
}

fn paths_in(root: &Path, year: i32, invoice_no: &str) -> (PathBuf, PathBuf) {
    let year_folder = format!("{year}-{:02}", (year + 1) % 100);
    let filename = safe_invoice_filename(invoice_no);
    let base = root.join(year_folder).join("invoices");
    (
        base.join("Pdf").join(format!("{filename}.pdf")),
        base.join("xlsx").join(format!("{filename}.xlsx")),
    )
}

pub(crate) fn open_invoice_file(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("Invoice file was not found: {}", path.display()));
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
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

    let template = prepare_templates(&staging)?;
    let result = create_cgst_sgst_xlsx(request.invoice, &template, &staged_xlsx);
    for name in ["cgst_sgst_template.xlsx", "igst_invoice_final.xlsx"] {
        let _ = std::fs::remove_file(staging.join(name));
    }
    result?;
    if !staged_pdf.is_file() || !staged_xlsx.is_file() {
        return Err("The invoice exporter did not create both Excel and PDF files.".to_owned());
    }

    publish_documents(
        &staged_xlsx,
        &staged_pdf,
        &xlsx_output,
        &pdf_output,
        request.recover_missing,
    )?;
    let _ = std::fs::remove_dir(&staging);

    Ok(format!("PDF ready for invoice {filename}."))
}

fn prepare_templates(staging: &Path) -> Result<PathBuf, String> {
    for (name, data) in [
        (
            "cgst_sgst_template.xlsx",
            include_bytes!("../../invoice_templates/cgst_sgst_template.xlsx").as_slice(),
        ),
        (
            "igst_invoice_final.xlsx",
            include_bytes!("../../invoice_templates/igst_invoice_final.xlsx").as_slice(),
        ),
    ] {
        std::fs::write(staging.join(name), data)
            .map_err(|e| format!("Prepare invoice template: {e}"))?;
    }
    Ok(staging.join("cgst_sgst_template.xlsx"))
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
    // Rename replaces atomically on Windows. Never delete a valid copy first.
    std::fs::rename(source, destination)
        .map_err(|error| format!("Move generated invoice file into place: {error}"))
}

fn publish_documents(
    staged_xlsx: &Path,
    staged_pdf: &Path,
    xlsx_output: &Path,
    pdf_output: &Path,
    recover_missing: bool,
) -> Result<(), String> {
    if recover_missing {
        if pdf_output.try_exists().map_err(|e| e.to_string())? {
            return Err("A PDF already exists. Reopen the invoice to view it.".into());
        }
        if xlsx_output.try_exists().map_err(|e| e.to_string())? {
            std::fs::remove_file(staged_xlsx).map_err(|e| e.to_string())?;
        } else {
            replace_file(staged_xlsx, xlsx_output)?;
        }
    } else {
        replace_file(staged_xlsx, xlsx_output)?;
    }
    replace_file(staged_pdf, pdf_output)?;
    Ok(())
}

#[test]
fn recovery_keeps_existing_documents() {
    use std::fs;
    let base = std::env::temp_dir().join(format!(
        "aster-recovery-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&base).unwrap();
    let [book, pdf, new_book, new_pdf] =
        ["original.xlsx", "original.pdf", "stage.xlsx", "stage.pdf"].map(|file| base.join(file));
    fs::write(&book, b"original").unwrap();
    fs::write(&new_book, b"new").unwrap();
    fs::write(&new_pdf, b"preview").unwrap();
    publish_documents(&new_book, &new_pdf, &book, &pdf, true).unwrap();
    fs::write(&new_book, b"changed").unwrap();
    fs::write(&new_pdf, b"changed").unwrap();
    assert!(publish_documents(&new_book, &new_pdf, &book, &pdf, true).is_err());
    assert_eq!(fs::read(&book).unwrap(), b"original");
    assert_eq!(fs::read(&pdf).unwrap(), b"preview");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn standalone_templates_and_paths() {
    let dir = std::env::temp_dir().join(format!("aster-templates-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let local = prepare_templates(&dir).unwrap();
    for path in [local, dir.join("igst_invoice_final.xlsx")] {
        assert!(
            xlsx_template::read_invoice_sheet(&path)
                .unwrap()
                .contains("worksheet")
        );
        std::fs::remove_file(path).unwrap();
    }
    let (pdf, book) = paths_in(&dir, 2026, "A/123");
    assert_eq!(pdf, dir.join("2026-27/invoices/Pdf/A_123.pdf"));
    assert_eq!(book, dir.join("2026-27/invoices/xlsx/A_123.xlsx"));
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn without_printers_both_templates_render_without_touching_workbook() {
    use crate::database::{SalesInvoiceBatchDetail, SalesInvoiceDetail, SalesInvoiceItemDetail};
    let dir = std::env::temp_dir().join(format!(
        "aster-printless-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let template = prepare_templates(&dir).unwrap();
    for (intra, count) in [(true, 1), (false, 1), (true, 15), (false, 8)] {
        let item = SalesInvoiceItemDetail {
            line_no: 1,
            product_name: "Sample product 500 mg".into(),
            unit: "Box".into(),
            hsn: "3004".into(),
            quantity_milli: 3000,
            rate_paise: 15000,
            gst_basis_points: 1800,
            taxable_paise: 45000,
            cgst_paise: if intra { 4050 } else { 0 },
            sgst_paise: if intra { 4050 } else { 0 },
            igst_paise: if intra { 0 } else { 8100 },
            paid_batches: vec![SalesInvoiceBatchDetail {
                quantity_milli: 3000,
                batch_no: "B-001".into(),
                expiry_date: "2042-03-31".into(),
                mrp_paise: 19900,
            }],
            ..Default::default()
        };
        let sale = SalesInvoiceDetail {
            invoice_no: "TEST-01".into(),
            invoice_date: "2040-04-02".into(),
            seller_state_code: "33".into(),
            customer_state_code: if intra { "33" } else { "32" }.into(),
            customer_name: "Sample Pharmacy & Co.".into(),
            customer_address_line1: "12 Market Street".into(),
            taxable_paise: item.taxable_paise * count,
            cgst_paise: item.cgst_paise * count,
            sgst_paise: item.sgst_paise * count,
            igst_paise: item.igst_paise * count,
            total_paise: 53100 * count,
            items: vec![item; count as usize],
            ..Default::default()
        };
        let file = dir.join(format!("preview-{intra}-{count}.xlsx"));
        write_workbook(sale.clone(), &template, &file).unwrap();
        let before = std::fs::read(&file).unwrap();
        let pdf = file.with_extension("pdf");
        finish_pdf(&sale, &file, &pdf, |_, path| {
            std::fs::write(path, b"partial").unwrap();
            Err("No printers are installed.".into())
        })
        .unwrap();
        assert_eq!(before, std::fs::read(&file).unwrap());
        assert!(finish_pdf(&sale, &file, &pdf, |_, _| panic!()).is_err());
        pdf_viewer::verify_pages(&pdf, if count > 7 { 2 } else { 1 });
    }
    std::fs::remove_dir_all(dir).unwrap();
}
