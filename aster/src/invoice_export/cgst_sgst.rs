use crate::database::{GstType, InvoiceDocument, SalesInvoiceBatchDetail};

#[derive(Clone, Debug)]
pub(crate) struct CgstSgstInvoice {
    pub invoice_no: String,
    pub invoice_date: String,
    pub buyer_name: String,
    pub buyer_address: String,
    pub buyer_dl: String,
    pub buyer_gstin: String,
    pub buyer_email: String,
    pub buyer_phone: String,
    pub taxable_amount: String,
    pub cgst_amount: String,
    pub sgst_amount: String,
    pub total_amount: String,
    pub lines: Vec<CgstSgstLine>,
}

#[derive(Clone, Debug)]
pub(crate) struct CgstSgstLine {
    pub product_description: String,
    pub package: String,
    pub hsn: String,
    pub mrp: String,
    pub batch_no: String,
    pub expiry: String,
    pub quantity: String,
    pub free_quantity: String,
    pub rate: String,
    pub discount_percent: String,
    pub cgst_percent: String,
    pub taxable_amount: String,
    pub cgst_amount: String,
    pub sgst_amount: String,
    pub line_total: String,
}

pub(crate) fn prepare_invoice(document: &InvoiceDocument) -> Result<CgstSgstInvoice, String> {
    document.validate_consistency()?;

    if document.tax_mode != GstType::IntraState {
        return Err("The CGST + SGST template cannot export an interstate IGST invoice.".into());
    }

    let source = &document.source;

    if source.items.is_empty() {
        return Err("This invoice has no product lines to export.".into());
    }

    if source.items.len() > 15 {
        return Err("The Excel template supports a maximum of 15 invoice lines.".into());
    }

    let lines = source
        .items
        .iter()
        .map(|item| {
            let line_total = item
                .taxable_paise
                .checked_add(item.cgst_paise)
                .and_then(|value| value.checked_add(item.sgst_paise))
                .ok_or_else(|| "Invoice line total overflow.".to_owned())?;

            Ok(CgstSgstLine {
                product_description: item.product_name.clone(),
                package: item.unit.clone(),
                hsn: item.hsn.clone(),
                mrp: format_batch_mrp(&item.paid_batches, &item.free_batches),
                batch_no: format_batch_numbers(&item.paid_batches, &item.free_batches),
                expiry: format_batch_expiry(&item.paid_batches, &item.free_batches),
                quantity: format_milli(item.quantity_milli),
                free_quantity: format_milli(item.free_quantity_milli),
                rate: format_paise(item.rate_paise),
                discount_percent: format_basis_points(item.discount_basis_points),
                cgst_percent: format_half_gst(item.gst_basis_points),
                taxable_amount: format_paise(item.taxable_paise),
                cgst_amount: format_paise(item.cgst_paise),
                sgst_amount: format_paise(item.sgst_paise),
                line_total: format_paise(line_total),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    let buyer_address = [
        source.customer_address_line1.as_str(),
        source.customer_address_line2.as_str(),
        source.customer_city.as_str(),
        source.customer_state.as_str(),
        source.customer_pincode.as_str(),
    ]
    .into_iter()
    .filter(|part| !part.trim().is_empty())
    .collect::<Vec<_>>()
    .join(", ");

    Ok(CgstSgstInvoice {
        invoice_no: source.invoice_no.clone(),
        invoice_date: source.invoice_date.clone(),
        buyer_name: source.customer_name.clone(),
        buyer_address,
        buyer_dl: source.customer_drug_license.clone(),
        buyer_gstin: source.customer_gstin.clone(),
        buyer_email: String::new(),
        buyer_phone: source.customer_phone.clone(),
        taxable_amount: format_paise(source.taxable_paise),
        cgst_amount: format_paise(source.cgst_paise),
        sgst_amount: format_paise(source.sgst_paise),
        total_amount: format_paise(source.total_paise),
        lines,
    })
}

pub(crate) fn fill_invoice_sheet(
    mut xml: String,
    invoice: &CgstSgstInvoice,
) -> Result<String, String> {
    use crate::invoice_export::xlsx_template::{
        clear_cell, set_cell_formula, set_cell_number, set_cell_text,
    };

    for (cell, value) in [
        ("H2", invoice.buyer_name.as_str()),
        ("H3", invoice.buyer_address.as_str()),
        ("J5", invoice.buyer_dl.as_str()),
        ("J6", invoice.buyer_gstin.as_str()),
        ("J7", invoice.buyer_email.as_str()),
        ("J8", invoice.buyer_phone.as_str()),
        ("Q4", invoice.invoice_no.as_str()),
        ("Q5", invoice.invoice_date.as_str()),
    ] {
        if value.is_empty() {
            xml = clear_cell(&xml, cell)?;
        } else {
            xml = set_cell_text(&xml, cell, value)?;
        }
    }

    // ASTER's saved rounded invoice total is authoritative. Writing it to O33
    // lets the template's O32 formula display the exact round-off adjustment.
    for (cell, value) in [
        ("O28", invoice.taxable_amount.as_str()),
        ("O29", invoice.cgst_amount.as_str()),
        ("O30", invoice.sgst_amount.as_str()),
        ("O33", invoice.total_amount.as_str()),
    ] {
        xml = set_cell_number(&xml, cell, value)?;
    }

    for index in 0..15 {
        let row = 12 + index;

        if let Some(line) = invoice.lines.get(index) {
            for (column, value) in [
                ("B", line.product_description.as_str()),
                ("C", line.package.as_str()),
                ("D", line.hsn.as_str()),
                ("E", line.mrp.as_str()),
                ("F", line.batch_no.as_str()),
                ("G", line.expiry.as_str()),
            ] {
                let cell = format!("{column}{row}");
                if value.is_empty() {
                    xml = clear_cell(&xml, &cell)?;
                } else {
                    xml = set_cell_text(&xml, &cell, value)?;
                }
            }

            for (column, value) in [
                ("H", line.quantity.as_str()),
                ("I", line.free_quantity.as_str()),
                ("J", line.rate.as_str()),
                ("K", line.discount_percent.as_str()),
                ("M", line.cgst_percent.as_str()),
            ] {
                let cell = format!("{column}{row}");
                if value.is_empty() {
                    xml = clear_cell(&xml, &cell)?;
                } else {
                    xml = set_cell_number(&xml, &cell, value)?;
                }
            }
        } else {
            for column in ["B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "M"] {
                xml = clear_cell(&xml, &format!("{column}{row}"))?;
            }
        }

        // Expand all shared-formula groups into ordinary formulas. This is
        // equivalent to Excel's displayed formulas but avoids shared-formula
        // repair warnings after the workbook XML is edited.
        xml = set_cell_formula(
            &xml,
            &format!("A{row}"),
            &format!("IF(B{row}=\"\",\"\",ROW()-ROW($A$11))"),
        )?;
        xml = set_cell_formula(
            &xml,
            &format!("L{row}"),
            &format!(
                "IF(OR(H{row}=\"\",J{row}=\"\"),\"\",ROUND(H{row}*J{row}*(1-N(K{row})/100),2))"
            ),
        )?;
        xml = set_cell_formula(
            &xml,
            &format!("N{row}"),
            &format!("IF(L{row}=\"\",\"\",ROUND(L{row}*N(M{row})/100,2))"),
        )?;
        xml = set_cell_formula(
            &xml,
            &format!("O{row}"),
            &format!("IF(M{row}=\"\",\"\",M{row})"),
        )?;
    }

    Ok(xml)
}

pub(super) fn format_paise(value: i64) -> String {
    let negative = value < 0;
    let absolute = value.unsigned_abs();
    format!(
        "{}{}.{:02}",
        if negative { "-" } else { "" },
        absolute / 100,
        absolute % 100
    )
}

fn format_milli(value: i64) -> String {
    let negative = value < 0;
    let absolute = value.unsigned_abs();
    format!(
        "{}{}.{:03}",
        if negative { "-" } else { "" },
        absolute / 1000,
        absolute % 1000
    )
}

fn format_basis_points(value: i64) -> String {
    format!(
        "{}{}.{:02}",
        if value < 0 { "-" } else { "" },
        value.unsigned_abs() / 100,
        value.unsigned_abs() % 100
    )
}

fn format_half_gst(value: i64) -> String {
    let half_as_thousandths = value.unsigned_abs() * 5;
    format!(
        "{}{}.{:03}",
        if value < 0 { "-" } else { "" },
        half_as_thousandths / 1000,
        half_as_thousandths % 1000
    )
}

fn all_batches<'a>(
    paid: &'a [SalesInvoiceBatchDetail],
    free: &'a [SalesInvoiceBatchDetail],
) -> Vec<&'a SalesInvoiceBatchDetail> {
    paid.iter().chain(free.iter()).collect()
}

fn format_batch_numbers(
    paid: &[SalesInvoiceBatchDetail],
    free: &[SalesInvoiceBatchDetail],
) -> String {
    all_batches(paid, free)
        .iter()
        .map(|batch| batch.batch_no.as_str())
        .collect::<Vec<_>>()
        .join(" / ")
}

fn format_batch_expiry(
    paid: &[SalesInvoiceBatchDetail],
    free: &[SalesInvoiceBatchDetail],
) -> String {
    all_batches(paid, free)
        .iter()
        .map(|batch| format_expiry_month_year(&batch.expiry_date))
        .collect::<Vec<_>>()
        .join(" / ")
}

fn format_batch_mrp(paid: &[SalesInvoiceBatchDetail], free: &[SalesInvoiceBatchDetail]) -> String {
    all_batches(paid, free)
        .iter()
        .map(|batch| format_paise(batch.mrp_paise))
        .collect::<Vec<_>>()
        .join(" / ")
}

fn format_expiry_month_year(value: &str) -> String {
    let value = value.trim();

    // Database dates are normally ISO (YYYY-MM-DD). Also accept common
    // DD/MM/YYYY and DD-MM-YYYY representations without changing the month.
    let parts = value.split(['-', '/']).collect::<Vec<_>>();
    if parts.len() == 3 {
        if parts[0].len() == 4 {
            if let (Ok(month), Ok(year)) = (parts[1].parse::<u32>(), parts[0].parse::<u32>()) {
                if (1..=12).contains(&month) {
                    return format!("{month:02}/{:02}", year % 100);
                }
            }
        } else if parts[2].len() == 4 {
            if let (Ok(month), Ok(year)) = (parts[1].parse::<u32>(), parts[2].parse::<u32>()) {
                if (1..=12).contains(&month) {
                    return format!("{month:02}/{:02}", year % 100);
                }
            }
        }
    }

    value.to_owned()
}
