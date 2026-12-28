use std::collections::HashMap;

use eframe::egui;

use crate::models::{BusbarPoles, PlacedDevice, TerminalRef, TerminalSide, WireColor, WireConnection};

/// Какой именно участок провода пользователь перетаскивает мышкой.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireDragAxis {
    Horizontal1, // двигается вверх/вниз (offset_y1_mm)
    Vertical,    // двигается влево/вправо (offset_x_mm)
    Horizontal2, // двигается вверх/вниз (offset_y2_mm)
}

/// Геометрия клемм, швов между модулями и DIN-реек за текущий кадр.
#[derive(Default)]
pub struct WiringGeometry {
    pub terminals: HashMap<TerminalRef, egui::Pos2>,
    pub terminal_labels: HashMap<TerminalRef, String>,
    pub rail_rects: HashMap<usize, egui::Rect>,
    /// Вертикальные стыки (швы) между аппаратами на каждой рейке (для аккуратных переходов верх<->низ).
    pub rail_seams: HashMap<usize, Vec<f32>>,
    pub device_rail: HashMap<u64, usize>,
}

/// Возвращает количество верхних и нижних клемм для конкретного модульного аппарата.
pub fn terminal_counts(dev: &PlacedDevice) -> (usize, usize) {
    let art = dev.article.to_uppercase();
    if art.starts_with("RBD") {
        // Кросс-модуль РБД: 2 вводные клеммы сверху + 6 отходящих (2 ряда × 3) снизу
        return (2, 6);
    }
    if art.contains("RESERVE") {
        return (0, 0);
    }
    if art.contains("ZUBR") {
        if art.contains("D2") {
            return (2, 2);
        }
        return (2, 3);
    }
    if dev.is_shunt_trip() {
        return (1, 1);
    }
    if dev.is_ats() {
        let p = dev.pole_count();
        if p <= 2 {
            return (4, 2);
        } else {
            return (4, 4);
        }
    }
    if art.starts_with("RD63") || art.starts_with("RD-63") || dev.name.contains("RD 63") {
        return (4, 4);
    }
    let p = dev.pole_count().clamp(1, 4);
    (p, p)
}

fn make_terminal_label(dev: &PlacedDevice, side: TerminalSide, idx: usize, total: usize) -> String {
    let art = dev.article.to_uppercase();
    if dev.is_shunt_trip() {
        let pin = if side == TerminalSide::Top { "L" } else { "N" };
        return format!("{} • {} ({})", dev.designation, side.label_ru(), pin);
    }
    if art.starts_with("RKV") && total == 2 {
        let pin = match (side, idx) {
            (TerminalSide::Top, 0) => "IN L",
            (TerminalSide::Top, _) => "IN N",
            (TerminalSide::Bottom, 0) => "OUT L",
            (TerminalSide::Bottom, _) => "OUT N",
        };
        return format!("{} • {} ({})", dev.designation, side.label_ru(), pin);
    }
    if art.contains("ZUBR") && art.contains("D2") && total == 2 {
        let pin = match (side, idx) {
            (TerminalSide::Top, 0) => "1: L вх",
            (TerminalSide::Top, _) => "3: N вх",
            (TerminalSide::Bottom, 0) => "2: L вих",
            (TerminalSide::Bottom, _) => "4: N вих",
        };
        return format!("{} • {} ({})", dev.designation, side.label_ru(), pin);
    }
    if art.contains("ZUBR") && side == TerminalSide::Bottom && total == 3 {
        let pin = match idx {
            0 => "Lвх",
            1 => "N",
            _ => "Lвих",
        };
        return format!("{} • низ ({})", dev.designation, pin);
    }
    if (dev.poles.to_uppercase().contains("3P+N") || dev.poles.to_uppercase().contains("1P+N"))
        && idx + 1 == total
    {
        return format!("{} • {} (N)", dev.designation, side.label_ru());
    }
    format!("{} • {} #{}", dev.designation, side.label_ru(), idx + 1)
}

