use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const INVOICE_SHEET: &str = "xl/worksheets/sheet1.xml";
const WORKBOOK_XML: &str = "xl/workbook.xml";

pub(crate) fn read_invoice_sheet(template_path: &Path) -> Result<String, String> {
    let file =
        File::open(template_path).map_err(|e| format!("Could not open invoice template: {e}"))?;

    let mut archive =
        ZipArchive::new(file).map_err(|e| format!("Invalid invoice template: {e}"))?;

    let mut sheet = archive
        .by_name(INVOICE_SHEET)
        .map_err(|e| format!("Invoice worksheet not found: {e}"))?;

    let mut xml = String::new();
    sheet
        .read_to_string(&mut xml)
        .map_err(|e| format!("Could not read invoice worksheet: {e}"))?;

    Ok(xml)
}

pub(crate) fn write_invoice_copy(
    template_path: &Path,
    output_path: &Path,
    updated_sheet_xml: &str,
) -> Result<(), String> {
    if template_path == output_path {
        return Err("The original invoice template cannot be overwritten.".into());
    }

    if output_path.exists()
        && fs::canonicalize(template_path).ok() == fs::canonicalize(output_path).ok()
    {
        return Err("The original invoice template cannot be overwritten.".into());
    }

    let input =
        File::open(template_path).map_err(|e| format!("Could not open invoice template: {e}"))?;

    let mut archive =
        ZipArchive::new(input).map_err(|e| format!("Invalid invoice template: {e}"))?;

    let output =
        File::create(output_path).map_err(|e| format!("Could not create exported invoice: {e}"))?;

    let mut writer = ZipWriter::new(output);

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| format!("Could not read template entry: {e}"))?;

        let name = entry.name().to_owned();
        let is_directory = entry.is_dir();
        let mut contents = Vec::new();

        if name == INVOICE_SHEET {
            contents = updated_sheet_xml.as_bytes().to_vec();
        } else {
            entry
                .read_to_end(&mut contents)
                .map_err(|e| format!("Could not copy template entry {name}: {e}"))?;

            if name == WORKBOOK_XML {
                let workbook_xml = String::from_utf8(contents)
                    .map_err(|e| format!("Invalid workbook XML: {e}"))?;
                contents = enable_full_calculation(&workbook_xml)?.into_bytes();
            }
        }

        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        if is_directory {
            writer
                .add_directory(name, options)
                .map_err(|e| format!("Could not write template directory: {e}"))?;
        } else {
            writer
                .start_file(name, options)
                .map_err(|e| format!("Could not write template entry: {e}"))?;

            writer
                .write_all(&contents)
                .map_err(|e| format!("Could not write invoice data: {e}"))?;
        }
    }

    writer
        .finish()
        .map_err(|e| format!("Could not finish exported invoice: {e}"))?;

    Ok(())
}

fn enable_full_calculation(xml: &str) -> Result<String, String> {
    let start = xml
        .find("<calcPr")
        .ok_or_else(|| "Calculation settings were not found in workbook.xml.".to_owned())?;
    let end = xml[start..]
        .find("/>")
        .map(|offset| start + offset + 2)
        .ok_or_else(|| "Invalid calculation settings in workbook.xml.".to_owned())?;
    let replacement =
        "<calcPr calcId=\"191029\" calcMode=\"auto\" fullCalcOnLoad=\"1\" forceFullCalc=\"1\"/>";
    let mut updated = String::with_capacity(xml.len() + replacement.len());
    updated.push_str(&xml[..start]);
    updated.push_str(replacement);
    updated.push_str(&xml[end..]);
    Ok(updated)
}

pub(crate) fn set_cell_text(xml: &str, reference: &str, value: &str) -> Result<String, String> {
    replace_cell(xml, reference, Some(value), true)
}

pub(crate) fn set_cell_number(xml: &str, reference: &str, value: &str) -> Result<String, String> {
    if value.is_empty()
        || !value
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == '-')
    {
        return Err(format!("Invalid numeric value for cell {reference}."));
    }

    replace_cell(xml, reference, Some(value), false)
}

pub(crate) fn clear_cell(xml: &str, reference: &str) -> Result<String, String> {
    replace_cell(xml, reference, None, false)
}

