//! Offline renderer for ASTER's two fixed A1:Q39 invoice templates.
//! Never execute workbook formulas. Financial cells come from the validated sale.
use super::cgst_sgst::format_paise as money;
use crate::database::SalesInvoiceDetail;
use krilla::{
    Document,
    geom::{PathBuilder, Point, Rect, Size, Transform},
    image::Image,
    page::PageSettings,
    surface::Surface,
    text::{Font, TextDirection},
};
use roxmltree::Node;
use std::{io::Read, path::Path};

type Result<T> = std::result::Result<T, String>;

fn bytes(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    zip.by_name(name)
        .map_err(|e| e.to_string())?
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    Ok(data)
}
fn xml(data: &[u8]) -> Result<roxmltree::Document<'_>> {
    roxmltree::Document::parse(std::str::from_utf8(data).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}
fn number<T: std::str::FromStr + Default>(node: Node, key: &str) -> T {
    node.attribute(key)
        .and_then(|s| s.parse().ok())
        .unwrap_or_default()
}
fn child<'a, 'b>(n: Node<'a, 'b>, tag: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|a| a.tag_name().name() == tag)
}
fn text(n: Node) -> String {
    n.descendants()
        .filter(|a| a.is_text())
        .filter_map(|a| a.text())
        .collect()
}
fn coord(s: &str) -> Result<(usize, usize)> {
    let col = s
        .bytes()
        .next()
        .filter(|b| (b'A'..=b'Q').contains(b))
        .ok_or("Invalid invoice column")?;
    let row = s[1..]
        .parse::<usize>()
        .ok()
        .filter(|n| (1..=39).contains(n))
        .ok_or("Invalid invoice row")?;
    Ok(((col - b'A') as usize, row))
}

fn words(n: i64) -> String {
    const SMALL: [&str; 20] = [
        "Zero",
        "One",
        "Two",
        "Three",
        "Four",
        "Five",
        "Six",
        "Seven",
        "Eight",
        "Nine",
        "Ten",
        "Eleven",
        "Twelve",
        "Thirteen",
        "Fourteen",
        "Fifteen",
        "Sixteen",
        "Seventeen",
        "Eighteen",
        "Nineteen",
    ];
    if n < 0 {
        return format!("Minus {}", words(-n));
    }
    if n < 20 {
        return SMALL[n as usize].into();
    }
    for (unit, label) in [
        (10000000, "Crore"),
        (100000, "Lakh"),
        (1000, "Thousand"),
        (100, "Hundred"),
        (10, ""),
    ] {
        if n >= unit {
            let mut s = if unit == 10 {
                [
                    "", "", "Twenty", "Thirty", "Forty", "Fifty", "Sixty", "Seventy", "Eighty",
                    "Ninety",
                ][(n / 10) as usize]
                    .to_string()
            } else {
                format!("{} {label}", words(n / unit))
            };
            if n % unit != 0 {
                s.push(' ');
                s.push_str(&words(n % unit));
            }
            return s;
        }
    }
    unreachable!()
}

fn value(
    c: Node,
    col: usize,
    row: usize,
    s: &SalesInvoiceDetail,
    strings: &[String],
) -> Result<String> {
    let intra = s.seller_state_code == s.customer_state_code;
    if (12..=26).contains(&row) {
        let Some(item) = s.items.get(row - 12) else {
            return Ok(String::new());
        };
        let total = item.taxable_paise + item.cgst_paise + item.sgst_paise + item.igst_paise;
        match col {
            0 => return Ok((row - 11).to_string()),
            11 => return Ok(money(item.taxable_paise)),
            13 => {
                return Ok(money(if intra {
                    item.cgst_paise
                } else {
                    item.igst_paise
                }));
            }
            14 if intra => return Ok(format!("{}", item.gst_basis_points as f64 / 200.)),
            15 => return Ok(money(if intra { item.sgst_paise } else { total })),
            16 if intra => return Ok(money(total)),
            _ => {}
        }
    }
    if row == 28 && col == 0 {
        let mut amount = format!("Rupees {}", words(s.total_paise / 100));
        if s.total_paise % 100 != 0 {
            amount.push_str(&format!(" and {} Paise", words(s.total_paise % 100)));
        }
        return Ok(format!("{amount} Only"));
    }
    if col == 14 && (28..=33).contains(&row) {
        let subtotal = s.taxable_paise + s.cgst_paise + s.sgst_paise + s.igst_paise;
        return Ok(money(match row {
            28 => s.taxable_paise,
            29 if intra => s.cgst_paise,
            29 => s.igst_paise,
            30 => s.sgst_paise,
            31 => subtotal,
            32 => s.total_paise - subtotal,
            _ => s.total_paise,
        }));
    }
    let v = child(c, "v").and_then(|n| n.text()).unwrap_or("");
    match c.attribute("t") {
        Some("s") => v
            .parse::<usize>()
            .ok()
            .and_then(|i| strings.get(i))
            .cloned()
            .ok_or("Invalid shared string".into()),
        Some("inlineStr") => Ok(text(c)),
        _ => Ok(v.to_owned()),
    }
}