/// Записывает экранные координаты всех клемм аппарата в `WiringGeometry`
/// (с точной привязкой к физическим гнездам РБД-80/125 и винтам автоматов).
pub fn collect_device_terminals(
    geom: &mut WiringGeometry,
    dev: &PlacedDevice,
    rail_idx: usize,
    dev_rect: egui::Rect,
) {
    geom.device_rail.insert(dev.id, rail_idx);
    let art = dev.article.to_uppercase();

    // Точная привязка к винтам АСКО-УКРЕМ ДВ-2002 (оба винта в правой половине: N на 58%, L на 83%)
    if art.starts_with("DV-2002") || art.starts_with("ДВ-2002") {
        let w = dev_rect.width();
        let h = dev_rect.height();
        let plastron_h = (h * (45.0 / 81.0)).clamp(h * 0.48, h - 18.0);
        let pl_top = dev_rect.center().y - plastron_h * 0.5;
        let pl_bot = dev_rect.center().y + plastron_h * 0.5;
        let top_y = (dev_rect.top() + pl_top) * 0.5;
        let bot_y = (pl_bot + dev_rect.bottom()) * 0.5;
        let xs = [dev_rect.left() + w * 0.58, dev_rect.left() + w * 0.83];
        let pins = ["N", "L"];
        for (i, &x) in xs.iter().enumerate() {
            let t_top = TerminalRef { device_id: dev.id, side: TerminalSide::Top, index: i };
            geom.terminals.insert(t_top, egui::pos2(x, top_y));
            geom.terminal_labels.insert(t_top, format!("{} • верх ({})", dev.designation, pins[i]));

            let t_bot = TerminalRef { device_id: dev.id, side: TerminalSide::Bottom, index: i };
            geom.terminals.insert(t_bot, egui::pos2(x, bot_y));
            geom.terminal_labels.insert(t_bot, format!("{} • низ ({})", dev.designation, pins[i]));
        }
        return;
    }

    // Точная привязка к нарисованным гнездам РБД-80 / РБД-125
    if art.starts_with("RBD") && !art.contains("250") && !art.contains("400") {
        let h = dev_rect.height();
        let ear_h = (h * 0.13).clamp(9.0, 16.0);
        let body = egui::Rect::from_min_max(
            egui::pos2(dev_rect.left() + 1.0, dev_rect.top() + ear_h * 0.85),
            egui::pos2(dev_rect.right() - 1.0, dev_rect.bottom() - ear_h * 0.85),
        );
        let cover = body.shrink2(egui::vec2(2.0, 2.0));
        let ch = cover.height();

        let in_y = cover.top() + ch * 0.20;
        let top_pts = [
            egui::pos2(cover.left() + cover.width() * 0.36, in_y),
            egui::pos2(cover.left() + cover.width() * 0.76, in_y - 1.0),
        ];
        for (i, pos) in top_pts.into_iter().enumerate() {
            let tref = TerminalRef {
                device_id: dev.id,
                side: TerminalSide::Top,
                index: i,
            };
            geom.terminals.insert(tref, pos);
            geom.terminal_labels
                .insert(tref, make_terminal_label(dev, TerminalSide::Top, i, 2));
        }

        let cols = 3;
        let col_step = (cover.width() - 6.0) / cols as f32;
        let row2_y = cover.top() + ch * 0.87;
        let row1_y = cover.top() + ch * 0.71;
        for c in 0..cols {
            let sx = cover.left() + 3.0 + col_step * (c as f32 + 0.5);
            // Нижний ряд (индексы 0, 1, 2)
            let t_bot = TerminalRef {
                device_id: dev.id,
                side: TerminalSide::Bottom,
                index: c,
            };
            geom.terminals.insert(t_bot, egui::pos2(sx, row2_y));
            geom.terminal_labels
                .insert(t_bot, make_terminal_label(dev, TerminalSide::Bottom, c, 6));
            // Верхний выходной ряд (индексы 3, 4, 5)
            let t_up = TerminalRef {
                device_id: dev.id,
                side: TerminalSide::Bottom,
                index: c + 3,
            };
            geom.terminals.insert(t_up, egui::pos2(sx, row1_y));
            geom.terminal_labels
                .insert(t_up, make_terminal_label(dev, TerminalSide::Bottom, c + 3, 6));
        }
        return;
    }

    let (top_n, bot_n) = terminal_counts(dev);
    let top_y = dev_rect.top() + (dev_rect.height() * 0.105).clamp(6.0, 14.0);
    let bot_y = dev_rect.bottom() - (dev_rect.height() * 0.105).clamp(6.0, 14.0);

    if top_n > 0 {
        let step = dev_rect.width() / top_n as f32;
        for i in 0..top_n {
            let x = dev_rect.left() + step * (i as f32 + 0.5);
            let tref = TerminalRef {
                device_id: dev.id,
                side: TerminalSide::Top,
                index: i,
            };
            geom.terminals.insert(tref, egui::pos2(x, top_y));
            geom.terminal_labels
                .insert(tref, make_terminal_label(dev, TerminalSide::Top, i, top_n));
        }
    }

    if bot_n > 0 {
        let step = dev_rect.width() / bot_n as f32;
        for i in 0..bot_n {
            let x = dev_rect.left() + step * (i as f32 + 0.5);
            let tref = TerminalRef {
                device_id: dev.id,
                side: TerminalSide::Bottom,
                index: i,
            };
            geom.terminals.insert(tref, egui::pos2(x, bot_y));
            geom.terminal_labels
                .insert(tref, make_terminal_label(dev, TerminalSide::Bottom, i, bot_n));
        }
    }
}

