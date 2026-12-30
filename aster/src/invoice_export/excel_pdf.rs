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
    Add-Type -AssemblyName System.Drawing
    if ([System.Drawing.Printing.PrinterSettings]::InstalledPrinters.Count -eq 0) {{ exit 2 }}
    $excel = New-Object -ComObject Excel.Application
    $excel.Visible = $false
    $excel.DisplayAlerts = $false
    $excel.AskToUpdateLinks = $false

    # Read-only: calculate in memory for the PDF, but never rewrite the edited XLSX.
    $workbook = $excel.Workbooks.Open('{xlsx}', 0, $true)
    # Recalculate the opened workbook in memory. Avoid setting optional COM
    # properties that are not exposed by every installed Excel version.
    $excel.CalculateFullRebuild()

    foreach ($sheet in $workbook.Worksheets) {{
        $sheet.Calculate()
    }}

    # Export the recalculated workbook from memory. Do not save it here:
    # Excel may write a stale calcChain.xml after our direct worksheet XML edits.
    $workbook.ExportAsFixedFormat(0, '{pdf}')
    $workbook.Close($false)
    $workbook = $null
}}
catch {{
    if ($null -eq $excel) {{
        [Console]::Error.WriteLine("Could not start Microsoft Excel. Check that Excel is installed and opens under this Windows account.")
    }} else {{
        [Console]::Error.WriteLine($_.Exception.Message)
    }}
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

    let mut command = Command::new("powershell.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let output = command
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
        return Err("Excel PDF export unavailable.".into());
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
