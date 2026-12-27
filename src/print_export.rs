use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use eframe::egui;

use crate::models::{
    DeviceCategory, EnclosurePreset, PlacedDevice, Project, TerminalRef, WireColor,
};
use crate::schematic::render_schematic_svg;
use crate::wiring::{collect_device_terminals, route_wire_points, WiringGeometry};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn color_hex(c: WireColor) -> &'static str {
    match c {
        WireColor::L1 => "#eab308",
        WireColor::L2 => "#16a34a",
        WireColor::L3 => "#dc2626",
        WireColor::N => "#2563eb",
        WireColor::PE => "#15803d",
        WireColor::Control => "#9333ea",
        WireColor::Orange => "#ea580c",
    }
}

fn describe_term(project: &Project, t: TerminalRef) -> String {
    let des = project
        .all_devices()
        .into_iter()
        .find(|d| d.id == t.device_id)
        .map(|d| d.designation.as_str())
        .unwrap_or("?");
    format!("{} ({} #{})", des, t.side.label_ru(), t.index + 1)
}

/// Рисует аккуратный векторный фасад модульного аппарата в SVG (для печатной монтажной схемы).
fn svg_device_front(r: egui::Rect, dev: &PlacedDevice) -> String {
    let mut s = String::new();
    let x = r.left();
    let y = r.top();
    let w = r.width();
    let h = r.height();
    let cx = r.center().x;
    let cy = r.center().y;
    let art_up = dev.article.to_uppercase();

    // Особый стиль для синих кросс-модулей РБД
    if art_up.starts_with("RBD") {
        let ear_h = (h * 0.13).clamp(9.0, 16.0);
        let bx = x + 1.0;
        let by = y + ear_h * 0.85;
        let bw = w - 2.0;
        let bh = h - ear_h * 1.7;
        s.push_str(&format!(
            r##"  <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="3" fill="#e2e8f0" stroke="#94a3b8" stroke-width="0.9" />
  <rect x="{bx:.1}" y="{by:.1}" width="{bw:.1}" height="{bh:.1}" rx="3" fill="#1d4ed8" stroke="#60a5fa" stroke-width="1" />
  <text x="{cx:.1}" y="{t1:.1}" text-anchor="middle" font-family="sans-serif" font-size="8.5" font-weight="bold" fill="#f8fafc">{art}</text>
  <text x="{cx:.1}" y="{t2:.1}" text-anchor="middle" font-family="sans-serif" font-size="7.5" fill="#bfdbfe">{des}</text>
"##,
            x = x, y = y, w = w, h = h,
            bx = bx, by = by, bw = bw, bh = bh,
            cx = cx, t1 = by + bh * 0.44, t2 = by + bh * 0.56,
            art = esc(&dev.article), des = esc(&dev.designation),
        ));
        return s;
    }

    // Обычные модульные аппараты (Hager, ETI, ZUBR, АВР, расцепитель MX)
    let plastron_h = (h * 0.52).min(h - 24.0);
    let py = cy - plastron_h * 0.5;
    let handle_col = if dev.is_shunt_trip() || art_up.contains("ETIMAT10") {
        "#1e293b"
    } else if art_up.contains("ETIMAT6") {
        "#94a3b8"
    } else if dev.category == DeviceCategory::Rcd || dev.category == DeviceCategory::Rcbo {
        "#1d4ed8"
    } else {
        "#334155"
    };

    s.push_str(&format!(
        r##"  <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="3" fill="#f1f5f9" stroke="#64748b" stroke-width="1" />
  <rect x="{px:.1}" y="{py:.1}" width="{pw:.1}" height="{ph:.1}" rx="1.5" fill="#ffffff" stroke="#cbd5e1" stroke-width="0.9" />
  <rect x="{hx:.1}" y="{hy:.1}" width="{hw:.1}" height="{hh:.1}" rx="2" fill="{hcol}" />
  <text x="{cx:.1}" y="{td:.1}" text-anchor="middle" font-family="sans-serif" font-size="9.5" font-weight="bold" fill="#0f172a">{des}</text>
  <text x="{cx:.1}" y="{tr:.1}" text-anchor="middle" font-family="sans-serif" font-size="8" fill="#1d4ed8">{rat}</text>
  <text x="{cx:.1}" y="{ta:.1}" text-anchor="middle" font-family="sans-serif" font-size="7" fill="#64748b">{art}</text>
"##,
        x = x, y = y, w = w, h = h,
        px = x + 1.2, py = py, pw = w - 2.4, ph = plastron_h,
        hx = x + w * 0.14, hy = cy - 4.0, hw = w * 0.72, hh = 11.0,
        hcol = handle_col,
        cx = cx, td = py + 11.5, tr = py + 22.0, ta = py + plastron_h - 4.5,
        des = esc(&dev.designation), rat = esc(&dev.rating), art = esc(&dev.article),
    ));

    // Разделители полюсов для многополюсных аппаратов
    let poles = dev.pole_count();
    if poles >= 2 {
        let step = w / poles as f32;
        for i in 1..poles {
            let lx = x + step * i as f32;
            s.push_str(&format!(
                r##"  <line x1="{lx:.1}" y1="{y:.1}" x2="{lx:.1}" y2="{yb:.1}" stroke="#cbd5e1" stroke-width="0.7" />
"##,
                lx = lx, y = y + 2.0, yb = y + h - 2.0,
            ));
        }
    }

    s
}