pub fn wire_color32(c: WireColor) -> egui::Color32 {
    let (r, g, b) = c.rgb();
    egui::Color32::from_rgb(r, g, b)
}

/// Проверяет, являются ли две рейки соседними по вертикали в одной секции
/// (между ними нет другой рейки).
fn are_adjacent_vertical_rails(
    r1: usize,
    r2: usize,
    geom: &WiringGeometry,
) -> Option<(egui::Rect, egui::Rect, bool)> {
    let rr1 = *geom.rail_rects.get(&r1)?;
    let rr2 = *geom.rail_rects.get(&r2)?;
    if (rr1.left() - rr2.left()).abs() > 24.0 {
        return None;
    }
    let (upper, lower, r1_is_upper) = if rr1.top() < rr2.top() {
        (rr1, rr2, true)
    } else {
        (rr2, rr1, false)
    };
    // Проверяем, нет ли промежуточной рейки в той же секции между upper и lower
    let has_between = geom.rail_rects.values().any(|other| {
        (other.left() - upper.left()).abs() <= 24.0
            && other.top() > upper.bottom() - 4.0
            && other.bottom() < lower.top() + 4.0
    });
    if has_between {
        None
    } else {
        Some((upper, lower, r1_is_upper))
    }
}

/// Находит ближайший вертикальный стык между аппаратами на рейке `rail_idx` к точке `target_x`.
fn nearest_seam_x(rail_idx: usize, target_x: f32, geom: &WiringGeometry) -> f32 {
    if let Some(seams) = geom.rail_seams.get(&rail_idx) {
        if let Some(&best) = seams
            .iter()
            .min_by(|a, b| ((**a - target_x).abs()).total_cmp(&((**b - target_x).abs())))
        {
            return best;
        }
    }
    target_x
}