struct Typeface {
    font: Font,
    data: Vec<u8>,
}
impl Typeface {
    fn load(name: &str, backup: &[u8]) -> Result<Self> {
        let data = std::env::var_os("SystemRoot")
            .and_then(|root| std::fs::read(Path::new(&root).join("Fonts").join(name)).ok())
            .unwrap_or_else(|| backup.to_vec());
        let font = Font::new(data.clone().into(), 0).ok_or("Cannot open invoice font")?;
        Ok(Self { font, data })
    }
    fn draw(
        &self,
        s: &mut Surface,
        t: &str,
        bounds: [f32; 4],
        size: f32,
        alignment: &str,
    ) -> Result<()> {
        let [x, y, w, h] = bounds;
        let face = rustybuzz::Face::from_slice(&self.data, 0).ok_or("Invalid invoice font")?;
        let mut lines = Vec::new();
        let mut pt = size.min(h / (t.lines().count().max(1) as f32 * 1.1));
        for line in t.lines() {
            let mut b = rustybuzz::UnicodeBuffer::new();
            b.push_str(line);
            let shaped = rustybuzz::shape(&face, &[], b);
            let width = shaped
                .glyph_positions()
                .iter()
                .map(|g| g.x_advance as f32)
                .sum::<f32>()
                / face.units_per_em() as f32;
            if width > 0. {
                pt = pt.min((w - 2.) / width);
            }
            lines.push((line, width));
        }
        let mut baseline = y + (h - pt * 1.1 * lines.len() as f32) * 0.5 + pt * 0.88;
        for (line, width) in lines {
            let dx = match alignment {
                "center" => (w - width * pt) * 0.5,
                "right" => w - width * pt - 1.,
                _ => 1.,
            };
            s.draw_text(
                Point::from_xy(x + dx, baseline),
                self.font.clone(),
                pt,
                line,
                false,
                TextDirection::Auto,
            );
            baseline += pt * 1.1;
        }
        Ok(())
    }
}

