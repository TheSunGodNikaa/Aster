pub(crate) mod amount_words;
pub(crate) mod cgst_sgst;
pub(crate) mod excel_pdf;
pub(crate) mod xlsx_template;

use std::path::Path;

pub(crate) fn create_cgst_sgst_xlsx(
    source: crate::database::SalesInvoiceDetail,
    template_path: &Path,
    output_path: &Path,
) -> Result<(), String> {
    let document = crate::database::InvoiceDocument::from_sales_invoice_detail(source)?;

    let invoice = cgst_sgst::prepare_invoice(&document)?;

    let xml = xlsx_template::read_invoice_sheet(template_path)?;

    let updated_xml = cgst_sgst::fill_invoice_sheet(xml, &invoice)?;
    let laid_out_xml = xlsx_template::apply_invoice_layout(&updated_xml, invoice.lines.len())?;

    xlsx_template::write_invoice_copy(template_path, output_path, &laid_out_xml)?;

    // The UI already calls this export function. Generate the companion PDF
    // here as well so PDF creation cannot be accidentally skipped by the caller.
    let pdf_path = output_path.with_extension("pdf");
    if pdf_path.exists() {
        std::fs::remove_file(&pdf_path)
            .map_err(|error| format!("Could not replace the previous invoice PDF: {error}"))?;
    }
    excel_pdf::convert_xlsx_to_pdf(output_path, &pdf_path)?;

    Ok(())
}
