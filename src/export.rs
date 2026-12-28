use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::models::{BusbarPoles, EnclosurePreset, Project};

/// Экранирует спецсимволы XML/SVG, чтобы подписи вроде `1P+N` или `<16A` не ломали SVG.
fn escape_xml(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut out: String = s.chars().take(max_chars).collect();
    if s.chars().count() > max_chars {
        out.push('…');
    }
    out
}

/// Переносит текст по словам с учётом максимальной длины строки (в символах) и лимита строк.
fn wrap_text_lines(text: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || max_chars == 0 || max_lines == 0 {
        return Vec::new();
    }
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_len = 0usize;

    for word in trimmed.split_whitespace() {
        let wlen = word.chars().count();
        if current.is_empty() {
            if wlen <= max_chars {
                current.push_str(word);
                current_len = wlen;
            } else {
                // Одиночное длинное слово оставляем целиком, если оно немного превышает лимит —
                // его ужмёт fit_font_size; совсем гигантские слова режем аккуратно.
                let soft_limit = (max_chars as f32 * 1.35).ceil() as usize;
                if wlen <= soft_limit {
                    current.push_str(word);
                    current_len = wlen;
                } else {
                    let mut rest = word;
                    while !rest.is_empty() {
                        if lines.len() + 1 >= max_lines {
                            lines.push(truncate_chars(rest, max_chars));
                            return lines;
                        }
                        let take: String = rest.chars().take(max_chars).collect();
                        let byte_len = take.len();
                        lines.push(take);
                        rest = &rest[byte_len..];
                    }
                }
            }
        } else if current_len + 1 + wlen <= max_chars {
            current.push(' ');
            current.push_str(word);
            current_len += 1 + wlen;
        } else {
            if lines.len() + 1 >= max_lines {
                let combined = format!("{} {}", current, word);
                lines.push(truncate_chars(&combined, max_chars));
                return lines;
            }
            lines.push(std::mem::take(&mut current));
            if wlen <= max_chars {
                current.push_str(word);
                current_len = wlen;
            } else {
                let soft_limit = (max_chars as f32 * 1.35).ceil() as usize;
                if wlen <= soft_limit {
                    current.push_str(word);
                    current_len = wlen;
                } else {
                    let mut rest = word;
                    while !rest.is_empty() {
                        if lines.len() + 1 >= max_lines {
                            lines.push(truncate_chars(rest, max_chars));
                            return lines;
                        }
                        let take: String = rest.chars().take(max_chars).collect();
                        let byte_len = take.len();
                        lines.push(take);
                        rest = &rest[byte_len..];
                    }
                    current_len = 0;
                }
            }
        }
    }
    if !current.is_empty() && lines.len() < max_lines {
        lines.push(current);
    }
    lines
}

/// Подбирает размер шрифта (в мм/px viewBox), чтобы строка гарантированно влезла в ширину ячейки.
fn fit_font_size(text: &str, base_fs: f32, max_w_mm: f32, min_fs: f32, is_bold: bool) -> f32 {
    let char_count = text.chars().count().max(1) as f32;
    let char_ratio = if is_bold { 0.65_f32 } else { 0.60_f32 };
    let est_w = char_count * base_fs * char_ratio;
    if est_w <= max_w_mm {
        base_fs
    } else {
        (base_fs * (max_w_mm / est_w)).clamp(min_fs, base_fs)
    }
}