/// Строит аккуратную ортогональную трассу провода через кабель-каналы щита:
/// 1) Соседние ряды (низ верхнего <-> верх нижнего) — напрямую через межрядный канал;
/// 2) Одна рейка (верх <-> низ) — вертикальный переход по ближайшему шву между модулями;
/// 3) Дальние ряды (через ряд, например Ряд 1 -> Ряд 3) — через внешний боковой кабель-канал с разведением дорожек.
pub fn route_wire_points(
    p1: egui::Pos2,
    p2: egui::Pos2,
    wire: &WireConnection,
    px_per_mm: f32,
    geom: &WiringGeometry,
) -> Vec<egui::Pos2> {
    let t1 = wire.from;
    let t2 = wire.to;
    let lane = wire.lane;
    let dy1 = wire.offset_y1_mm * px_per_mm;
    let dx = wire.offset_x_mm * px_per_mm;
    let dy2 = wire.offset_y2_mm * px_per_mm;

    let r1 = geom.device_rail.get(&t1.device_id).copied();
    let r2 = geom.device_rail.get(&t2.device_id).copied();
    let lane_px = lane as f32 * 5.0_f32;

    let duct_y = |p: egui::Pos2, side: TerminalSide, rail_opt: Option<usize>| -> f32 {
        if let Some(rr) = rail_opt.and_then(|ri| geom.rail_rects.get(&ri)) {
            match side {
                TerminalSide::Top => (rr.top() + 9.0 + lane_px).min(p.y - 10.0),
                TerminalSide::Bottom => (rr.bottom() - 9.0 + lane_px).max(p.y + 10.0),
            }
        } else {
            match side {
                TerminalSide::Top => p.y - 18.0 + lane_px,
                TerminalSide::Bottom => p.y + 18.0 + lane_px,
            }
        }
    };

    let y1_d = duct_y(p1, t1.side, r1);
    let y2_d = duct_y(p2, t2.side, r2);

    // 1. Одна и та же DIN-рейка
    if let (Some(ri1), Some(ri2)) = (r1, r2) {
        if ri1 == ri2 {
            if t1.side == t2.side {
                let y_bus = match t1.side {
                    TerminalSide::Top => y1_d.min(y2_d),
                    TerminalSide::Bottom => y1_d.max(y2_d),
                } + dy1;
                return vec![p1, egui::pos2(p1.x, y_bus), egui::pos2(p2.x, y_bus), p2];
            } else {
                // Верх <-> низ на одной рейке: ведем вертикаль строго по стыку между модулями!
                let target_x = (p1.x + p2.x) * 0.5;
                let seam_x = nearest_seam_x(ri1, target_x, geom)
                    + (lane as f32 * 3.0).clamp(-6.0, 6.0)
                    + dx;
                let y1 = y1_d + dy1;
                let y2 = y2_d + dy2;
                return vec![
                    p1,
                    egui::pos2(p1.x, y1),
                    egui::pos2(seam_x, y1),
                    egui::pos2(seam_x, y2),
                    egui::pos2(p2.x, y2),
                    p2,
                ];
            }
        }

        // 2. Соседние ряды в одной секции: низ верхнего ряда <-> верх нижнего ряда -> НАПРЯМУЮ через межрядный канал!
        if let Some((upper, lower, r1_is_upper)) = are_adjacent_vertical_rails(ri1, ri2, geom) {
            let direct_facing = (r1_is_upper && t1.side == TerminalSide::Bottom && t2.side == TerminalSide::Top)
                || (!r1_is_upper && t1.side == TerminalSide::Top && t2.side == TerminalSide::Bottom);
            if direct_facing {
                let y_gap = (upper.bottom() + lower.top()) * 0.5 + lane_px * 0.85;
                let y_mid = y_gap.clamp(upper.bottom() - 4.0, lower.top() + 8.0) + dy1;
                return vec![p1, egui::pos2(p1.x, y_mid), egui::pos2(p2.x, y_mid), p2];
            }
        }
    }

    // 3. Дальние ряды (через ряд) или разные секции: ведем через внешний боковой или межсекционный вертикальный канал
    let track_idx = (lane as f32 + 4.0).clamp(0.0, 8.0);
    let vert_x = match (
        r1.and_then(|ri| geom.rail_rects.get(&ri)),
        r2.and_then(|ri| geom.rail_rects.get(&ri)),
    ) {
        (Some(rr1), Some(rr2)) => {
            if (rr1.left() - rr2.left()).abs() <= 24.0 {
                let avg_x = (p1.x + p2.x) * 0.5;
                if avg_x <= rr1.center().x {
                    rr1.left() - 6.0 - track_idx * 4.2
                } else {
                    rr1.right() + 6.0 + track_idx * 4.2
                }
            } else {
                let mid = if rr1.right() < rr2.left() {
                    (rr1.right() + rr2.left()) * 0.5
                } else {
                    (rr2.right() + rr1.left()) * 0.5
                };
                mid + lane_px * 0.8
            }
        }
        _ => (p1.x + p2.x) * 0.5,
    } + dx;

    let y1 = y1_d + dy1;
    let y2 = y2_d + dy2;
    vec![
        p1,
        egui::pos2(p1.x, y1),
        egui::pos2(vert_x, y1),
        egui::pos2(vert_x, y2),
        egui::pos2(p2.x, y2),
        p2,
    ]
}

/// Возвращает минимальное расстояние от точки `p` до ломаной и ось перетаскивания ближайшего сегмента.
pub fn hit_test_wire_polyline(p: egui::Pos2, pts: &[egui::Pos2]) -> (f32, Option<WireDragAxis>) {
    let mut best_d = f32::MAX;
    let mut best_seg: Option<usize> = None;
    for (idx, w) in pts.windows(2).enumerate() {
        let a = w[0];
        let b = w[1];
        let ab = b - a;
        let len_sq = ab.length_sq();
        let t = if len_sq <= 1e-4 {
            0.0_f32
        } else {
            ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0)
        };
        let proj = a + ab * t;
        let d = (p - proj).length();
        if d < best_d {
            best_d = d;
            best_seg = Some(idx);
        }
    }
    let axis = match (pts.len(), best_seg) {
        (4, Some(1)) => Some(WireDragAxis::Horizontal1),
        (6, Some(1)) => Some(WireDragAxis::Horizontal1),
        (6, Some(2)) => Some(WireDragAxis::Vertical),
        (6, Some(3)) => Some(WireDragAxis::Horizontal2),
        _ => None,
    };
    (best_d, axis)
}

