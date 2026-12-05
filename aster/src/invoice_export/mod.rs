pub(crate) mod amount_words;
pub(crate) mod cgst_sgst;
pub(crate) mod excel_pdf;
pub(crate) mod igst;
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