pub(super) fn render(source: &SalesInvoiceDetail, book: &Path) -> Result<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(book).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let worksheet = bytes(&mut zip, "xl/worksheets/sheet1.xml")?;
    let style_data = bytes(&mut zip, "xl/styles.xml")?;
    let shared = bytes(&mut zip, "xl/sharedStrings.xml")?;
    let sheet = xml(&worksheet)?;
    let styles = xml(&style_data)?;
    let strings: Vec<_> = xml(&shared)?
        .root_element()
        .children()
        .filter(Node::is_element)
        .map(text)
        .collect();
    let parts = |key: &str| {
        child(styles.root_element(), key)
            .ok_or("Invalid invoice styles")
            .map(|n| n.children().filter(Node::is_element).collect::<Vec<_>>())
    };
    let fonts = parts("fonts")?;
    let borders = parts("borders")?;
    let formats = parts("cellXfs")?;
    let logo = Image::from_png(bytes(&mut zip, "xl/media/image1.png")?.into(), true)?;
    let watermark = Image::from_png(bytes(&mut zip, "xl/media/image2.png")?.into(), true)?;
    let normal = Typeface::load(
        "times.ttf",
        include_bytes!("../../assets/fonts/InstrumentSans-Regular.ttf"),
    )?;
    let bold = Typeface::load(
        "timesbd.ttf",
        include_bytes!("../../assets/fonts/InstrumentSans-SemiBold.ttf"),
    )?;
    let mut x = [0f32; 18];
    let mut heights = [0f32; 40];
    let mut merges = std::collections::HashMap::new();
    let mut split = 0;
    for n in sheet.descendants().filter(Node::is_element) {
        match n.tag_name().name() {
            "col" => {
                for i in number::<usize>(n, "min").max(1)..=number::<usize>(n, "max").min(17) {
                    x[i] = x[i - 1] + (number::<f32>(n, "width") * 7.).round() * 0.75;
                }
            }
            "row" => {
                let r = number::<usize>(n, "r");
                if r <= 39 && n.attribute("hidden") != Some("1") {
                    heights[r] = number(n, "ht");
                }
            }
            "mergeCell" => {
                if let Some((a, b)) = n.attribute("ref").and_then(|v| v.split_once(':')) {
                    merges.insert(coord(a)?, coord(b)?);
                }
            }
            "brk" => {
                if n.parent()
                    .is_some_and(|p| p.tag_name().name() == "rowBreaks")
                {
                    split = number(n, "id");
                }
            }
            _ => {}
        }
    }
    if x[17] <= 0. || heights[1] <= 0. {
        return Err("Missing invoice dimensions".into());
    }
    let pages = if (12..=26).contains(&split) {
        vec![(12, split), (split + 1, 39)]
    } else {
        vec![(12, 39)]
    };
    let mut doc = Document::new();
    for (start, end) in pages {
        let mut y = [0f32; 41];
        for r in 1..=39 {
            y[r + 1] = y[r]
                + if r <= 11 || (start..=end).contains(&r) {
                    heights[r]
                } else {
                    0.
                };
        }
        let mut page = doc.start_page_with(PageSettings::from_wh(842., 595.).unwrap());
        let mut canvas = page.surface();
        canvas.draw_image(watermark.clone(), Size::from_wh(842., 595.).unwrap());
        let scale = (806. / x[17]).min(558. / y[40]).min(0.9);
        canvas.push_transform(&Transform::from_translate(
            (842. - scale * x[17]) / 2.,
            18.5,
        ));
        canvas.push_transform(&Transform::from_scale(scale, scale));
        canvas.push_transform(&Transform::from_translate(15.5, 17.));
        canvas.draw_image(logo.clone(), Size::from_wh(75., 41.).unwrap());
        canvas.pop();
        let mut lines = PathBuilder::new();
        for c in sheet.descendants().filter(|n| n.tag_name().name() == "c") {
            let Some(addr) = c.attribute("r") else {
                continue;
            };
            let (col, r) = coord(addr)?;
            if y[r + 1] == y[r] {
                continue;
            }
            let style = *formats
                .get(number::<usize>(c, "s"))
                .ok_or("Unknown invoice style")?;
            let border = *borders
                .get(number::<usize>(style, "borderId"))
                .ok_or("Unknown invoice border")?;
            // Excel preserves styles on hidden cells inside a merge. Only draw its perimeter.
            let ((left, top), (right, bottom)) = merges
                .iter()
                .find_map(|(&(l, t), &(a, b))| {
                    ((l..=a).contains(&col) && (t..=b).contains(&r)).then_some(((l, t), (a, b)))
                })
                .unwrap_or(((col, r), (col, r)));
            let w = x[col + 1] - x[col];
            let h = y[r + 1] - y[r];
            for (side, bx, by, bw, bh) in [
                ("left", x[col], y[r], 0.55, h),
                ("right", x[col + 1], y[r], 0.55, h),
                ("top", x[col], y[r], w, 0.55),
                ("bottom", x[col], y[r + 1], w, 0.55),
            ] {
                let outer = match side {
                    "left" => col == left,
                    "right" => col == right,
                    "top" => r == top,
                    _ => r == bottom,
                };
                if outer
                    && child(border, side)
                        .and_then(|b| b.attribute("style"))
                        .is_some()
                {
                    if let Some(rect) = Rect::from_xywh(bx, by, bw, bh) {
                        lines.push_rect(rect);
                    }
                }
            }
            let content = value(c, col, r, source, &strings)?;
            if content.is_empty() {
                continue;
            }
            let (last, bottom) = merges.get(&(col, r)).copied().unwrap_or((col, r));
            let face = *fonts
                .get(number::<usize>(style, "fontId"))
                .ok_or("Unknown invoice font")?;
            let font = if child(face, "b").is_some() {
                &bold
            } else {
                &normal
            };
            let size = child(face, "sz").map(|n| number(n, "val")).unwrap_or(10.);
            let align = child(style, "alignment")
                .and_then(|a| a.attribute("horizontal"))
                .unwrap_or(if content.parse::<f64>().is_ok() {
                    "right"
                } else {
                    "left"
                });
            let indent = if col == 0 && r <= 4 { 96. } else { 1. };
            font.draw(
                &mut canvas,
                &content,
                [
                    x[col] + indent,
                    y[r],
                    x[last + 1] - x[col] - indent - 1.,
                    y[bottom + 1] - y[r],
                ],
                size,
                align,
            )?;
        }
        if let Some(path) = lines.finish() {
            canvas.draw_path(&path);
        }
        canvas.pop();
        canvas.pop();
        canvas.finish();
        page.finish();
    }
    doc.finish()
        .map_err(|_| "Could not finalize the invoice PDF.".into())
}