/// Строит превью-трассу от выбранной стартовой клеммы до курсора мыши.
pub fn route_preview_points(
    p1: egui::Pos2,
    t1: TerminalRef,
    mouse: egui::Pos2,
    geom: &WiringGeometry,
) -> Vec<egui::Pos2> {
    let r1 = geom.device_rail.get(&t1.device_id).copied();
    let y1_d = if let Some(rr) = r1.and_then(|ri| geom.rail_rects.get(&ri)) {
        match t1.side {
            TerminalSide::Top => (rr.top() + 9.0).min(p1.y - 10.0),
            TerminalSide::Bottom => (rr.bottom() - 9.0).max(p1.y + 10.0),
        }
    } else {
        match t1.side {
            TerminalSide::Top => p1.y - 18.0,
            TerminalSide::Bottom => p1.y + 18.0,
        }
    };
    vec![p1, egui::pos2(p1.x, y1_d), egui::pos2(mouse.x, y1_d), mouse]
}

/// Рисует один провод (с белой/темной окантовкой для читаемости желтого L1 и пересечений, плюс полосы PE).
pub fn draw_wire_polyline(
    painter: &egui::Painter,
    pts: &[egui::Pos2],
    color: WireColor,
    is_selected: bool,
    is_hovered: bool,
    badge_text: Option<&str>,
) {
    if pts.len() < 2 {
        return;
    }
    let base_w = if is_selected {
        4.2_f32
    } else if is_hovered {
        3.6_f32
    } else {
        2.7_f32
    };
    let halo_col = if is_selected {
        egui::Color32::from_rgba_unmultiplied(59, 130, 246, 230)
    } else if color == WireColor::L1 {
        // Для желтого провода тонкая темная окантовка делает его супер-контрастным на белом фоне!
        egui::Color32::from_rgba_unmultiplied(120, 53, 15, 195)
    } else {
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 225)
    };
    let halo_w = if color == WireColor::L1 && !is_selected {
        base_w + 1.5
    } else {
        base_w + 2.4
    };
    let halo_stroke = egui::Stroke::new(halo_w, halo_col);
    let main_col = wire_color32(color);
    let main_stroke = egui::Stroke::new(base_w, main_col);

    for seg in pts.windows(2) {
        painter.line_segment([seg[0], seg[1]], halo_stroke);
    }
    for seg in pts.windows(2) {
        painter.line_segment([seg[0], seg[1]], main_stroke);
    }

    if color == WireColor::PE {
        let yel = egui::Stroke::new((base_w - 0.5).max(1.5), egui::Color32::from_rgb(250, 204, 21));
        for seg in pts.windows(2) {
            let a = seg[0];
            let b = seg[1];
            let v = b - a;
            let len = v.length();
            if len < 4.0 {
                continue;
            }
            let dir = v / len;
            let mut d = 4.0_f32;
            while d < len {
                let d2 = (d + 5.0).min(len);
                painter.line_segment([a + dir * d, a + dir * d2], yel);
                d += 11.0;
            }
        }
    }

    let dot_r = if is_selected { 4.2_f32 } else { 3.2_f32 };
    let dot_ring = if color == WireColor::L1 {
        egui::Color32::from_rgb(120, 53, 15)
    } else {
        egui::Color32::WHITE
    };
    if let Some(&first) = pts.first() {
        painter.circle_filled(first, dot_r + 1.0, dot_ring);
        painter.circle_filled(first, dot_r, main_col);
    }
    if let Some(&last) = pts.last() {
        painter.circle_filled(last, dot_r + 1.0, dot_ring);
        painter.circle_filled(last, dot_r, main_col);
    }

    if let Some(txt) = badge_text {
        if !txt.is_empty() && (is_selected || is_hovered) {
            let mut best_mid = pts[pts.len() / 2];
            let mut best_len = 0.0_f32;
            for seg in pts.windows(2) {
                let l = (seg[1] - seg[0]).length();
                if l > best_len {
                    best_len = l;
                    best_mid = egui::pos2((seg[0].x + seg[1].x) * 0.5, (seg[0].y + seg[1].y) * 0.5);
                }
            }
            let bw = (txt.chars().count() as f32 * 6.0 + 10.0).clamp(32.0, 120.0);
            let rect = egui::Rect::from_center_size(best_mid, egui::vec2(bw, 16.0));
            painter.rect_filled(rect, 4.0_f32, egui::Color32::from_rgb(15, 23, 42));
            painter.rect_stroke(rect, 4.0_f32, egui::Stroke::new(1.0_f32, egui::Color32::WHITE));
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                txt,
                egui::FontId::proportional(9.5),
                egui::Color32::WHITE,
            );
        }
    }
}