/// Генерирует векторный SVG монтажной схемы щита (все DIN-рейки, модули, клеммы и цветные провода).
pub fn render_mounting_svg(project: &Project, enc: &EnclosurePreset) -> String {
    let px_per_mm = 2.0_f32;
    let rail_width_px = enc.rail_width_mm() * px_per_mm + 16.0;
    let rail_height_px = (112.0_f32 * px_per_mm).max(160.0);
    let side_pad = 44.0_f32;
    let top_pad = 24.0_f32;
    let row_header_h = 20.0_f32;
    let row_gap = 26.0_f32;
    let sec_div_w = 28.0_f32;
    let sections = enc.sections.max(1);

    let total_w = side_pad * 2.0
        + sections as f32 * rail_width_px
        + (sections.saturating_sub(1) as f32) * sec_div_w;
    let total_h = top_pad
        + enc.rows as f32 * (row_header_h + rail_height_px + row_gap)
        + 16.0;

    let mut geom = WiringGeometry::default();
    let mut body_svg = String::new();

    for sec in 0..sections {
        let sec_x = side_pad + sec as f32 * (rail_width_px + sec_div_w);

        if sec > 0 {
            let div_x = sec_x - sec_div_w * 0.5 - 5.0;
            body_svg.push_str(&format!(
                r##"  <rect x="{dx:.1}" y="{dy:.1}" width="10" height="{dh:.1}" rx="3" fill="#cbd5e1" stroke="#64748b" stroke-width="1" />
"##,
                dx = div_x, dy = top_pad, dh = total_h - top_pad - 24.0,
            ));
        }

        for row in 0..enc.rows {
            let rail_idx = enc.rail_index(sec, row);
            if rail_idx >= project.rows.len() {
                continue;
            }
            let row_y = top_pad + row as f32 * (row_header_h + rail_height_px + row_gap);
            let rail_rect = egui::Rect::from_min_size(
                egui::pos2(sec_x, row_y + row_header_h),
                egui::vec2(rail_width_px, rail_height_px),
            );
            geom.rail_rects.insert(rail_idx, rail_rect);

            let used_mm = project.rows[rail_idx].used_width_mm();
            let lbl = format!(
                "{} ({:.1} / {} М • {:.0} мм)",
                enc.rail_label(rail_idx),
                used_mm / 18.0,
                enc.modules_per_row,
                used_mm
            );
            body_svg.push_str(&format!(
                r##"  <text x="{lx:.1}" y="{ly:.1}" font-family="sans-serif" font-size="11" font-weight="bold" fill="#334155">{lbl}</text>
  <rect x="{rx:.1}" y="{ry:.1}" width="{rw:.1}" height="{rh:.1}" rx="6" fill="#f8fafc" stroke="#94a3b8" stroke-width="1.4" />
  <rect x="{dx:.1}" y="{dy:.1}" width="{dw:.1}" height="24" fill="#cbd5e1" stroke="#94a3b8" stroke-width="0.8" />
"##,
                lx = rail_rect.left() + 4.0,
                ly = row_y + 13.0,
                lbl = esc(&lbl),
                rx = rail_rect.left(),
                ry = rail_rect.top(),
                rw = rail_rect.width(),
                rh = rail_rect.height(),
                dx = rail_rect.left() + 4.0,
                dy = rail_rect.center().y - 12.0,
                dw = rail_rect.width() - 8.0,
            ));

            // Модульная сетка
            let start_x = rail_rect.left() + 8.0;
            for m in 0..=enc.modules_per_row {
                let gx = start_x + m as f32 * 18.0 * px_per_mm;
                body_svg.push_str(&format!(
                    r##"  <line x1="{gx:.1}" y1="{y1:.1}" x2="{gx:.1}" y2="{y2:.1}" stroke="#e2e8f0" stroke-width="0.8" />
"##,
                    gx = gx, y1 = rail_rect.top() + 8.0, y2 = rail_rect.bottom() - 8.0,
                ));
            }

            // Аппараты на рейке
            let mut cursor_x = start_x;
            let mut slot_xs = vec![start_x];
            for dev in &project.rows[rail_idx].devices {
                let w = dev.physical_width_mm() * px_per_mm;
                let dev_h = (dev.height_mm * px_per_mm).min(rail_height_px - 6.0);
                let top_y = rail_rect.center().y - dev_h * 0.5;
                let dev_rect = egui::Rect::from_min_size(
                    egui::pos2(cursor_x + 0.75, top_y),
                    egui::vec2((w - 1.5).max(12.0), dev_h),
                );
                collect_device_terminals(&mut geom, dev, rail_idx, dev_rect);
                body_svg.push_str(&svg_device_front(dev_rect, dev));
                cursor_x += w;
                slot_xs.push(cursor_x);
            }
            geom.rail_seams.insert(rail_idx, slot_xs);
        }
    }

    // Клеммы (аккуратные винты)
    for &pos in geom.terminals.values() {
        body_svg.push_str(&format!(
            r##"  <circle cx="{x:.1}" cy="{y:.1}" r="3.4" fill="#ffffff" stroke="#64748b" stroke-width="0.9" />
"##,
            x = pos.x, y = pos.y,
        ));
    }

    // Монтажные провода поверх модулей
    for w in &project.wires {
        if let (Some(&p1), Some(&p2)) = (geom.terminals.get(&w.from), geom.terminals.get(&w.to)) {
            let pts = route_wire_points(p1, p2, w, px_per_mm, &geom);
            if pts.len() < 2 {
                continue;
            }
            let pts_str: String = pts
                .iter()
                .map(|p| format!("{:.1},{:.1}", p.x, p.y))
                .collect::<Vec<_>>()
                .join(" ");
            let col = color_hex(w.color);
            let halo = if w.color == WireColor::L1 { "#78350f" } else { "#ffffff" };
            let halo_w = if w.color == WireColor::L1 { "4.6" } else { "5.4" };
            body_svg.push_str(&format!(
                r##"  <polyline points="{pts}" fill="none" stroke="{halo}" stroke-width="{hw}" stroke-linejoin="round" stroke-linecap="round" />
  <polyline points="{pts}" fill="none" stroke="{col}" stroke-width="3.0" stroke-linejoin="round" stroke-linecap="round" />
"##,
                pts = pts_str, halo = halo, hw = halo_w, col = col,
            ));
            if w.color == WireColor::PE {
                body_svg.push_str(&format!(
                    r##"  <polyline points="{pts}" fill="none" stroke="#facc15" stroke-width="2.2" stroke-dasharray="5,6" stroke-linejoin="round" />
"##,
                    pts = pts_str,
                ));
            }
            if let Some(&first) = pts.first() {
                body_svg.push_str(&format!(
                    r##"  <circle cx="{x:.1}" cy="{y:.1}" r="3.8" fill="{col}" stroke="{halo}" stroke-width="1" />
"##,
                    x = first.x, y = first.y, col = col, halo = halo,
                ));
            }
            if let Some(&last) = pts.last() {
                body_svg.push_str(&format!(
                    r##"  <circle cx="{x:.1}" cy="{y:.1}" r="3.8" fill="{col}" stroke="{halo}" stroke-width="1" />
"##,
                    x = last.x, y = last.y, col = col, halo = halo,
                ));
            }
        }
    }

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.0} {h:.0}" width="{w:.0}" height="{h:.0}">
  <rect x="0" y="0" width="{w:.0}" height="{h:.0}" fill="#ffffff" />
{body}</svg>"##,
        w = total_w,
        h = total_h,
        body = body_svg,
    )
}