pub(crate) fn set_cell_formula(
    xml: &str,
    reference: &str,
    formula: &str,
) -> Result<String, String> {
    if formula.is_empty() || formula.contains('<') || formula.contains('>') || formula.contains('&')
    {
        return Err(format!("Invalid formula for cell {reference}."));
    }

    replace_cell_with_formula(xml, reference, formula)
}

fn replace_cell_with_formula(xml: &str, reference: &str, formula: &str) -> Result<String, String> {
    let needle = format!("<c r=\"{reference}\"");
    let start = xml
        .find(&needle)
        .ok_or_else(|| format!("Cell {reference} was not found in the template."))?;
    let attribute_start = start + needle.len();
    let boundary = xml.as_bytes().get(attribute_start).copied();
    if !matches!(boundary, Some(b' ') | Some(b'>') | Some(b'/')) {
        return Err(format!("Invalid cell reference match for {reference}."));
    }
    let open_end = xml[attribute_start..]
        .find('>')
        .map(|offset| attribute_start + offset)
        .ok_or_else(|| format!("Invalid XML cell {reference}."))?;
    let open_tag = &xml[start..=open_end];
    let style = extract_style(open_tag);
    let self_closing = open_tag.ends_with("/>");
    let end = if self_closing {
        open_end + 1
    } else {
        xml[open_end + 1..]
            .find("</c>")
            .map(|offset| open_end + 1 + offset + 4)
            .ok_or_else(|| format!("Closing XML cell tag missing for {reference}."))?
    };
    let replacement = format!("<c r=\"{reference}\"{style}><f>{formula}</f><v></v></c>");
    let mut updated = String::with_capacity(xml.len() + replacement.len());
    updated.push_str(&xml[..start]);
    updated.push_str(&replacement);
    updated.push_str(&xml[end..]);
    Ok(updated)
}

fn replace_cell(
    xml: &str,
    reference: &str,
    value: Option<&str>,
    is_text: bool,
) -> Result<String, String> {
    let needle = format!("<c r=\"{reference}\"");

    let start = xml
        .find(&needle)
        .ok_or_else(|| format!("Cell {reference} was not found in the template."))?;

    let attribute_start = start + needle.len();

    let boundary = xml.as_bytes().get(attribute_start).copied();
    if !matches!(boundary, Some(b' ') | Some(b'>') | Some(b'/')) {
        return Err(format!("Invalid cell reference match for {reference}."));
    }

    let open_end = xml[attribute_start..]
        .find('>')
        .map(|offset| attribute_start + offset)
        .ok_or_else(|| format!("Invalid XML cell {reference}."))?;

    let open_tag = &xml[start..=open_end];
    let style = extract_style(open_tag);

    let self_closing = open_tag.ends_with("/>");
    let end = if self_closing {
        open_end + 1
    } else {
        xml[open_end + 1..]
            .find("</c>")
            .map(|offset| open_end + 1 + offset + 4)
            .ok_or_else(|| format!("Closing XML cell tag missing for {reference}."))?
    };

    let replacement = match value {
        None => format!("<c r=\"{reference}\"{style}/>"),
        Some(value) if is_text => {
            let escaped = escape_xml_text(value);
            format!(
                "<c r=\"{reference}\"{style} t=\"inlineStr\"><is><t xml:space=\"preserve\">{escaped}</t></is></c>"
            )
        }
        Some(value) => {
            format!("<c r=\"{reference}\"{style}><v>{value}</v></c>")
        }
    };

    let mut updated = String::with_capacity(xml.len() + replacement.len());
    updated.push_str(&xml[..start]);
    updated.push_str(&replacement);
    updated.push_str(&xml[end..]);

    Ok(updated)
}

fn extract_style(open_tag: &str) -> String {
    let Some(start) = open_tag.find(" s=\"") else {
        return String::new();
    };

    let value_start = start + 4;
    let Some(end_offset) = open_tag[value_start..].find('"') else {
        return String::new();
    };

    let value_end = value_start + end_offset;
    format!(" s=\"{}\"", &open_tag[value_start..value_end])
}

fn escape_xml_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