/// Подбирает свободный номер дорожки `lane` для нового провода, чтобы параллельные линии раскладывались веером.
pub fn pick_auto_lane(
    existing: &[WireConnection],
    from: TerminalRef,
    to: TerminalRef,
    geom: &WiringGeometry,
) -> i8 {
    let r1 = geom.device_rail.get(&from.device_id).copied();
    let r2 = geom.device_rail.get(&to.device_id).copied();
    let mut used_lanes: Vec<i8> = Vec::new();
    for w in existing {
        let wr1 = geom.device_rail.get(&w.from.device_id).copied();
        let wr2 = geom.device_rail.get(&w.to.device_id).copied();
        let shares_duct = (wr1 == r1 && w.from.side == from.side)
            || (wr2 == r2 && w.to.side == to.side)
            || (wr1 == r2 && w.from.side == to.side)
            || (wr2 == r1 && w.to.side == from.side)
            || (r1 != r2 && wr1 != wr2);
        if shares_duct {
            used_lanes.push(w.lane);
        }
    }
    for candidate in [0_i8, 1, -1, 2, -2, 3, -3, 4, -4] {
        if !used_lanes.contains(&candidate) {
            return candidate;
        }
    }
    0
}

/// Регистрирует точки подключения проводов для клеммника Hager QuickConnect на верхней/нижней планке.
pub fn collect_terminal_bar_terminals(
    dev: &PlacedDevice,
    rect: egui::Rect,
    virtual_rail_idx: usize,
    is_top_bar: bool,
    geom: &mut WiringGeometry,
) {
    let art = dev.article.to_uppercase();
    let (kind, count): (&str, usize) = {
        let k = if art.ends_with('E') {
            "PE"
        } else if art.ends_with('P') {
            "L"
        } else {
            "N"
        };
        let n = if art.contains("06") {
            2
        } else if art.contains("10") {
            3
        } else if art.contains("14") {
            4
        } else if art.contains("18") {
            5
        } else if art.contains("22") {
            6
        } else {
            3
        };
        (k, n)
    };

    let side = if is_top_bar {
        TerminalSide::Bottom
    } else {
        TerminalSide::Top
    };
    let y = if is_top_bar {
        rect.bottom() - 4.0
    } else {
        rect.top() + 4.0
    };

    geom.device_rail.insert(dev.id, virtual_rail_idx);
    for idx in 0..count {
        let x = rect.left() + rect.width() * ((idx as f32 + 0.5) / count as f32);
        let tref = TerminalRef {
            device_id: dev.id,
            side,
            index: idx,
        };
        geom.terminals.insert(tref, egui::pos2(x, y));
        geom.terminal_labels.insert(
            tref,
            format!("{} ({}) • {} #{}", dev.designation, dev.article, kind, idx + 1),
        );
    }
}

/// Возвращает экранный прямоугольник изолированного корпуса фазной шины-гребенки Hager KDN.
pub fn comb_busbar_rect(
    rail_rect: egui::Rect,
    side: TerminalSide,
    poles: BusbarPoles,
    start_mm: f32,
    length_mm: f32,
    px_per_mm: f32,
) -> egui::Rect {
    let x0 = rail_rect.left() + 8.0 + start_mm * px_per_mm;
    let w = (length_mm * px_per_mm).max(14.0 * px_per_mm);
    let bar_h = match poles {
        BusbarPoles::P1 => 8.0 * px_per_mm,
        BusbarPoles::P2 => 9.8 * px_per_mm,
        BusbarPoles::P3 => 11.2 * px_per_mm,
    }
    .clamp(11.0, 26.0);

    let y_top = match side {
        TerminalSide::Bottom => (rail_rect.center().y + 43.2 * px_per_mm).min(rail_rect.bottom() - bar_h - 1.5),
        TerminalSide::Top => (rail_rect.center().y - 43.2 * px_per_mm - bar_h).max(rail_rect.top() + 1.5),
    };
    egui::Rect::from_min_size(egui::pos2(x0, y_top), egui::vec2(w, bar_h))
}