/// Генерирует SVG-файл с маркировочными полосами в точном миллиметровом масштабе (1:1).
/// Для многосекционных щитов (например, FWB42S) каждая секция-ряд выгружается отдельной
/// полосой 12М (216 мм), что идеально помещается на лист A4.
pub fn export_labels_svg(
    project: &Project,
    enclosure: &EnclosurePreset,
    output_path: &Path,
) -> Result<(), String> {
    let scale_pct = if project.label_print_scale_pct > 0.0 {
        project.label_print_scale_pct.clamp(70.0_f32, 130.0_f32)
    } else {
        100.0_f32
    };
    let scale = scale_pct / 100.0_f32;
    let margin_mm = 12.0_f32;
    let gap_between_rows_mm = 8.5_f32;
    let strip_w_mm = enclosure.half_modules_per_row() as f32 * enclosure.half_module_mm;
    let strip_h_mm = enclosure.strip_height_mm;
    let header_h_mm = 9.5_f32;
    let ruler_h_mm = if project.show_label_ruler { 14.0_f32 } else { 0.0_f32 };

    // Фіксуємо аркуш під A4 альбомний (297×210 мм), щоб принтер не розтягував 236 мм на всю ширину
    let content_h_mm = margin_mm
        + header_h_mm
        + project.rows.len() as f32 * (strip_h_mm + gap_between_rows_mm)
        + ruler_h_mm
        + margin_mm;
    let total_w_mm = (strip_w_mm + margin_mm * 2.0).max(297.0_f32);
    let total_h_mm = content_h_mm.max(210.0_f32);

    let mut body = String::new();

    for (rail_idx, row) in project.rows.iter().enumerate() {
        let y = margin_mm + header_h_mm + rail_idx as f32 * (strip_h_mm + gap_between_rows_mm);
        let x0 = margin_mm;
        let caption = enclosure.rail_label(rail_idx);

        body.push_str(&format!(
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
            let sep_y = y + strip_h_mm * 0.36;
            let inner_w = (dev_w - 2.8_f32).max(6.0_f32);

            body.push_str(&format!(
                r##"  <rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" fill="#ffffff" stroke="#334155" stroke-width="0.3" />
  <line x1="{x:.2}" y1="{sep:.2}" x2="{x2:.2}" y2="{sep:.2}" stroke="#cbd5e1" stroke-width="0.25" />
"##,
                x = cursor_x,
                y = y,
                w = dev_w,
                h = strip_h_mm,
                sep = sep_y,
                x2 = cursor_x + dev_w,
            ));

            // Верхняя зона: обозначение и номинал (с автоподгонкой размера для узких 1M ячеек)
            let desig_base = if dev_w <= 20.0 { 3.1_f32 } else { 3.4_f32 };
            let rating_base = if dev_w <= 20.0 { 2.4_f32 } else { 2.7_f32 };
            let desig_fs = fit_font_size(&dev.designation, desig_base, inner_w, 1.9_f32, true);
            let rating_fs = fit_font_size(&dev.rating, rating_base, inner_w, 1.7_f32, false);

            body.push_str(&format!(
                r##"    <text x="{cx:.2}" y="{y1:.2}" text-anchor="middle" class="desig" style="font-size:{dfs:.2}px">{desig}</text>
    <text x="{cx:.2}" y="{y2:.2}" text-anchor="middle" class="rating" style="font-size:{rfs:.2}px">{rating}</text>
"##,
                cx = cx,
                y1 = y + strip_h_mm * 0.16,
                y2 = y + strip_h_mm * 0.30,
                dfs = desig_fs,
                rfs = rating_fs,
                desig = escape_xml(&dev.designation),
                rating = escape_xml(&dev.rating),
            ));

            // Нижняя зона: помещение (синий жирный) + потребитель (тёмный) с переносом по словам
            let room_base = if dev_w <= 20.0 { 2.45_f32 } else { 2.85_f32 };
            let load_base = if dev_w <= 20.0 { 2.25_f32 } else { 2.55_f32 };

            let room_max_chars = ((inner_w / (room_base * 0.60)).floor() as usize).max(6);
            let load_max_chars = ((inner_w / (load_base * 0.56)).floor() as usize).max(7);

            let room_text = if dev.room.trim().is_empty() { "—" } else { dev.room.trim() };
            let load_text = if dev.load_label.trim().is_empty() {
                dev.name.trim()
            } else {
                dev.load_label.trim()
            };

            let room_lines = wrap_text_lines(room_text, room_max_chars, 2);
            let load_lines = wrap_text_lines(load_text, load_max_chars, 3);

            // Подбираем вертикальную центровку всего блока строк внутри нижней зоны
            let bot_top = sep_y + 1.2_f32;
            let bot_bot = y + strip_h_mm - 1.2_f32;
            let bot_h = (bot_bot - bot_top).max(8.0_f32);

            let room_lh = room_base * 1.25_f32;
            let load_lh = load_base * 1.25_f32;
            let group_gap = if !room_lines.is_empty() && !load_lines.is_empty() {
                1.4_f32
            } else {
                0.0_f32
            };
            let raw_block_h = room_lines.len() as f32 * room_lh
                + group_gap
                + load_lines.len() as f32 * load_lh;

            // Если строк много и блок чуть тесноват по высоте — аккуратно сжимаем межстрочный интервал
            let v_scale = if raw_block_h > bot_h {
                (bot_h / raw_block_h).clamp(0.72_f32, 1.0_f32)
            } else {
                1.0_f32
            };
            let eff_room_lh = room_lh * v_scale;
            let eff_load_lh = load_lh * v_scale;
            let eff_gap = group_gap * v_scale;
            let eff_block_h = room_lines.len() as f32 * eff_room_lh
                + eff_gap
                + load_lines.len() as f32 * eff_load_lh;

            let mut cur_y = bot_top + (bot_h - eff_block_h) * 0.5_f32;

            for line in &room_lines {
                let fs = fit_font_size(line, room_base * v_scale, inner_w, 1.7_f32, true);
                let baseline_y = cur_y + eff_room_lh * 0.78_f32;
                body.push_str(&format!(
                    r##"    <text x="{cx:.2}" y="{ly:.2}" text-anchor="middle" class="room" style="font-size:{fs:.2}px">{txt}</text>
"##,
                    cx = cx,
                    ly = baseline_y,
                    fs = fs,
                    txt = escape_xml(line),
                ));
                cur_y += eff_room_lh;
            }
            cur_y += eff_gap;
            for line in &load_lines {
                let fs = fit_font_size(line, load_base * v_scale, inner_w, 1.65_f32, false);
                let baseline_y = cur_y + eff_load_lh * 0.78_f32;
                body.push_str(&format!(
                    r##"    <text x="{cx:.2}" y="{ly:.2}" text-anchor="middle" class="load" style="font-size:{fs:.2}px">{txt}</text>
"##,
                    cx = cx,
                    ly = baseline_y,
                    fs = fs,
                    txt = escape_xml(line),
                ));
                cur_y += eff_load_lh;
            }

            cursor_x += dev_w;
        }
    }

    // Контрольна шкала 100 мм (вмикається галочкою «Шкала» на верхній панелі)
    if project.show_label_ruler {
    let ruler_y = (total_h_mm - margin_mm - 5.0_f32).max(
        margin_mm
            + header_h_mm
            + project.rows.len() as f32 * (strip_h_mm + gap_between_rows_mm)
            + 5.0_f32,
    );
    let rx0 = margin_mm;
    body.push_str(&format!(
        r##"  <line x1="{rx0:.2}" y1="{ry:.2}" x2="{rx1:.2}" y2="{ry:.2}" stroke="#334155" stroke-width="0.35" />
  <line x1="{rx0:.2}" y1="{ry:.2}" x2="{rx18:.2}" y2="{ry:.2}" stroke="#1d4ed8" stroke-width="0.9" />
  <line x1="{rx18:.2}" y1="{rt1:.2}" x2="{rx18:.2}" y2="{rb1:.2}" stroke="#1d4ed8" stroke-width="0.4" />
  <text x="{rx18:.2}" y="{rty:.2}" text-anchor="middle" style="font: bold 2.3px sans-serif; fill: #1d4ed8;">18 мм (1М)</text>
  <text x="{rtx:.2}" y="{ryt:.2}" style="font: 2.5px sans-serif; fill: #475569;">Контроль масштабу 1:1 (рівно 100 мм) • Масштаб друку: {spct:.1}% (A4 альбомна)</text>
"##,
        rx0 = rx0,
        rx1 = rx0 + 100.0_f32,
        rx18 = rx0 + 18.0_f32,
        ry = ruler_y,
        rt1 = ruler_y - 2.6_f32,
        rb1 = ruler_y + 2.0_f32,
        rty = ruler_y - 3.4_f32,
        rtx = rx0 + 105.0_f32,
        ryt = ruler_y + 0.8_f32,
        spct = scale_pct,
    ));
    for step in 0..=10 {
        let tx = rx0 + step as f32 * 10.0_f32;
        let tick_h = if step == 0 || step == 5 || step == 10 { 2.8_f32 } else { 1.6_f32 };
        body.push_str(&format!(
            r##"  <line x1="{tx:.2}" y1="{y1:.2}" x2="{tx:.2}" y2="{y2:.2}" stroke="#334155" stroke-width="0.3" />
"##,
            tx = tx,
            y1 = ruler_y - tick_h,
            y2 = ruler_y + 1.0_f32,
        ));
        if step == 0 || step == 5 || step == 10 {
            let lbl = if step == 10 { "100 мм".to_string() } else { format!("{}", step * 10) };
            body.push_str(&format!(
                r##"  <text x="{tx:.2}" y="{ly:.2}" text-anchor="middle" style="font: 2.2px sans-serif; fill: #475569;">{lbl}</text>
"##,
                tx = tx,
                ly = ruler_y + 3.6_f32,
                lbl = lbl,
            ));
        }
    }
    }

    let svg = format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="{w:.2}mm" height="{h:.2}mm" viewBox="0 0 {w:.2} {h:.2}">
  <style>
    @page {{ size: A4 landscape; margin: 0; }}
    .title {{ font: bold 4.2px sans-serif; fill: #1e293b; }}
    .row-caption {{ font: bold 3.2px sans-serif; fill: #475569; }}
    .desig {{ font: bold 3.4px sans-serif; fill: #0f172a; }}
    .rating {{ font: 2.7px sans-serif; fill: #334155; }}
    .room {{ font: bold 2.85px sans-serif; fill: #1d4ed8; }}
    .load {{ font: 2.55px sans-serif; fill: #0f172a; }}
  </style>
  <rect x="0" y="0" width="{w:.2}" height="{h:.2}" fill="#ffffff" />
  <g transform="scale({sc:.5})">
  <text x="{m:.2}" y="{ty:.2}" class="title">{title} — {enc} (масштаб 1:1, крок 1М = {mod_mm:.1} мм)</text>
{body}  </g>
</svg>
"##,
        w = total_w_mm,
        h = total_h_mm,
        m = margin_mm,
        ty = margin_mm + 5.0,
        title = escape_xml(&project.title),
        enc = escape_xml(&enclosure.name),
        mod_mm = enclosure.half_module_mm * 2.0,
        sc = scale,
        body = body,
    );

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

    // Фазні з'єднувальні шини-гребінки Hager KDN (підрахунок потрібної кількості цілих шин)
    let mut busbar_mm: BTreeMap<BusbarPoles, f32> = BTreeMap::new();
    for b in &project.busbars {
        *busbar_mm.entry(b.poles).or_insert(0.0) += b.length_mm.max(18.0);
    }
    for (poles, total_mm) in busbar_mm {
        let pcs = (total_mm / poles.nominal_length_mm()).ceil().max(1.0) as usize;
        let used_mods = (total_mm / 18.0).round() as usize;
        csv.push_str(&format!(
            "Hager;{};{} (використано ~{}М);{:.1};{}\n",
            poles.article(),
            poles.name_uk(),
            used_mods,
            poles.nominal_modules(),
            pcs,
        ));
    }

    fs::write(output_path, csv).map_err(|e| format!("Помилка запису CSV: {e}"))
}
