use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::models::{EnclosurePreset, Project};

/// Экранирует спецсимволы XML/SVG, чтобы подписи вроде `1P+N` или `<16A` не ломали SVG.
fn escape_xml(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Генерирует SVG-файл с маркировочными полосами в точном миллиметровом масштабе (1:1).
/// Для многосекционных щитов (например, FWB42S) каждая секция-ряд выгружается отдельной
/// полосой 12М (216 мм), что идеально помещается на лист A4.
pub fn export_labels_svg(
    project: &Project,
    enclosure: &EnclosurePreset,
    output_path: &Path,
) -> Result<(), String> {
    let margin_mm = 10.0_f32;
    let gap_between_rows_mm = 12.0_f32;
    let strip_w_mm = enclosure.half_modules_per_row() as f32 * enclosure.half_module_mm;
    let strip_h_mm = enclosure.strip_height_mm;
    let header_h_mm = 12.0_f32;

    let total_w_mm = strip_w_mm + margin_mm * 2.0;
    let total_h_mm = margin_mm * 2.0
        + header_h_mm
        + project.rows.len() as f32 * (strip_h_mm + gap_between_rows_mm);

    let mut svg = String::new();
    svg.push_str(&format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="{w:.2}mm" height="{h:.2}mm" viewBox="0 0 {w:.2} {h:.2}">
  <style>
    .title {{ font: bold 4.2px sans-serif; fill: #1e293b; }}
    .row-caption {{ font: bold 3.2px sans-serif; fill: #475569; }}
    .desig {{ font: bold 3.4px sans-serif; fill: #0f172a; }}
    .rating {{ font: 2.8px sans-serif; fill: #334155; }}
    .room {{ font: bold 2.9px sans-serif; fill: #1d4ed8; }}
    .load {{ font: 2.7px sans-serif; fill: #0f172a; }}
  </style>
  <rect x="0" y="0" width="{w:.2}" height="{h:.2}" fill="#ffffff" />
  <text x="{m:.2}" y="{ty:.2}" class="title">{title} — {enc} (масштаб 1:1, крок 1М = {mod_mm:.1} мм)</text>
"##,
        w = total_w_mm,
        h = total_h_mm,
        m = margin_mm,
        ty = margin_mm + 5.0,
        title = escape_xml(&project.title),
        enc = escape_xml(&enclosure.name),
        mod_mm = enclosure.half_module_mm * 2.0,
    ));

    for (rail_idx, row) in project.rows.iter().enumerate() {
        let y = margin_mm + header_h_mm + rail_idx as f32 * (strip_h_mm + gap_between_rows_mm);
        let x0 = margin_mm;
        let caption = enclosure.rail_label(rail_idx);

        svg.push_str(&format!(
            r##"  <text x="{x:.2}" y="{ty:.2}" class="row-caption">{caption}</text>
  <rect x="{x:.2}" y="{y:.2}" width="{sw:.2}" height="{sh:.2}" fill="#f8fafc" stroke="#0f172a" stroke-width="0.4" />
"##,
            x = x0,
            ty = y - 2.0,
            caption = escape_xml(&caption),
            y = y,
            sw = strip_w_mm,
            sh = strip_h_mm,
        ));

        let mut cursor_x = x0;
        for dev in &row.devices {
            let dev_w = dev.physical_width_mm();
            let cx = cursor_x + dev_w / 2.0;

            svg.push_str(&format!(
                r##"  <rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" fill="#ffffff" stroke="#334155" stroke-width="0.3" />
  <line x1="{x:.2}" y1="{sep:.2}" x2="{x2:.2}" y2="{sep:.2}" stroke="#cbd5e1" stroke-width="0.25" />
"##,
                x = cursor_x,
                y = y,
                w = dev_w,
                h = strip_h_mm,
                sep = y + strip_h_mm * 0.36,
                x2 = cursor_x + dev_w,
            ));

            svg.push_str(&format!(
                r##"  <text x="{cx:.2}" y="{y1:.2}" text-anchor="middle" class="desig">{desig}</text>
  <text x="{cx:.2}" y="{y2:.2}" text-anchor="middle" class="rating">{rating}</text>
"##,
                cx = cx,
                y1 = y + strip_h_mm * 0.16,
                y2 = y + strip_h_mm * 0.30,
                desig = escape_xml(&dev.designation),
                rating = escape_xml(&dev.rating),
            ));

            let room_text = if dev.room.is_empty() { "—" } else { &dev.room };
            let load_text = if dev.load_label.is_empty() {
                &dev.name
            } else {
                &dev.load_label
            };

            svg.push_str(&format!(
                r##"  <text x="{cx:.2}" y="{y3:.2}" text-anchor="middle" class="room">{room}</text>
  <text x="{cx:.2}" y="{y4:.2}" text-anchor="middle" class="load">{load}</text>
"##,
                cx = cx,
                y3 = y + strip_h_mm * 0.58,
                y4 = y + strip_h_mm * 0.78,
                room = escape_xml(room_text),
                load = escape_xml(load_text),
            ));

            cursor_x += dev_w;
        }
    }

    svg.push_str("</svg>\n");

    fs::write(output_path, svg).map_err(|e| format!("Помилка запису SVG: {e}"))
}

/// Выгружает спецификацию оборудования в CSV (с UTF-8 BOM, чтобы Excel сразу открыл кириллицу).
pub fn export_bom_csv(
    project: &Project,
    enclosure: &EnclosurePreset,
    output_path: &Path,
) -> Result<(), String> {
    let mut counts: BTreeMap<(String, String, String, u16), usize> = BTreeMap::new();

    for dev in project
        .rows
        .iter()
        .flat_map(|r| r.devices.iter())
        .chain(project.top_terminals.iter())
        .chain(project.bottom_terminals.iter())
    {
        let key = (
            dev.brand.clone(),
            dev.article.clone(),
            dev.name.clone(),
            dev.width_half_modules,
        );
        *counts.entry(key).or_insert(0) += 1;
    }

    let holder_qty = (!project.top_terminals.is_empty()) as usize
        + (!project.bottom_terminals.is_empty()) as usize;
    if holder_qty > 0 {
        let key = (
            "Hager".to_string(),
            "VZ463".to_string(),
            "Утримувач клем QuickConnect PE/N (планка)".to_string(),
            0_u16,
        );
        *counts.entry(key).or_insert(0) += holder_qty;
    }

    let mut csv = String::from("\u{FEFF}Виробник;Артикул;Найменування;Модулі (18мм);Кількість\n");

    csv.push_str(&format!(
        "Hager;{};{};{};1\n",
        enclosure.id,
        enclosure.name,
        enclosure.total_modules()
    ));

    for ((brand, article, name, half_mods), qty) in counts {
        let mods = half_mods as f32 / 2.0;
        csv.push_str(&format!("{brand};{article};{name};{mods:.1};{qty}\n"));
    }

    fs::write(output_path, csv).map_err(|e| format!("Помилка запису CSV: {e}"))
}