/// Рисует реалистичную фазную шину-гребенку с медными вилками и белым корпусом Hager KDN (1P / 2P / 3P).
#[allow(clippy::too_many_arguments)]
pub fn draw_comb_busbar(
    painter: &egui::Painter,
    rail_rect: egui::Rect,
    side: TerminalSide,
    poles: BusbarPoles,
    start_mm: f32,
    length_mm: f32,
    px_per_mm: f32,
    selected: bool,
    hovered: bool,
    preview: bool,
) -> egui::Rect {
    let bar_rect = comb_busbar_rect(rail_rect, side, poles, start_mm, length_mm, px_per_mm);
    let alpha = if preview { 185u8 } else { 255u8 };

    let copper_fill = egui::Color32::from_rgba_unmultiplied(198, 118, 72, alpha);
    let copper_hi = egui::Color32::from_rgba_unmultiplied(232, 164, 118, alpha);
    let copper_dark = egui::Color32::from_rgba_unmultiplied(136, 72, 36, alpha);
    let copper_back = egui::Color32::from_rgba_unmultiplied(164, 92, 52, alpha);

    // 1. Медные вилки (шаг 18 мм) — входят в нижние (или верхние) клеммы автоматов
    let pitch_px = 18.0 * px_per_mm;
    let fork_w = (7.2 * px_per_mm).clamp(7.0, 18.0);
    let fork_h = (6.8 * px_per_mm).clamp(7.0, 18.0);
    let prong_w = (fork_w * 0.28).max(1.8);
    let n_teeth = ((length_mm / 18.0).round() as usize).max(1);
    let actual_step = if n_teeth > 1 {
        (bar_rect.width() - pitch_px).max(0.0) / (n_teeth - 1) as f32
    } else {
        0.0
    };

    for i in 0..n_teeth {
        let fx = if n_teeth == 1 {
            bar_rect.center().x
        } else {
            bar_rect.left() + pitch_px * 0.5 + i as f32 * actual_step
        };

        // Для 2P/3P показываем лёгкий объёмный второй ряд медных шин в глубине
        let layers = poles.pole_count();
        if layers >= 2 {
            let back_dx = 1.6_f32;
            let back_rect = match side {
                TerminalSide::Bottom => egui::Rect::from_min_max(
                    egui::pos2(fx - fork_w * 0.45 + back_dx, bar_rect.top() - fork_h * 0.88),
                    egui::pos2(fx + fork_w * 0.45 + back_dx, bar_rect.top() + 1.0),
                ),
                TerminalSide::Top => egui::Rect::from_min_max(
                    egui::pos2(fx - fork_w * 0.45 + back_dx, bar_rect.bottom() - 1.0),
                    egui::pos2(fx + fork_w * 0.45 + back_dx, bar_rect.bottom() + fork_h * 0.88),
                ),
            };
            painter.rect_filled(back_rect, 1.5_f32, copper_back);
        }

        // Основание вилки + два рожка (U-образная форма Hager KDN)
        match side {
            TerminalSide::Bottom => {
                let y_base_top = bar_rect.top() - fork_h * 0.38;
                let y_tip = bar_rect.top() - fork_h;
                let base = egui::Rect::from_min_max(
                    egui::pos2(fx - fork_w * 0.5, y_base_top),
                    egui::pos2(fx + fork_w * 0.5, bar_rect.top() + 1.5),
                );
                let left_prong = egui::Rect::from_min_max(
                    egui::pos2(fx - fork_w * 0.5, y_tip),
                    egui::pos2(fx - fork_w * 0.5 + prong_w, y_base_top + 1.0),
                );
                let right_prong = egui::Rect::from_min_max(
                    egui::pos2(fx + fork_w * 0.5 - prong_w, y_tip),
                    egui::pos2(fx + fork_w * 0.5, y_base_top + 1.0),
                );
                painter.rect_filled(base, 1.0_f32, copper_fill);
                painter.rect_filled(left_prong, 1.2_f32, copper_fill);
                painter.rect_filled(right_prong, 1.2_f32, copper_fill);
                painter.line_segment(
                    [egui::pos2(fx - fork_w * 0.4, y_base_top + 1.0), egui::pos2(fx + fork_w * 0.4, y_base_top + 1.0)],
                    egui::Stroke::new(1.0_f32, copper_hi),
                );
                painter.rect_stroke(left_prong, 1.2_f32, egui::Stroke::new(0.7_f32, copper_dark));
                painter.rect_stroke(right_prong, 1.2_f32, egui::Stroke::new(0.7_f32, copper_dark));
            }
            TerminalSide::Top => {
                let y_base_bot = bar_rect.bottom() + fork_h * 0.38;
                let y_tip = bar_rect.bottom() + fork_h;
                let base = egui::Rect::from_min_max(
                    egui::pos2(fx - fork_w * 0.5, bar_rect.bottom() - 1.5),
                    egui::pos2(fx + fork_w * 0.5, y_base_bot),
                );
                let left_prong = egui::Rect::from_min_max(
                    egui::pos2(fx - fork_w * 0.5, y_base_bot - 1.0),
                    egui::pos2(fx - fork_w * 0.5 + prong_w, y_tip),
                );
                let right_prong = egui::Rect::from_min_max(
                    egui::pos2(fx + fork_w * 0.5 - prong_w, y_base_bot - 1.0),
                    egui::pos2(fx + fork_w * 0.5, y_tip),
                );
                painter.rect_filled(base, 1.0_f32, copper_fill);
                painter.rect_filled(left_prong, 1.2_f32, copper_fill);
                painter.rect_filled(right_prong, 1.2_f32, copper_fill);
                painter.line_segment(
                    [egui::pos2(fx - fork_w * 0.4, y_base_bot - 1.0), egui::pos2(fx + fork_w * 0.4, y_base_bot - 1.0)],
                    egui::Stroke::new(1.0_f32, copper_hi),
                );
                painter.rect_stroke(left_prong, 1.2_f32, egui::Stroke::new(0.7_f32, copper_dark));
                painter.rect_stroke(right_prong, 1.2_f32, egui::Stroke::new(0.7_f32, copper_dark));
            }
        }
    }

    // 2. Белый изолированный ПВХ-корпус шины Hager KDN
    let body_fill = egui::Color32::from_rgba_unmultiplied(245, 247, 250, alpha);
    let groove_col = egui::Color32::from_rgba_unmultiplied(208, 215, 224, alpha);
    let cap_col = egui::Color32::from_rgba_unmultiplied(186, 194, 204, alpha);
    let border_col = if selected {
        egui::Color32::from_rgb(37, 99, 235)
    } else if hovered || preview {
        egui::Color32::from_rgb(59, 130, 246)
    } else {
        egui::Color32::from_rgba_unmultiplied(120, 132, 148, alpha)
    };
    let border_w = if selected { 2.0_f32 } else if hovered || preview { 1.5_f32 } else { 1.0_f32 };

    painter.rect_filled(bar_rect, 2.0_f32, body_fill);

    // Торцевые серые заглушки с каналами (1 / 2 / 3 медных канала по полюсности)
    let cap_w = (3.0 * px_per_mm).clamp(3.0, 6.5);
    let left_cap = egui::Rect::from_min_max(bar_rect.min, egui::pos2(bar_rect.left() + cap_w, bar_rect.bottom()));
    let right_cap = egui::Rect::from_min_max(egui::pos2(bar_rect.right() - cap_w, bar_rect.top()), bar_rect.max);
    painter.rect_filled(left_cap, 1.0_f32, cap_col);
    painter.rect_filled(right_cap, 1.0_f32, cap_col);

    let pcount = poles.pole_count() as usize;
    for k in 0..pcount {
        let frac = (k as f32 + 1.0) / (pcount as f32 + 1.0);
        let cy = bar_rect.top() + bar_rect.height() * frac;
        painter.circle_filled(egui::pos2(left_cap.center().x, cy), 1.1_f32, copper_dark);
        painter.circle_filled(egui::pos2(right_cap.center().x, cy), 1.1_f32, copper_dark);
    }

    // Продольная формованная канавка корпуса
    let groove_y = bar_rect.bottom() - bar_rect.height() * 0.24;
    painter.line_segment(
        [egui::pos2(bar_rect.left() + cap_w, groove_y), egui::pos2(bar_rect.right() - cap_w, groove_y)],
        egui::Stroke::new(0.9_f32, groove_col),
    );
    painter.rect_stroke(bar_rect, 2.0_f32, egui::Stroke::new(border_w, border_col));

    // 3. Фирменная маркировка Hager KDN на белой грани
    let txt_col = egui::Color32::from_rgba_unmultiplied(51, 65, 85, alpha);
    let avail_w = (bar_rect.width() - cap_w * 2.0 - 6.0).max(0.0);
    let label = if avail_w >= 145.0 {
        poles.marking().to_string()
    } else if avail_w >= 72.0 {
        format!(":hager {} ({}P)", poles.article(), poles.pole_count())
    } else if avail_w >= 34.0 {
        poles.article().to_string()
    } else {
        format!("{}P", poles.pole_count())
    };
    let font_sz = (bar_rect.height() * 0.46).clamp(6.8, 10.5);
    painter.text(
        egui::pos2(bar_rect.center().x, bar_rect.center().y - bar_rect.height() * 0.06),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(font_sz),
        txt_col,
    );

    bar_rect
}
