ASTER invoice export patch

Replace these four files in your project:
  src/invoice_export/cgst_sgst.rs
  src/invoice_export/xlsx_template.rs
  src/invoice_export/excel_pdf.rs
  src/invoice_export/mod.rs

What this patch changes:
- Batch column contains only batch numbers (multiple batches separated by /).
- MRP column contains only MRP values (multiple batches separated by /).
- Expiry column converts YYYY-MM-DD to MM/YY (for example 2029-11-30 -> 11/29).
- All shared formula groups (serial, taxable, CGST and SGST %) are expanded into ordinary per-row formulas to prevent Excel recovery warnings.
- Python helper layout rules are translated: hide unused item rows, keep the seven-row base layout for short invoices, and add a manual page break for longer invoices.
- ASTER's saved taxable, CGST, SGST and grand-total values are written as authoritative numeric values. The template subtotal and round-off formulas remain.
- Workbook calculation mode is set to automatic/full recalculation.
- Excel opens the workbook read/write, recalculates, saves cached values, then exports the companion PDF.
- The existing create_cgst_sgst_xlsx() call now creates both the XLSX and a same-name PDF beside it.

After replacing:
  cargo fmt
  cargo check
  cargo run

Then click the same invoice export action. It should create both .xlsx and .pdf in the existing export folder.

Microsoft Excel desktop must be installed for PDF conversion. If PDF conversion fails, the XLSX is retained and the error should now include the PowerShell/Excel exception.