/// Экспортирует готовый к печати 3-страничный альбом проекта (`print_project.html`):
/// 1) Монтажная схема щита с проводами;
/// 2) Однолинейная схема по ГОСТ/ДСТУ;
/// 3) Спецификация оборудования и таблица соединений.
pub fn export_printable_project_html(
    project: &Project,
    enc: &EnclosurePreset,
    output_path: &Path,
) -> Result<(), String> {
    let mounting_svg = render_mounting_svg(project, enc);
    let schematic_svg = render_schematic_svg(project, enc);

    // Сводка спецификации (группировка по артикулу)
    let mut bom: BTreeMap<String, (String, String, String, String, usize, Vec<String>)> =
        BTreeMap::new();
    for dev in project.all_devices() {
        let entry = bom.entry(dev.article.clone()).or_insert_with(|| {
            (
                dev.brand.clone(),
                dev.name.clone(),
                dev.rating.clone(),
                dev.poles.clone(),
                0,
                Vec::new(),
            )
        });
        entry.4 += 1;
        entry.5.push(dev.designation.clone());
    }

    let mut bom_rows = String::new();
    bom_rows.push_str(&format!(
        "<tr><td>1</td><td><b>{}</b></td><td>{}</td><td>Корпус щита ({}×{}М, секцій: {})</td><td>—</td><td>—</td><td><b>1</b></td><td>Щит</td></tr>\n",
        esc(&enc.id),
        esc(&enc.series),
        enc.rows,
        enc.modules_per_row,
        enc.sections.max(1),
    ));
    for (idx, (art, (brand, name, rating, poles, qty, desigs))) in bom.iter().enumerate() {
        bom_rows.push_str(&format!(
            "<tr><td>{}</td><td><b>{}</b></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td><b>{}</b></td><td>{}</td></tr>\n",
            idx + 2,
            esc(art),
            esc(brand),
            esc(name),
            esc(rating),
            esc(poles),
            qty,
            esc(&desigs.join(", ")),
        ));
    }

    // Таблица соединений (для монтажника)
    let mut wire_rows = String::new();
    for (idx, w) in project.wires.iter().enumerate() {
        let hex = color_hex(w.color);
        wire_rows.push_str(&format!(
            "<tr><td>{}</td><td><span class=\"swatch\" style=\"background:{}\"></span>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            idx + 1,
            hex,
            esc(w.color.full_label_ru()),
            esc(&describe_term(project, w.from)),
            esc(&describe_term(project, w.to)),
            esc(&w.label),
        ));
    }

    let wire_table_block = if project.wires.is_empty() {
        String::new()
    } else {
        format!(
            r##"<h3>Таблиця монтажних з'єднань ({cnt} шт.)</h3>
<table class="data">
  <thead><tr><th>№</th><th>Жила / колір</th><th>Звідки</th><th>Куди</th><th>Примітка</th></tr></thead>
  <tbody>{rows}</tbody>
</table>"##,
            cnt = project.wires.len(),
            rows = wire_rows,
        )
    };

    // Автоматический подбор оптимального формата и ориентации для каждого листа:
    // - Монтажная схема: если щит высокий (1 секция, >=3 рядов) -> A3 книжная; если широкий (2 секции) -> A3 альбомная
    let mount_is_portrait = enc.sections <= 1 && enc.rows >= 3;
    let auto_mount_css = if mount_is_portrait { "A3 portrait" } else { "A3 landscape" };
    let auto_mount_w = if mount_is_portrait { "277mm" } else { "400mm" };
    let auto_mount_h = if mount_is_portrait { "376mm" } else { "254mm" };

    // - Однолинейная схема: если много линий (>14) -> A2 альбомная, иначе A3 альбомная
    let out_cnt = project.all_devices().len();
    let auto_sch_css = if out_cnt > 18 { "A2 landscape" } else { "A3 landscape" };
    let auto_sch_w = if out_cnt > 18 { "574mm" } else { "400mm" };
    let auto_sch_h = if out_cnt > 18 { "376mm" } else { "254mm" };

    let html = format!(
        r##"<!DOCTYPE html>
<html lang="ru">
<head>
<meta charset="UTF-8" />
<title>{title} — Альбом для друку</title>
<style>
  * {{ box-sizing: border-box; -webkit-print-color-adjust: exact !important; print-color-adjust: exact !important; }}
  body {{ font-family: "Segoe UI", Arial, sans-serif; color: #0f172a; background: #cbd5e1; margin: 0; padding: 16px; }}
  .toolbar {{ position: sticky; top: 0; z-index: 20; background: #0f172a; color: #fff; padding: 10px 16px; border-radius: 8px; display: flex; flex-wrap: wrap; gap: 12px; align-items: center; justify-content: space-between; margin-bottom: 18px; box-shadow: 0 4px 14px rgba(0,0,0,0.25); }}
  .toolbar-controls {{ display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }}
  .toolbar label {{ font-size: 13px; color: #cbd5e1; }}
  .toolbar select {{ background: #1e293b; color: #fff; border: 1px solid #475569; padding: 6px 10px; border-radius: 6px; font-size: 13px; cursor: pointer; }}
  .toolbar button {{ background: #2563eb; color: #fff; border: none; padding: 8px 18px; border-radius: 6px; font-size: 14px; font-weight: 600; cursor: pointer; }}
  .toolbar button:hover {{ background: #1d4ed8; }}
  .sheet {{ background: #fff; margin: 0 auto 20px auto; padding: 10mm; border-radius: 4px; box-shadow: 0 3px 14px rgba(0,0,0,0.16); page-break-after: always; }}
  .sheet:last-child {{ page-break-after: auto; }}
  .sheet-mount {{ page: page-mount; width: var(--mount-w, {amw}); }}
  .sheet-sch {{ page: page-sch; width: var(--sch-w, {asw}); }}
  .sheet-bom {{ page: page-bom; width: var(--bom-w, 277mm); }}
  .sheet-head {{ display: flex; justify-content: space-between; align-items: baseline; border-bottom: 2px solid #0f172a; padding-bottom: 4px; margin-bottom: 8px; }}
  .sheet-head h2 {{ margin: 0; font-size: 16px; }}
  .sheet-head span {{ font-size: 12px; color: #475569; }}
  .svg-wrap {{ text-align: center; width: 100%; }}
  .sheet-mount .svg-wrap svg {{ width: 100%; height: auto; max-height: var(--mount-h, {amh}); }}
  .sheet-sch .svg-wrap svg {{ width: 100%; height: auto; max-height: var(--sch-h, {ash}); }}
  .legend {{ display: flex; flex-wrap: wrap; gap: 16px; font-size: 12px; margin-top: 10px; padding-top: 8px; border-top: 1px solid #cbd5e1; }}
  .swatch {{ display: inline-block; width: 16px; height: 11px; border-radius: 2px; border: 1px solid #334155; vertical-align: middle; margin-right: 6px; -webkit-print-color-adjust: exact !important; print-color-adjust: exact !important; }}
  table.data {{ width: 100%; border-collapse: collapse; font-size: 11.5px; margin-top: 8px; }}
  table.data th, table.data td {{ border: 1px solid #94a3b8; padding: 5px 8px; text-align: left; }}
  table.data th {{ background: #f1f5f9; font-weight: 600; }}
  h3 {{ margin: 16px 0 6px 0; font-size: 14px; }}
  @media print {{
    body {{ background: #fff; padding: 0; }}
    .toolbar {{ display: none !important; }}
    .sheet {{ width: 100% !important; margin: 0; padding: 0; box-shadow: none; border-radius: 0; }}
  }}
</style>
<style id="dynamic-page-style">
  @page page-mount {{ size: {am_css}; margin: 8mm; }}
  @page page-sch {{ size: {as_css}; margin: 8mm; }}
  @page page-bom {{ size: A4 portrait; margin: 10mm; }}
</style>
</head>
<body>
<div class="toolbar">
  <div><b>{title}</b> • Щит: {enc_name}</div>
  <div class="toolbar-controls">
    <label for="fmt">Формат аркуша:</label>
    <select id="fmt" onchange="applyFormat(this.value)">
      <option value="auto" selected>Авто (Монтажна {am_css} / Однолінійна {as_css} / Спец. A4)</option>
      <option value="A3_land">A3 Альбомна (420×297 мм)</option>
      <option value="A3_port">A3 Книжкова (297×420 мм)</option>
      <option value="A2_land">A2 Альбомна (594×420 мм)</option>
      <option value="A1_land">A1 Альбомна (841×594 мм)</option>
      <option value="A4_port">A4 Книжкова (210×297 мм)</option>
      <option value="A4_land">A4 Альбомна (297×210 мм)</option>
    </select>
    <button onclick="window.print()">Друк / Зберегти у PDF</button>
  </div>
</div>

<section class="sheet sheet-mount">
  <div class="sheet-head">
    <h2>Аркуш 1. Монтажна схема щита — {title}</h2>
    <span>Корпус: {enc_name}</span>
  </div>
  <div class="svg-wrap">{mounting_svg}</div>
  <div class="legend">
    <span><span class="swatch" style="background:#eab308"></span>L1 (жовтий)</span>
    <span><span class="swatch" style="background:#16a34a"></span>L2 (зелений)</span>
    <span><span class="swatch" style="background:#dc2626"></span>L3 (червоний)</span>
    <span><span class="swatch" style="background:#2563eb"></span>N (синій)</span>
    <span><span class="swatch" style="background:repeating-linear-gradient(45deg,#15803d,#15803d 4px,#facc15 4px,#facc15 8px)"></span>PE (жовто-зелений)</span>
    <span><span class="swatch" style="background:#9333ea"></span>Кер. / Пожежа (фіолетовий)</span>
  </div>
</section>

<section class="sheet sheet-sch">
  <div class="sheet-head">
    <h2>Аркуш 2. Схема електрична однолінійна — {title}</h2>
    <span>ДСТУ / ГОСТ</span>
  </div>
  <div class="svg-wrap">{schematic_svg}</div>
</section>

<section class="sheet sheet-bom">
  <div class="sheet-head">
    <h2>Аркуш 3. Специфікація обладнання та з'єднань — {title}</h2>
    <span>Усього апаратів: {dev_cnt}</span>
  </div>
  <table class="data">
    <thead>
      <tr><th>№</th><th>Артикул</th><th>Бренд</th><th>Найменування</th><th>Номінал</th><th>Полюси</th><th>К-сть</th><th>Позначення</th></tr>
    </thead>
    <tbody>
      {bom_rows}
    </tbody>
  </table>
  {wire_table_block}
</section>

<script>
const PRESETS = {{
  auto: {{
    css: `@page page-mount {{ size: {am_css}; margin: 8mm; }}
          @page page-sch {{ size: {as_css}; margin: 8mm; }}
          @page page-bom {{ size: A4 portrait; margin: 10mm; }}`,
    mw: "{amw}", mh: "{amh}", sw: "{asw}", sh: "{ash}", bw: "190mm"
  }},
  A3_land: {{
    css: `@page {{ size: A3 landscape; margin: 8mm; }}`,
    mw: "400mm", mh: "254mm", sw: "400mm", sh: "254mm", bw: "400mm"
  }},
  A3_port: {{
    css: `@page {{ size: A3 portrait; margin: 8mm; }}`,
    mw: "277mm", mh: "376mm", sw: "277mm", sh: "376mm", bw: "277mm"
  }},
  A2_land: {{
    css: `@page {{ size: A2 landscape; margin: 8mm; }}`,
    mw: "574mm", mh: "376mm", sw: "574mm", sh: "376mm", bw: "574mm"
  }},
  A1_land: {{
    css: `@page {{ size: A1 landscape; margin: 10mm; }}`,
    mw: "815mm", mh: "545mm", sw: "815mm", sh: "545mm", bw: "815mm"
  }},
  A4_port: {{
    css: `@page {{ size: A4 portrait; margin: 8mm; }}`,
    mw: "190mm", mh: "255mm", sw: "190mm", sh: "255mm", bw: "190mm"
  }},
  A4_land: {{
    css: `@page {{ size: A4 landscape; margin: 8mm; }}`,
    mw: "277mm", mh: "172mm", sw: "277mm", sh: "172mm", bw: "277mm"
  }}
}};

function applyFormat(key) {{
  const p = PRESETS[key] || PRESETS.auto;
  document.getElementById("dynamic-page-style").textContent = p.css;
  const r = document.documentElement.style;
  r.setProperty("--mount-w", p.mw);
  r.setProperty("--mount-h", p.mh);
  r.setProperty("--sch-w", p.sw);
  r.setProperty("--sch-h", p.sh);
  r.setProperty("--bom-w", p.bw);
}}
</script>
</body>
</html>
"##,
        title = esc(&project.title),
        enc_name = esc(&enc.name),
        am_css = auto_mount_css,
        as_css = auto_sch_css,
        amw = auto_mount_w,
        amh = auto_mount_h,
        asw = auto_sch_w,
        ash = auto_sch_h,
        mounting_svg = mounting_svg,
        schematic_svg = schematic_svg,
        dev_cnt = project.all_devices().len(),
        bom_rows = bom_rows,
        wire_table_block = wire_table_block,
    );

    fs::write(output_path, html).map_err(|e| format!("Помилка запису print_project.html: {e}"))?;

    // Автоматически открываем альбом в браузере Windows для немедленной печати
    #[cfg(target_os = "windows")]
    {
        if let Some(p) = output_path.to_str() {
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", p])
                .spawn();
        }
    }

    Ok(())
}
