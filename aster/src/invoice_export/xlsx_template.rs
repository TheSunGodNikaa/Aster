use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const INVOICE_SHEET: &str = "xl/worksheets/sheet1.xml";
const WORKBOOK_XML: &str = "xl/workbook.xml";
const WORKBOOK_RELS: &str = "xl/_rels/workbook.xml.rels";
const CONTENT_TYPES: &str = "[Content_Types].xml";
const CALC_CHAIN: &str = "xl/calcChain.xml";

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

        // calcChain.xml is optional. Because ASTER edits worksheet formulas and
        // cell inputs directly, a copied calculation chain can refer to stale
        // formula records. Omit it and remove its package references.
        if name == CALC_CHAIN {
            continue;
        }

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
            } else if name == WORKBOOK_RELS {
                let relationships = String::from_utf8(contents)
                    .map_err(|e| format!("Invalid workbook relationships XML: {e}"))?;
                contents = remove_calc_chain_relationships(&relationships).into_bytes();
            } else if name == CONTENT_TYPES {
                let content_types = String::from_utf8(contents)
                    .map_err(|e| format!("Invalid content types XML: {e}"))?;
                contents = remove_calc_chain_content_type(&content_types).into_bytes();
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

fn remove_calc_chain_relationships(xml: &str) -> String {
    remove_xml_tags_containing(xml, "Relationship", "calcChain")
}

fn remove_calc_chain_content_type(xml: &str) -> String {
    remove_xml_tags_containing(xml, "Override", "calcChain")
}

fn remove_xml_tags_containing(xml: &str, tag_name: &str, needle: &str) -> String {
    let mut output = String::with_capacity(xml.len());
    let mut cursor = 0;
    let opening = format!("<{tag_name}");

    while let Some(relative_start) = xml[cursor..].find(&opening) {
        let start = cursor + relative_start;
        output.push_str(&xml[cursor..start]);
        let Some(relative_end) = xml[start..].find('>') else {
            output.push_str(&xml[start..]);
            return output;
        };
        let end = start + relative_end + 1;
        let tag = &xml[start..end];
        if !tag.contains(needle) {
            output.push_str(tag);
        }
        cursor = end;
    }

    output.push_str(&xml[cursor..]);
    output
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

/// Mirrors the Python template helper's row visibility and pagination rules.
/// Up to seven invoice lines keep the paper form's seven-line layout; unused
/// rows are hidden. Above seven lines, the final page is kept to at most seven
/// item rows and a manual break is inserted before those final rows.
pub(crate) fn apply_invoice_layout(xml: &str, item_count: usize) -> Result<String, String> {
    const FIRST_ITEM_ROW: usize = 12;
    const MAX_ITEMS: usize = 15;
    const BASE_LINES: usize = 7;
    const LAST_PAGE_LINES: usize = 7;

    if item_count > MAX_ITEMS {
        return Err(format!(
            "The invoice template supports at most {MAX_ITEMS} lines."
        ));
    }

    let shown = item_count.max(BASE_LINES);
    let break_after = if item_count > BASE_LINES {
        let last_page_lines = LAST_PAGE_LINES.min(item_count / 2);
        Some(FIRST_ITEM_ROW + (item_count - last_page_lines) - 1)
    } else {
        None
    };

    let mut updated = set_item_row_visibility(xml, FIRST_ITEM_ROW, MAX_ITEMS, shown)?;
    updated = remove_row_breaks(&updated)?;

    if let Some(row) = break_after {
        let row_breaks = format!(
            "<rowBreaks count=\"1\" manualBreakCount=\"1\"><brk id=\"{row}\" max=\"16383\" man=\"1\"/></rowBreaks>"
        );
        if let Some(position) = updated.find("</headerFooter>") {
            let insertion = position + "</headerFooter>".len();
            updated.insert_str(insertion, &row_breaks);
        } else {
            return Err("The invoice template is missing its headerFooter section; cannot add the page break.".into());
        }
    }

    Ok(updated)
}

fn set_item_row_visibility(
    xml: &str,
    first_row: usize,
    max_items: usize,
    shown_lines: usize,
) -> Result<String, String> {
    let mut output = String::with_capacity(xml.len() + 128);
    let mut cursor = 0;

    while let Some(relative_start) = xml[cursor..].find("<row ") {
        let start = cursor + relative_start;
        output.push_str(&xml[cursor..start]);
        let tag_end = xml[start..]
            .find('>')
            .map(|offset| start + offset)
            .ok_or_else(|| "Invalid row tag in invoice worksheet XML.".to_owned())?;
        let tag = &xml[start..=tag_end];
        let row_number = attribute_value(tag, "r").and_then(|value| value.parse::<usize>().ok());

        if let Some(row) = row_number.filter(|row| (first_row..first_row + max_items).contains(row))
        {
            let mut clean_tag = remove_attribute(tag, "hidden");
            if row >= first_row + shown_lines {
                let insert_at = clean_tag
                    .rfind("/>")
                    .or_else(|| clean_tag.rfind('>'))
                    .ok_or_else(|| "Invalid row tag in invoice worksheet XML.".to_owned())?;
                clean_tag.insert_str(insert_at, " hidden=\"1\"");
            }
            output.push_str(&clean_tag);
        } else {
            output.push_str(tag);
        }
        cursor = tag_end + 1;
    }

    output.push_str(&xml[cursor..]);
    Ok(output)
}

fn attribute_value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('\"')? + start;
    Some(&tag[start..end])
}

fn remove_attribute(tag: &str, name: &str) -> String {
    let needle = format!(" {name}=\"");
    if let Some(start) = tag.find(&needle) {
        if let Some(relative_end) = tag[start + needle.len()..].find('\"') {
            let end = start + needle.len() + relative_end + 1;
            let mut result = String::with_capacity(tag.len());
            result.push_str(&tag[..start]);
            result.push_str(&tag[end..]);
            return result;
        }
    }
    tag.to_owned()
}

fn remove_row_breaks(xml: &str) -> Result<String, String> {
    let Some(start) = xml.find("<rowBreaks") else {
        return Ok(xml.to_owned());
    };
    let open_end = xml[start..]
        .find('>')
        .map(|offset| start + offset)
        .ok_or_else(|| "Invalid rowBreaks element in invoice worksheet XML.".to_owned())?;
    let end = if xml[start..=open_end].ends_with("/>") {
        open_end + 1
    } else {
        xml[open_end + 1..]
            .find("</rowBreaks>")
            .map(|offset| open_end + 1 + offset + "</rowBreaks>".len())
            .ok_or_else(|| "Unclosed rowBreaks element in invoice worksheet XML.".to_owned())?
    };
    let mut updated = String::with_capacity(xml.len());
    updated.push_str(&xml[..start]);
    updated.push_str(&xml[end..]);
    // Remove any additional rowBreaks blocks too, though a valid worksheet
    // should contain at most one.
    if updated.contains("<rowBreaks") {
        return remove_row_breaks(&updated);
    }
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
