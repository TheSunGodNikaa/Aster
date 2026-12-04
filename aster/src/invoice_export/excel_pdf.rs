use std::path::Path;
use std::process::Command;

pub(crate) fn convert_xlsx_to_pdf(xlsx_path: &Path, pdf_path: &Path) -> Result<(), String> {
    if !xlsx_path.is_file() {
        return Err("The Excel invoice file does not exist.".into());
    }

    if pdf_path.exists() {
        return Err("The PDF output file already exists.".into());
    }

    if xlsx_path == pdf_path {
        return Err("Excel and PDF output paths must be different.".into());
    }

    let xlsx = powershell_string(xlsx_path);
    let pdf = powershell_string(pdf_path);

    let script = format!(
        r#"
$ErrorActionPreference = 'Stop'
$excel = $null
$workbook = $null

try {{
    $excel = New-Object -ComObject Excel.Application
    $excel.Visible = $false
    $excel.DisplayAlerts = $false
    $excel.AskToUpdateLinks = $false
    $excel.Calculation = -4105
    $excel.CalculateBeforeSave = $true

    # Open read/write so recalculated formula results can be saved into the XLSX.
    $workbook = $excel.Workbooks.Open('{xlsx}', 0, $false)
    $workbook.ForceFullCalculation = $true
    $workbook.FullCalculationOnLoad = $true
    $excel.CalculateFullRebuild()

    foreach ($sheet in $workbook.Worksheets) {{
        $sheet.Calculate()
    }}

    $workbook.Save()
    $workbook.ExportAsFixedFormat(0, '{pdf}')
    $workbook.Close($false)
    $workbook = $null
}}
catch {{
    [Console]::Error.WriteLine($_.Exception.ToString())
    exit 1
}}
finally {{
    if ($null -ne $workbook) {{
        $workbook.Close($false)
    }}

    if ($null -ne $excel) {{
        $excel.Quit()
    }}

    [GC]::Collect()
    [GC]::WaitForPendingFinalizers()
}}
"#
    );

    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ])
        .output()
        .map_err(|error| format!("Could not start Microsoft Excel conversion: {error}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!(
            "Excel PDF conversion failed.\n{}\n{}",
            stderr.trim(),
            stdout.trim()
        ));
    }

    if !pdf_path.is_file() {
        return Err("Excel finished without creating the PDF file.".into());
    }

    let metadata = std::fs::metadata(pdf_path)
        .map_err(|error| format!("Could not inspect the generated PDF: {error}"))?;
    if metadata.len() == 0 {
        return Err("Excel generated an empty PDF file.".into());
    }

    Ok(())
}

fn powershell_string(path: &Path) -> String {
    path.to_string_lossy().replace('\'', "''")
}
