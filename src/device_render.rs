use eframe::egui;

use crate::models::{DeviceCategory, PlacedDevice};

/// Рисует оцинкованную перфорированную DIN-рейку внутри ниши щита.
pub fn draw_din_rail_metal(painter: &egui::Painter, rail_rect: egui::Rect) {
    let din_y = rail_rect.center().y;
    let din_h = 34.0_f32;
    let din_rect = egui::Rect::from_min_max(
        egui::pos2(rail_rect.left() + 6.0, din_y - din_h / 2.0),
        egui::pos2(rail_rect.right() - 6.0, din_y + din_h / 2.0),
    );

    // Основная металлическая полоса
    painter.rect_filled(din_rect, 2.0_f32, egui::Color32::from_rgb(203, 213, 225));

    // Верхняя и нижняя отбортовки DIN-рейки (35 мм профиль)
    let flange_h = 5.0_f32;
    painter.rect_filled(
        egui::Rect::from_min_size(din_rect.min, egui::vec2(din_rect.width(), flange_h)),
        1.0_f32,
        egui::Color32::from_rgb(226, 232, 240),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(din_rect.left(), din_rect.bottom() - flange_h),
            egui::vec2(din_rect.width(), flange_h),
        ),
        1.0_f32,
        egui::Color32::from_rgb(180, 192, 206),
    );

    painter.rect_stroke(
        din_rect,
        2.0_f32,
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(130, 145, 165)),
    );

    // Овальные монтажные прорези вдоль центра рейки
    let mut sx = din_rect.left() + 14.0;
    while sx + 16.0 < din_rect.right() - 8.0 {
        let slot = egui::Rect::from_center_size(
            egui::pos2(sx + 8.0, din_y),
            egui::vec2(14.0, 5.5),
        );
        painter.rect_filled(slot, 2.5_f32, egui::Color32::from_rgb(148, 163, 184));
        painter.rect_stroke(
            slot,
            2.5_f32,
            egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(100, 116, 139)),
        );
        sx += 26.0;
    }
}

/// Рисует один винт клеммы (круглая головка с крестовым/прямым шлицем).
fn draw_terminal_screw(painter: &egui::Painter, center: egui::Pos2, radius: f32) {
    // Темная шахта клеммы
    let well = egui::Rect::from_center_size(center, egui::vec2(radius * 2.5, radius * 2.2));
    painter.rect_filled(well, 2.0_f32, egui::Color32::from_rgb(148, 163, 184));

    // Металлическая головка винта
    painter.circle_filled(center, radius, egui::Color32::from_rgb(203, 213, 225));
    painter.circle_stroke(
        center,
        radius,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(71, 85, 105)),
    );

    // Шлиц винта (диагональный крест)
    let d = radius * 0.58;
    let slot_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(71, 85, 105));
    painter.line_segment(
        [
            egui::pos2(center.x - d, center.y - d * 0.6),
            egui::pos2(center.x + d, center.y + d * 0.6),
        ],
        slot_stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x - d * 0.5, center.y + d * 0.7),
            egui::pos2(center.x + d * 0.5, center.y - d * 0.7),
        ],
        slot_stroke,
    );
}

/// Рисует реалистичный рычажок (тумблер) с 3D-объемом и индикатором I/ON.
fn draw_toggle_handle(
    painter: &egui::Painter,
    center: egui::Pos2,
    width: f32,
    height: f32,
    color: egui::Color32,
    highlight: egui::Color32,
    show_on_indicator: bool,
) {
    // Ниша под рычажок (темная выемка в корпусе)
    let recess = egui::Rect::from_center_size(
        center,
        egui::vec2(width + 6.0, height + 10.0),
    );
    painter.rect_filled(recess, 2.5_f32, egui::Color32::from_rgb(203, 213, 225));
    painter.rect_stroke(
        recess,
        2.5_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(148, 163, 184)),
    );

    // Красный индикатор включенного состояния ("I / ON") прямо над рычажком
    if show_on_indicator {
        let ind = egui::Rect::from_center_size(
            egui::pos2(center.x, recess.top() - 4.5),
            egui::vec2((width * 0.55).clamp(10.0, 22.0), 4.5),
        );
        painter.rect_filled(ind, 1.0_f32, egui::Color32::from_rgb(220, 38, 38));
        painter.rect_stroke(
            ind,
            1.0_f32,
            egui::Stroke::new(0.6_f32, egui::Color32::from_rgb(127, 29, 29)),
        );
    }

    // Тень под рычажком
    let shadow_rect = egui::Rect::from_center_size(
        egui::pos2(center.x, center.y + 3.0),
        egui::vec2(width, height),
    );
    painter.rect_filled(shadow_rect, 2.5_f32, egui::Color32::from_rgba_unmultiplied(15, 23, 42, 60));

    // Сам рычажок (в положении ВКЛ — слегка приподнят вверх)
    let lever_rect = egui::Rect::from_center_size(
        egui::pos2(center.x, center.y - 1.0),
        egui::vec2(width, height),
    );
    painter.rect_filled(lever_rect, 2.5_f32, color);

    // Светлая верхняя грань для объема
    let top_bevel = egui::Rect::from_min_size(
        lever_rect.min,
        egui::vec2(lever_rect.width(), (height * 0.35).max(3.0)),
    );
    painter.rect_filled(top_bevel, 2.0_f32, highlight);

    painter.rect_stroke(
        lever_rect,
        2.5_f32,
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(15, 23, 42)),
    );
}


/// Рисует реалистичный распределительный блок РБД:
/// - РБД-80 / РБД-125 — компактный UKK-корпус (2 ввода, 2×3 выхода);
/// - РБД-250 / РБД-400 — силовой корпус TNSy (круглая горловина сверху, 1 крупный ввод,
///   3 ряда выходов: [35, 16, 35] + 4 + 4 = 11 клемм, асимметричное нижнее ушко).
fn draw_rbd_block(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let is_large = dev.article.contains("250") || dev.article.contains("400");
    if is_large {
        draw_rbd_large(painter, rect, dev, is_selected);
    } else {
        draw_rbd_small(painter, rect, dev, is_selected);
    }
}

/// РБД-250 / РБД-400 по фото TNSy РБД-250 (11 выходов: 3 крупных/средних + 4 + 4).
fn draw_rbd_large(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let cx = rect.center().x;

    let top_neck_h = (h * 0.08).clamp(8.0, 14.0);
    let bot_ear_h = (h * 0.11).clamp(10.0, 18.0);

    // 1. Круглая белая/серая вводная горловина сверху по центру (под кабель 120/185 мм²)
    let neck_w = (w * 0.48).clamp(24.0, 52.0);
    let neck_rect = egui::Rect::from_min_size(
        egui::pos2(cx - neck_w / 2.0, rect.top()),
        egui::vec2(neck_w, top_neck_h + 6.0),
    );
    painter.rect_filled(neck_rect, 6.0_f32, egui::Color32::from_rgb(228, 231, 235));
    painter.rect_stroke(
        neck_rect,
        6.0_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(148, 163, 184)),
    );

    // 2. Асимметричное нижнее монтажное ушко (слева) и желтая защелка DIN (по центру)
    let ear_w = (w * 0.30).clamp(16.0, 30.0);
    let bot_ear = egui::Rect::from_min_size(
        egui::pos2(rect.left() + w * 0.08, rect.bottom() - bot_ear_h - 4.0),
        egui::vec2(ear_w, bot_ear_h + 4.0),
    );
    painter.rect_filled(bot_ear, 5.0_f32, egui::Color32::from_rgb(218, 222, 226));
    painter.rect_stroke(
        bot_ear,
        5.0_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(148, 163, 184)),
    );
    let hole_r = (bot_ear_h * 0.28).clamp(2.8, 4.8);
    painter.circle_filled(
        egui::pos2(bot_ear.center().x, rect.bottom() - bot_ear_h * 0.45),
        hole_r,
        egui::Color32::from_rgb(241, 245, 249),
    );
    painter.circle_stroke(
        egui::pos2(bot_ear.center().x, rect.bottom() - bot_ear_h * 0.45),
        hole_r,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(148, 163, 184)),
    );

    // Желтая защелка на DIN-рейку снизу по центру
    let latch_w = (w * 0.30).clamp(16.0, 32.0);
    let latch_rect = egui::Rect::from_min_size(
        egui::pos2(cx - latch_w / 2.0 + 4.0, rect.bottom() - bot_ear_h * 0.52),
        egui::vec2(latch_w, 5.0),
    );
    painter.rect_filled(latch_rect, 1.5_f32, egui::Color32::from_rgb(234, 179, 8));
    painter.rect_stroke(
        latch_rect,
        1.5_f32,
        egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(161, 98, 7)),
    );

    // 3. Основной светло-серый корпус
    let body = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 1.0, rect.top() + top_neck_h * 0.85),
        egui::pos2(rect.right() - 1.0, rect.bottom() - bot_ear_h * 0.85),
    );
    painter.rect_filled(body, 3.5_f32, egui::Color32::from_rgb(226, 230, 235));
    painter.rect_stroke(
        body,
        3.5_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(148, 163, 184)),
    );

    // 4. Прозрачная небесно-сапфировая крышка (чуть светлее, как на фото РБД-250)
    let cover = body.shrink2(egui::vec2(2.5, 2.0));
    let ch = cover.height();
    let cw = cover.width();
    painter.rect_filled(cover, 3.0_f32, egui::Color32::from_rgb(59, 130, 246));

    // Внутренний просвечивающий объем (светло-голубой металлик в центре)
    let inner_plate = cover.shrink2(egui::vec2(3.5, 4.0));
    painter.rect_filled(inner_plate, 2.0_f32, egui::Color32::from_rgb(96, 165, 250));

    // Верхние темные синие петли-шарниры крышки слева и справа
    let hinge_w = (cw * 0.10).clamp(5.0, 9.0);
    let hinge_h = (ch * 0.14).clamp(12.0, 20.0);
    for hx in [cover.left() + 3.0, cover.right() - 3.0 - hinge_w] {
        let h_rect = egui::Rect::from_min_size(egui::pos2(hx, cover.top() + 1.0), egui::vec2(hinge_w, hinge_h));
        painter.rect_filled(h_rect, 1.5_f32, egui::Color32::from_rgb(30, 58, 138));
    }

    // Полукруглый синий язычок снизу по центру
    let tab_w = (cw * 0.36).clamp(18.0, 34.0);
    let tab_rect = egui::Rect::from_min_size(
        egui::pos2(cx - tab_w / 2.0, cover.bottom() - 2.0),
        egui::vec2(tab_w, 6.0),
    );
    painter.rect_filled(tab_rect, 3.0_f32, egui::Color32::from_rgb(37, 99, 235));
    painter.rect_stroke(
        tab_rect,
        3.0_f32,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(30, 58, 138)),
    );

    // 5. Массивный вводной болт сверху по центру + маркировка слева
    let in_y = cover.top() + ch * 0.19;
    let in_r = (cw * 0.165).clamp(8.0, 14.0);
    draw_rbd_socket(painter, egui::pos2(cx, in_y), in_r, true);

    painter.text(
        egui::pos2(cover.left() + 5.0, cover.top() + ch * 0.23),
        egui::Align2::LEFT_CENTER,
        &dev.designation,
        egui::FontId::proportional(9.0),
        egui::Color32::from_rgb(15, 23, 42),
    );
    painter.text(
        egui::pos2(cover.left() + 5.0, cover.top() + ch * 0.33),
        egui::Align2::LEFT_CENTER,
        &dev.rating,
        egui::FontId::proportional(8.5),
        egui::Color32::from_rgb(30, 58, 138),
    );

    // 6. РЯД 1 ВЫХОДОВ: 3 клеммы — крупная слева (35), средняя в центре (16), крупная справа (35)
    let row1_y = cover.top() + ch * 0.53;
    let big_out_r = (cw * 0.135).clamp(6.5, 11.5);
    let mid_out_r = (cw * 0.095).clamp(5.0, 8.5);
    draw_rbd_socket(painter, egui::pos2(cover.left() + cw * 0.22, row1_y), big_out_r, true);
    draw_rbd_socket(painter, egui::pos2(cx, row1_y), mid_out_r, true);
    draw_rbd_socket(painter, egui::pos2(cover.left() + cw * 0.78, row1_y), big_out_r, true);

    // 7. РЯД 2 и РЯД 3 ВЫХОДОВ: по 4 малых клеммы (всего 3 + 4 + 4 = 11 выходов!)
    let cols = 4;
    let col_step = (cw - 8.0) / cols as f32;
    let small_r = (col_step * 0.33).clamp(4.0, 7.0);
    let row2_y = cover.top() + ch * 0.74;
    let row3_y = cover.top() + ch * 0.89;

    for c in 0..cols {
        let sx = cover.left() + 4.0 + col_step * (c as f32 + 0.5);
        draw_rbd_socket(painter, egui::pos2(sx, row2_y), small_r, true);
        draw_rbd_socket(painter, egui::pos2(sx, row3_y), small_r, false);
    }

    // Обводка крышки и подсветка выделения
    painter.rect_stroke(
        cover,
        3.0_f32,
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(30, 64, 175)),
    );
    if is_selected {
        painter.rect_stroke(
            rect,
            4.0_f32,
            egui::Stroke::new(2.5_f32, egui::Color32::from_rgb(37, 99, 235)),
        );
    }
}

/// РБД-80 / РБД-125 по фото UKK125 (2 ввода сверху, 2×3 выхода снизу).
fn draw_rbd_small(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let cx = rect.center().x;

    let ear_w = (w * 0.78).max(18.0);
    let ear_h = (h * 0.13).clamp(9.0, 16.0);

    // Верхнее ушко с монтажным отверстием
    let top_ear = egui::Rect::from_min_size(
        egui::pos2(cx - ear_w / 2.0, rect.top()),
        egui::vec2(ear_w, ear_h + 4.0),
    );
    painter.rect_filled(top_ear, 4.0_f32, egui::Color32::from_rgb(218, 222, 226));
    painter.rect_stroke(
        top_ear,
        4.0_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(148, 163, 184)),
    );
    painter.circle_filled(
        egui::pos2(cx, rect.top() + ear_h * 0.52),
        (ear_h * 0.28).clamp(2.2, 4.2),
        egui::Color32::from_rgb(241, 245, 249),
    );
    painter.circle_stroke(
        egui::pos2(cx, rect.top() + ear_h * 0.52),
        (ear_h * 0.28).clamp(2.2, 4.2),
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(148, 163, 184)),
    );

    // Нижнее ушко с желтой защелкой DIN
    let bot_ear = egui::Rect::from_min_size(
        egui::pos2(cx - ear_w / 2.0, rect.bottom() - ear_h - 4.0),
        egui::vec2(ear_w, ear_h + 4.0),
    );
    painter.rect_filled(bot_ear, 4.0_f32, egui::Color32::from_rgb(218, 222, 226));
    painter.rect_stroke(
        bot_ear,
        4.0_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(148, 163, 184)),
    );
    let latch_w = (ear_w * 0.36).clamp(10.0, 20.0);
    let latch_rect = egui::Rect::from_min_size(
        egui::pos2(cx - latch_w / 2.0, rect.bottom() - 5.0),
        egui::vec2(latch_w, 4.2),
    );
    painter.rect_filled(latch_rect, 1.5_f32, egui::Color32::from_rgb(234, 179, 8));
    painter.rect_stroke(
        latch_rect,
        1.5_f32,
        egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(161, 98, 7)),
    );

    // Основной серый корпус
    let body = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 1.0, rect.top() + ear_h * 0.85),
        egui::pos2(rect.right() - 1.0, rect.bottom() - ear_h * 0.85),
    );
    painter.rect_filled(body, 3.0_f32, egui::Color32::from_rgb(226, 230, 235));
    painter.rect_stroke(
        body,
        3.0_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(148, 163, 184)),
    );

    // Глубокая синяя полупрозрачная крышка
    let cover = body.shrink2(egui::vec2(2.0, 2.0));
    painter.rect_filled(cover, 3.0_f32, egui::Color32::from_rgb(29, 78, 216));
    let inner_well = cover.shrink2(egui::vec2(2.5, 3.5));
    painter.rect_filled(inner_well, 2.0_f32, egui::Color32::from_rgb(23, 52, 148));

    let gloss = egui::Rect::from_min_size(
        egui::pos2(cover.left() + 1.0, cover.top() + 1.0),
        egui::vec2(cover.width() - 2.0, 4.0),
    );
    painter.rect_filled(
        gloss,
        2.0_f32,
        egui::Color32::from_rgba_unmultiplied(191, 219, 254, 110),
    );

    let tab_w = (cover.width() * 0.34).clamp(10.0, 20.0);
    let tab_rect = egui::Rect::from_min_size(
        egui::pos2(cx - tab_w / 2.0, cover.bottom() - 1.5),
        egui::vec2(tab_w, 4.5),
    );
    painter.rect_filled(tab_rect, 2.0_f32, egui::Color32::from_rgb(37, 99, 235));

    // Вводы сверху (крупный слева + малый справа)
    let ch = cover.height();
    let in_y = cover.top() + ch * 0.20;
    let big_r = (cover.width() * 0.16).clamp(4.5, 8.5);
    draw_rbd_socket(painter, egui::pos2(cover.left() + cover.width() * 0.36, in_y), big_r, true);
    draw_rbd_socket(painter, egui::pos2(cover.left() + cover.width() * 0.76, in_y - 1.0), (big_r * 0.65).max(3.0), false);

    // Белая лазерная маркировка (аккуратный размер, чтобы не касалась краев на 29 мм)
    painter.text(
        egui::pos2(cx, cover.top() + ch * 0.43),
        egui::Align2::CENTER_CENTER,
        &dev.article,
        egui::FontId::proportional(9.0),
        egui::Color32::from_rgb(248, 250, 252),
    );
    let sub_label = if !dev.room.is_empty() {
        dev.room.clone()
    } else {
        format!("{} {}", dev.designation, dev.rating)
    };
    painter.text(
        egui::pos2(cx, cover.top() + ch * 0.55),
        egui::Align2::CENTER_CENTER,
        sub_label,
        egui::FontId::proportional(7.5),
        egui::Color32::from_rgb(191, 219, 254),
    );

    // 2 ряда × 3 выходных клеммы
    let cols = 3;
    let col_step = (cover.width() - 6.0) / cols as f32;
    let out_r = (col_step * 0.30).clamp(2.8, 4.8);
    let row1_y = cover.top() + ch * 0.71;
    let row2_y = cover.top() + ch * 0.87;
    for c in 0..cols {
        let sx = cover.left() + 3.0 + col_step * (c as f32 + 0.5);
        draw_rbd_socket(painter, egui::pos2(sx, row1_y), out_r, true);
        draw_rbd_socket(painter, egui::pos2(sx, row2_y), out_r, false);
    }

    painter.rect_stroke(
        cover,
        3.0_f32,
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(96, 165, 250)),
    );
    if is_selected {
        painter.rect_stroke(
            rect,
            4.0_f32,
            egui::Stroke::new(2.5_f32, egui::Color32::from_rgb(37, 99, 235)),
        );
    }
}

/// Вспомогательная отрисовка клеммного гнезда РБД (темная шахта под шестигранник или светлый стальной винт).
fn draw_rbd_socket(painter: &egui::Painter, center: egui::Pos2, radius: f32, dark_hex: bool) {
    painter.circle_filled(center, radius + 1.2, egui::Color32::from_rgb(30, 64, 175));
    painter.circle_stroke(
        center,
        radius + 1.2,
        egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(191, 219, 254)),
    );

    if dark_hex {
        painter.circle_filled(center, radius, egui::Color32::from_rgb(15, 23, 42));
        painter.circle_stroke(
            center,
            radius * 0.72,
            egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(100, 116, 139)),
        );
        painter.circle_filled(center, radius * 0.35, egui::Color32::from_rgb(51, 65, 85));
    } else {
        painter.circle_filled(center, radius, egui::Color32::from_rgb(203, 213, 225));
        painter.circle_stroke(
            center,
            radius,
            egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(30, 58, 138)),
        );
        painter.circle_filled(center, radius * 0.50, egui::Color32::from_rgb(51, 65, 85));
    }
}


/// Рисует модульный контактор ETI RD 63-31 (53.5×84 мм, 3М):
/// 4 силовые клеммы сверху (1, 3, 5, R7) и снизу (2, 4, 6, R8),
/// центральные клеммы катушки A1/A2 с винтами и отверстиями,
/// выступающий пластрон 45 мм со схемой 3NO+1NC, логотипом ETI и окном состояния.
fn draw_eti_contactor(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let cx = rect.center().x;

    // 1. Внешний светло-серый корпус ETI (84 мм)
    painter.rect_filled(rect, 3.0_f32, egui::Color32::from_rgb(233, 236, 240));

    // Пропорция выступающей передней части: 45 мм из 84 мм (~53.6%)
    let bay_h = h * 0.232;
    let face_top = rect.top() + bay_h;
    let face_bottom = rect.bottom() - bay_h;

    // Утопленные верхняя и нижняя клеммные зоны
    painter.rect_filled(
        egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), face_top)),
        2.0_f32,
        egui::Color32::from_rgb(224, 228, 234),
    );
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(rect.left(), face_bottom), rect.max),
        2.0_f32,
        egui::Color32::from_rgb(224, 228, 234),
    );

    // 2. Силовые клеммы сверху (1, 3, 5, R7) и снизу (2, 4, 6, R8)
    let p_xs = [
        rect.left() + w * 0.13,
        rect.left() + w * 0.34,
        rect.left() + w * 0.66,
        rect.left() + w * 0.87,
    ];
    let top_labels = ["1", "3", "5", "R7"];
    let bot_labels = ["2", "4", "6", "R8"];
    let big_r = (w * 0.072).clamp(4.0, 8.0);
    let top_term_y = rect.top() + bay_h * 0.54;
    let bot_term_y = rect.bottom() - bay_h * 0.52;

    for i in 0..4 {
        // Верхняя силовая шахта
        let tc = egui::pos2(p_xs[i], top_term_y);
        painter.circle_filled(tc, big_r, egui::Color32::from_rgb(51, 65, 85));
        painter.circle_filled(
            egui::pos2(tc.x + big_r * 0.15, tc.y + big_r * 0.15),
            big_r * 0.68,
            egui::Color32::from_rgb(15, 23, 42),
        );
        painter.circle_stroke(
            tc,
            big_r,
            egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(148, 163, 184)),
        );
        painter.text(
            egui::pos2(p_xs[i], rect.top() + bay_h * 0.18),
            egui::Align2::CENTER_CENTER,
            top_labels[i],
            egui::FontId::proportional((w * 0.085).clamp(6.5, 9.0)),
            egui::Color32::from_rgb(71, 85, 105),
        );

        // Нижняя силовая шахта
        let bc = egui::pos2(p_xs[i], bot_term_y);
        painter.circle_filled(bc, big_r, egui::Color32::from_rgb(51, 65, 85));
        painter.circle_filled(
            egui::pos2(bc.x + big_r * 0.15, bc.y - big_r * 0.15),
            big_r * 0.68,
            egui::Color32::from_rgb(15, 23, 42),
        );
        painter.circle_stroke(
            bc,
            big_r,
            egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(148, 163, 184)),
        );
        painter.text(
            egui::pos2(p_xs[i], rect.bottom() - bay_h * 0.16),
            egui::Align2::CENTER_CENTER,
            bot_labels[i],
            egui::FontId::proportional((w * 0.085).clamp(6.5, 9.0)),
            egui::Color32::from_rgb(71, 85, 105),
        );
    }

    // 3. Центральные клеммы катушки A1 (сверху) и A2 (снизу)
    let coil_r = (w * 0.042).clamp(2.5, 4.5);
    let a1_screw = egui::pos2(cx, rect.top() + bay_h * 0.25);
    painter.circle_filled(a1_screw, coil_r, egui::Color32::from_rgb(203, 213, 225));
    painter.circle_stroke(
        a1_screw,
        coil_r,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(71, 85, 105)),
    );
    painter.text(
        egui::pos2(cx, rect.top() + bay_h * 0.56),
        egui::Align2::CENTER_CENTER,
        "A1",
        egui::FontId::proportional((w * 0.08).clamp(6.0, 8.5)),
        egui::Color32::from_rgb(71, 85, 105),
    );
    painter.circle_filled(
        egui::pos2(cx, rect.top() + bay_h * 0.85),
        coil_r * 0.85,
        egui::Color32::from_rgb(30, 41, 59),
    );

    let a2_screw = egui::pos2(cx, rect.bottom() - bay_h * 0.26);
    painter.circle_filled(
        egui::pos2(cx, rect.bottom() - bay_h * 0.85),
        coil_r * 0.85,
        egui::Color32::from_rgb(30, 41, 59),
    );
    painter.text(
        egui::pos2(cx, rect.bottom() - bay_h * 0.56),
        egui::Align2::CENTER_CENTER,
        "A2",
        egui::FontId::proportional((w * 0.08).clamp(6.0, 8.5)),
        egui::Color32::from_rgb(71, 85, 105),
    );
    painter.circle_filled(a2_screw, coil_r, egui::Color32::from_rgb(203, 213, 225));
    painter.circle_stroke(
        a2_screw,
        coil_r,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(71, 85, 105)),
    );

    // 4. Выступающая лицевая панель (пластрон 45 мм)
    let face = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 1.0, face_top),
        egui::pos2(rect.right() - 1.0, face_bottom),
    );
    let fh = face.height();
    painter.rect_filled(face, 1.5_f32, egui::Color32::from_rgb(244, 246, 249));
    painter.line_segment(
        [face.left_top(), face.right_top()],
        egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(180, 190, 204)),
    );
    painter.line_segment(
        [face.left_bottom(), face.right_bottom()],
        egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(165, 177, 194)),
    );

    // Позиционное обозначение (KM1...) в верхней части лицевой панели
    painter.text(
        egui::pos2(cx, face.top() + fh * 0.14),
        egui::Align2::CENTER_CENTER,
        &dev.designation,
        egui::FontId::proportional((w * 0.105).clamp(8.5, 11.5)),
        egui::Color32::from_rgb(15, 23, 42),
    );

    // 5. Мини-схема контактов на фасаде (катушка A1-A2 + 3NO + 1NC)
    let diag_y = face.top() + fh * 0.48;
    let diag_stroke = egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(100, 116, 139));
    let coil_box = egui::Rect::from_center_size(
        egui::pos2(face.left() + w * 0.22, diag_y),
        egui::vec2((w * 0.11).max(6.0), (fh * 0.12).max(5.0)),
    );
    painter.rect_stroke(coil_box, 0.5_f32, diag_stroke);
    // Пунктирная механическая связь от катушки к 4 контактам
    let contact_xs = [
        face.left() + w * 0.38,
        face.left() + w * 0.50,
        face.left() + w * 0.62,
        face.left() + w * 0.75,
    ];
    painter.line_segment(
        [egui::pos2(coil_box.right(), diag_y), egui::pos2(contact_xs[3] - 2.0, diag_y)],
        egui::Stroke::new(0.6_f32, egui::Color32::from_rgb(148, 163, 184)),
    );
    let ch_half = (fh * 0.16).clamp(5.0, 9.0);
    for (idx, &kx) in contact_xs.iter().enumerate() {
        // Верхний и нижний выводы контакта
        painter.line_segment(
            [egui::pos2(kx, diag_y - ch_half), egui::pos2(kx, diag_y - ch_half * 0.35)],
            diag_stroke,
        );
        painter.line_segment(
            [egui::pos2(kx, diag_y + ch_half * 0.35), egui::pos2(kx, diag_y + ch_half)],
            diag_stroke,
        );
        if idx < 3 {
            // 3NO — разомкнутый контакт
            painter.line_segment(
                [egui::pos2(kx, diag_y + ch_half * 0.35), egui::pos2(kx - 2.6, diag_y - ch_half * 0.3)],
                diag_stroke,
            );
        } else {
            // 1NC (R7-R8) — замкнутый контакт с перекладиной
            painter.line_segment(
                [egui::pos2(kx, diag_y + ch_half * 0.35), egui::pos2(kx + 2.2, diag_y - ch_half * 0.3)],
                diag_stroke,
            );
            painter.line_segment(
                [egui::pos2(kx - 1.5, diag_y - ch_half * 0.35), egui::pos2(kx + 2.2, diag_y - ch_half * 0.35)],
                diag_stroke,
            );
        }
    }

    // 6. Фирменный малиновый логотип ETI + маркировка RD 63-31 / Ith 63A (снизу слева)
    let eti_badge = egui::Rect::from_min_size(
        egui::pos2(face.left() + 4.0, face.bottom() - fh * 0.27),
        egui::vec2((w * 0.16).clamp(11.0, 17.0), (fh * 0.20).clamp(9.0, 14.0)),
    );
    painter.rect_filled(eti_badge, 1.5_f32, egui::Color32::from_rgb(219, 39, 119));
    painter.text(
        eti_badge.center(),
        egui::Align2::CENTER_CENTER,
        "ETI",
        egui::FontId::proportional((w * 0.078).clamp(6.0, 8.5)),
        egui::Color32::WHITE,
    );

    let text_x = eti_badge.right() + 4.0;
    painter.text(
        egui::pos2(text_x, face.bottom() - fh * 0.21),
        egui::Align2::LEFT_CENTER,
        &dev.article,
        egui::FontId::proportional((w * 0.095).clamp(7.5, 10.0)),
        egui::Color32::from_rgb(51, 65, 85),
    );
    painter.text(
        egui::pos2(text_x, face.bottom() - fh * 0.09),
        egui::Align2::LEFT_CENTER,
        "Ith 63A",
        egui::FontId::proportional((w * 0.08).clamp(6.5, 8.5)),
        egui::Color32::from_rgb(100, 116, 139),
    );

    // 7. Квадратное окошко механического индикатора состояния (справа снизу)
    let ind_sz = (w * 0.11).clamp(6.5, 11.0);
    let ind_rect = egui::Rect::from_center_size(
        egui::pos2(face.right() - w * 0.15, face.bottom() - fh * 0.16),
        egui::vec2(ind_sz, ind_sz),
    );
    painter.rect_filled(ind_rect, 1.0_f32, egui::Color32::from_rgb(71, 85, 105));
    painter.rect_filled(
        ind_rect.shrink(1.5),
        0.5_f32,
        egui::Color32::from_rgb(148, 163, 184),
    );
    painter.rect_stroke(
        ind_rect,
        1.0_f32,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(51, 65, 85)),
    );

    // 8. Внешняя рамка и подсветка выделения
    let border = if is_selected {
        egui::Stroke::new(2.5_f32, egui::Color32::from_rgb(37, 99, 235))
    } else {
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(100, 116, 139))
    };
    painter.rect_stroke(rect, 3.0_f32, border);
}


/// Рисует модульный АВР АСКО-УКРЕМ серии APRV (2p 50.5×108 мм / 4p 82.2×108 мм):
/// двухъярусные верхние клеммы вводов II и I, нижние клеммы LOAD,
/// светодиоды I / II / Load ON, переключатель AUTO/MANUAL и поворотный рычаг I-II.
fn draw_aprv_ats(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let is_4p = dev.poles.contains('4') || dev.article.to_uppercase().contains("4P");

    // 1. Внешний светло-серый корпус (высота 108 мм)
    painter.rect_filled(rect, 3.0_f32, egui::Color32::from_rgb(228, 232, 237));

    let top_h = h * 0.25;
    let bot_h = h * 0.16;
    let face_top = rect.top() + top_h;
    let face_bot = rect.bottom() - bot_h;

    // Верхняя двухъярусная клеммная зона (Ввод II сверху, Ввод I ниже)
    let tier_h = top_h * 0.5;
    let tier2 = egui::Rect::from_min_size(rect.min, egui::vec2(w, tier_h));
    let tier1 = egui::Rect::from_min_size(egui::pos2(rect.left(), rect.top() + tier_h), egui::vec2(w, tier_h));
    painter.rect_filled(tier2, 2.0_f32, egui::Color32::from_rgb(218, 223, 230));
    painter.rect_filled(tier1, 1.0_f32, egui::Color32::from_rgb(226, 231, 237));
    painter.line_segment(
        [tier1.left_top(), tier1.right_top()],
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(160, 172, 188)),
    );

    // Метки вводов II / I слева
    let lbl_font = egui::FontId::proportional((h * 0.042).clamp(6.5, 9.0));
    painter.text(
        egui::pos2(rect.left() + 7.0, tier2.center().y),
        egui::Align2::CENTER_CENTER,
        "II",
        lbl_font.clone(),
        egui::Color32::from_rgb(51, 65, 85),
    );
    painter.text(
        egui::pos2(rect.left() + 7.0, tier1.center().y),
        egui::Align2::CENTER_CENTER,
        "I",
        lbl_font.clone(),
        egui::Color32::from_rgb(51, 65, 85),
    );

    // Винты верхних вводов (2P: N2/A2 + N1/A1; 4P: N2/A2/B2/C2 + N1/A1/B1/C1)
    let screw_r = (h * 0.025).clamp(2.8, 4.8);
    let cols_top: Vec<f32> = if is_4p {
        vec![0.30, 0.45, 0.72, 0.87]
    } else {
        vec![0.48, 0.78]
    };
    for &frac in &cols_top {
        let sx = rect.left() + w * frac;
        draw_terminal_screw(painter, egui::pos2(sx, tier2.center().y), screw_r);
        draw_terminal_screw(painter, egui::pos2(sx, tier1.center().y), screw_r);
    }

    // Нижняя клеммная зона LOAD
    let bot_zone = egui::Rect::from_min_max(egui::pos2(rect.left(), face_bot), rect.max);
    painter.rect_filled(bot_zone, 2.0_f32, egui::Color32::from_rgb(218, 223, 230));
    painter.text(
        egui::pos2(rect.left() + w * if is_4p { 0.14 } else { 0.22 }, bot_zone.center().y),
        egui::Align2::CENTER_CENTER,
        "LOAD",
        egui::FontId::proportional((h * 0.038).clamp(6.0, 8.5)),
        egui::Color32::from_rgb(30, 41, 59),
    );
    for &frac in &cols_top {
        let sx = rect.left() + w * frac;
        draw_terminal_screw(painter, egui::pos2(sx, bot_zone.center().y), screw_r);
    }

    // 2. Выступающая лицевая панель
    let face = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 1.0, face_top),
        egui::pos2(rect.right() - 1.0, face_bot),
    );
    let fh = face.height();
    let fw = face.width();
    painter.rect_filled(face, 1.5_f32, egui::Color32::from_rgb(241, 244, 248));
    painter.line_segment(
        [face.left_top(), face.right_top()],
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(160, 172, 188)),
    );
    painter.line_segment(
        [face.left_bottom(), face.right_bottom()],
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(148, 163, 184)),
    );

    // Зона управления (слева на 4P занимает ~58% ширины, на 2P — всю ширину)
    let ctrl_w = if is_4p { fw * 0.58 } else { fw };
    let ctrl_rect = egui::Rect::from_min_size(face.min, egui::vec2(ctrl_w, fh));

    // Логотип АСКО-УКРЕМ вверху панели управления
    let brand_bar = egui::Rect::from_min_size(
        egui::pos2(ctrl_rect.left() + ctrl_w * 0.26, ctrl_rect.top() + 3.0),
        egui::vec2(ctrl_w * 0.68, (fh * 0.11).clamp(8.0, 13.0)),
    );
    painter.rect_filled(brand_bar, 1.0_f32, egui::Color32::from_rgb(51, 65, 85));
    painter.text(
        brand_bar.center(),
        egui::Align2::CENTER_CENTER,
        "АСКО-УКРЕМ",
        egui::FontId::proportional((ctrl_w * 0.082).clamp(5.5, 8.0)),
        egui::Color32::WHITE,
    );

    // Левая колонка индикаторов и тумблера AUTO/MANUAL
    let led_x = ctrl_rect.left() + ctrl_w * 0.18;
    let led_r = (ctrl_w * 0.045).clamp(2.2, 3.8);
    // Светодиод I (зеленый)
    painter.circle_filled(
        egui::pos2(led_x, ctrl_rect.top() + fh * 0.24),
        led_r,
        egui::Color32::from_rgb(34, 197, 94),
    );
    // Светодиод II (красный)
    painter.circle_filled(
        egui::pos2(led_x, ctrl_rect.top() + fh * 0.36),
        led_r,
        egui::Color32::from_rgb(239, 68, 68),
    );
    // Переключатель AUTO / MANUAL (вертикальный черный движок)
    let sw_rect = egui::Rect::from_center_size(
        egui::pos2(led_x + 2.0, ctrl_rect.top() + fh * 0.57),
        egui::vec2((ctrl_w * 0.12).clamp(5.0, 9.0), (fh * 0.18).clamp(11.0, 18.0)),
    );
    painter.rect_filled(sw_rect, 1.5_f32, egui::Color32::from_rgb(30, 41, 59));
    painter.rect_filled(
        egui::Rect::from_min_size(sw_rect.min, egui::vec2(sw_rect.width(), sw_rect.height() * 0.45)),
        1.0_f32,
        egui::Color32::from_rgb(100, 116, 139),
    );
    painter.text(
        egui::pos2(led_x + 2.0, sw_rect.top() - 4.0),
        egui::Align2::CENTER_CENTER,
        "AUTO",
        egui::FontId::proportional(5.5),
        egui::Color32::from_rgb(51, 65, 85),
    );
    // Светодиод Load ON (зеленый)
    painter.circle_filled(
        egui::pos2(led_x, ctrl_rect.top() + fh * 0.80),
        led_r,
        egui::Color32::from_rgb(22, 163, 74),
    );

    // Ниша поворотного рычага ручного управления I-II (справа в зоне управления)
    let handle_box = egui::Rect::from_min_max(
        egui::pos2(ctrl_rect.left() + ctrl_w * 0.38, ctrl_rect.top() + fh * 0.22),
        egui::pos2(ctrl_rect.right() - 4.0, ctrl_rect.bottom() - fh * 0.14),
    );
    painter.rect_filled(handle_box, 2.0_f32, egui::Color32::from_rgb(203, 213, 225));
    painter.rect_stroke(
        handle_box,
        2.0_f32,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(148, 163, 184)),
    );
    // Сам рычажок в положении I (вверху)
    let lever = egui::Rect::from_center_size(
        egui::pos2(handle_box.center().x, handle_box.center().y - handle_box.height() * 0.06),
        egui::vec2(handle_box.width() * 0.72, handle_box.height() * 0.46),
    );
    painter.rect_filled(lever, 2.0_f32, egui::Color32::from_rgb(71, 85, 105));
    painter.rect_stroke(
        lever,
        2.0_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(15, 23, 42)),
    );
    painter.text(
        egui::pos2(handle_box.center().x, handle_box.top() + 6.0),
        egui::Align2::CENTER_CENTER,
        "II",
        egui::FontId::proportional(7.5),
        egui::Color32::from_rgb(51, 65, 85),
    );
    painter.text(
        egui::pos2(handle_box.center().x, handle_box.bottom() - 6.0),
        egui::Align2::CENTER_CENTER,
        "I",
        egui::FontId::proportional(7.5),
        egui::Color32::from_rgb(51, 65, 85),
    );

    // 3. Правая информационная пластина (на 4P) или подпись внизу (на 2P)
    if is_4p {
        let info_x = ctrl_rect.right() + 2.0;
        painter.line_segment(
            [egui::pos2(info_x, face.top() + 2.0), egui::pos2(info_x, face.bottom() - 2.0)],
            egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(180, 192, 206)),
        );
        let icx = (info_x + face.right()) * 0.5;
        painter.text(
            egui::pos2(icx, face.top() + fh * 0.18),
            egui::Align2::CENTER_CENTER,
            &dev.designation,
            egui::FontId::proportional(10.0),
            egui::Color32::from_rgb(15, 23, 42),
        );
        painter.text(
            egui::pos2(icx, face.top() + fh * 0.38),
            egui::Align2::CENTER_CENTER,
            "APRV 4p 63A",
            egui::FontId::proportional(8.0),
            egui::Color32::from_rgb(30, 41, 59),
        );
        painter.text(
            egui::pos2(icx, face.top() + fh * 0.54),
            egui::Align2::CENTER_CENTER,
            "Ue: AC 400V",
            egui::FontId::proportional(7.2),
            egui::Color32::from_rgb(71, 85, 105),
        );
        painter.text(
            egui::pos2(icx, face.top() + fh * 0.68),
            egui::Align2::CENTER_CENTER,
            "Class: PC",
            egui::FontId::proportional(7.2),
            egui::Color32::from_rgb(71, 85, 105),
        );
    } else {
        painter.text(
            egui::pos2(face.center().x, face.bottom() - 6.0),
            egui::Align2::CENTER_CENTER,
            format!("{} • 63A", dev.designation),
            egui::FontId::proportional(7.5),
            egui::Color32::from_rgb(15, 23, 42),
        );
    }

    // 4. Внешняя рамка и подсветка выделения
    let border = if is_selected {
        egui::Stroke::new(2.5_f32, egui::Color32::from_rgb(37, 99, 235))
    } else {
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(100, 116, 139))
    };
    painter.rect_stroke(rect, 3.0_f32, border);
}

/// Рисует широкий модульный АВР TOMZN TOQ5 (2P 108×97 мм / 4P 142×97 мм):
/// белый корпус, красный поворотный переключатель, красный тумблер AUTO/MAN и светодиоды A/B.
fn draw_toq5_ats(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let cx = rect.center().x;
    let is_4p = dev.poles.contains('4') || dev.article.to_uppercase().contains("4P");

    // 1. Светлый корпус TOMZN
    painter.rect_filled(rect, 3.5_f32, egui::Color32::from_rgb(242, 245, 248));

    let bay_h = h * 0.19;
    let face_top = rect.top() + bay_h;
    let face_bot = rect.bottom() - bay_h;

    painter.rect_filled(
        egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), face_top)),
        2.0_f32,
        egui::Color32::from_rgb(226, 232, 240),
    );
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(rect.left(), face_bot), rect.max),
        2.0_f32,
        egui::Color32::from_rgb(226, 232, 240),
    );

    // Клеммы сверху (A и B) и снизу (LOAD)
    let count = if is_4p { 8 } else { 4 };
    let step = (w - 14.0) / count as f32;
    let sr = (step * 0.24).clamp(2.8, 5.0);
    for i in 0..count {
        let sx = rect.left() + 7.0 + step * (i as f32 + 0.5);
        draw_terminal_screw(painter, egui::pos2(sx, rect.top() + bay_h * 0.5), sr);
        draw_terminal_screw(painter, egui::pos2(sx, rect.bottom() - bay_h * 0.5), sr);
    }

    // 2. Выступающая лицевая панель
    let face = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 1.5, face_top),
        egui::pos2(rect.right() - 1.5, face_bot),
    );
    let fh = face.height();
    painter.rect_filled(face, 2.0_f32, egui::Color32::from_rgb(248, 250, 252));
    painter.rect_stroke(
        face,
        2.0_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(180, 192, 206)),
    );

    // Верхняя полоса TOMZN + обозначение
    painter.text(
        egui::pos2(face.left() + 8.0, face.top() + fh * 0.14),
        egui::Align2::LEFT_CENTER,
        "TOMZN TOQ5",
        egui::FontId::proportional(9.5),
        egui::Color32::from_rgb(30, 64, 175),
    );
    painter.text(
        egui::pos2(face.right() - 8.0, face.top() + fh * 0.14),
        egui::Align2::RIGHT_CENTER,
        format!("{} • {}", dev.designation, dev.poles),
        egui::FontId::proportional(9.5),
        egui::Color32::from_rgb(15, 23, 42),
    );

    // Слева: красный переключатель AUTO / MANUAL + индикаторы A / B
    let left_cx = face.left() + face.width() * 0.22;
    let auto_sw = egui::Rect::from_center_size(
        egui::pos2(left_cx, face.center().y + 2.0),
        egui::vec2(14.0, 22.0),
    );
    painter.rect_filled(auto_sw, 2.0_f32, egui::Color32::from_rgb(220, 38, 38));
    painter.rect_stroke(
        auto_sw,
        2.0_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(127, 29, 29)),
    );
    painter.text(
        egui::pos2(left_cx, auto_sw.top() - 6.0),
        egui::Align2::CENTER_CENTER,
        "AUTO",
        egui::FontId::proportional(7.5),
        egui::Color32::from_rgb(51, 65, 85),
    );
    painter.text(
        egui::pos2(left_cx, auto_sw.bottom() + 6.0),
        egui::Align2::CENTER_CENTER,
        "MAN",
        egui::FontId::proportional(7.5),
        egui::Color32::from_rgb(51, 65, 85),
    );

    // По центру: фирменный красный поворотный ручной переключатель A / B
    let knob_r = (fh * 0.26).clamp(13.0, 22.0);
    let knob_c = egui::pos2(cx + face.width() * 0.04, face.center().y + 3.0);
    painter.circle_filled(knob_c, knob_r + 2.0, egui::Color32::from_rgb(203, 213, 225));
    painter.circle_filled(knob_c, knob_r, egui::Color32::from_rgb(220, 38, 38));
    painter.circle_stroke(
        knob_c,
        knob_r,
        egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(127, 29, 29)),
    );
    // Ручка-перемычка на поворотном диске
    let bar = egui::Rect::from_center_size(knob_c, egui::vec2(knob_r * 1.45, knob_r * 0.42));
    painter.rect_filled(bar, 2.0_f32, egui::Color32::from_rgb(248, 113, 113));
    painter.rect_stroke(
        bar,
        2.0_f32,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(127, 29, 29)),
    );

    // Справа: светодиоды Source A (зеленый) и Source B (красный)
    let right_cx = face.right() - face.width() * 0.18;
    painter.circle_filled(
        egui::pos2(right_cx, face.center().y - 10.0),
        4.0_f32,
        egui::Color32::from_rgb(34, 197, 94),
    );
    painter.text(
        egui::pos2(right_cx, face.center().y - 2.0),
        egui::Align2::CENTER_CENTER,
        "A (I)",
        egui::FontId::proportional(7.5),
        egui::Color32::from_rgb(51, 65, 85),
    );
    painter.circle_filled(
        egui::pos2(right_cx, face.center().y + 12.0),
        4.0_f32,
        egui::Color32::from_rgb(239, 68, 68),
    );
    painter.text(
        egui::pos2(right_cx, face.center().y + 21.0),
        egui::Align2::CENTER_CENTER,
        "B (II)",
        egui::FontId::proportional(7.5),
        egui::Color32::from_rgb(51, 65, 85),
    );

    // Внешняя рамка
    let border = if is_selected {
        egui::Stroke::new(2.5_f32, egui::Color32::from_rgb(37, 99, 235))
    } else {
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(100, 116, 139))
    };
    painter.rect_stroke(rect, 3.5_f32, border);
}


/// Рисует силовой модульный автомат ETI ETIMAT 10 (80–125 A, 27 мм/полюс, высота 90 мм):
/// 3 полюса (81×90 мм), крупные клеммные винты, широкая черная объединенная рукоятка
/// с белыми перемычками, 3 окошка индикации под полюсами и малиновый логотип ETI.
fn draw_etimat_heavy(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let poles: usize = if dev.poles.contains('4') {
        4
    } else if dev.poles.contains('3') {
        3
    } else if dev.poles.contains('2') {
        2
    } else {
        1
    };

    // 1. Внешний светло-белый корпус (90 мм высотой, пластрон ровно 45 мм = 50% по центру)
    painter.rect_filled(rect, 3.0_f32, egui::Color32::from_rgb(241, 244, 248));

    let bay_h = ((dev.height_mm - 45.0).max(10.0) / (2.0 * dev.height_mm.max(45.0))) * h;
    let face_top = rect.top() + bay_h;
    let face_bot = rect.bottom() - bay_h;

    // Утопленные клеммные зоны сверху и снизу
    painter.rect_filled(
        egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), face_top)),
        2.0_f32,
        egui::Color32::from_rgb(228, 233, 240),
    );
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(rect.left(), face_bot), rect.max),
        2.0_f32,
        egui::Color32::from_rgb(228, 233, 240),
    );

    // Выступающий пластрон 45 мм
    let face = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 1.0, face_top),
        egui::pos2(rect.right() - 1.0, face_bot),
    );
    let fh = face.height();
    painter.rect_filled(face, 1.5_f32, egui::Color32::from_rgb(248, 250, 252));
    painter.line_segment(
        [face.left_top(), face.right_top()],
        egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(175, 187, 204)),
    );
    painter.line_segment(
        [face.left_bottom(), face.right_bottom()],
        egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(160, 173, 192)),
    );

    // 2. Полюсные швы и крупные круглые клеммные шахты (по 27 мм на полюс)
    let pole_w = w / poles as f32;
    let screw_r = (pole_w * 0.16).clamp(4.5, 8.2);
    for p in 0..poles {
        let pcx = rect.left() + pole_w * (p as f32 + 0.5);
        // Верхняя и нижняя клеммы
        for sy in [rect.top() + bay_h * 0.48, rect.bottom() - bay_h * 0.48] {
            let c = egui::pos2(pcx, sy);
            painter.circle_filled(c, screw_r + 1.2, egui::Color32::from_rgb(100, 116, 139));
            painter.circle_filled(c, screw_r, egui::Color32::from_rgb(203, 213, 225));
            painter.circle_stroke(
                c,
                screw_r,
                egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(51, 65, 85)),
            );
            let d = screw_r * 0.56;
            let st = egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(51, 65, 85));
            painter.line_segment([egui::pos2(c.x - d, c.y - d * 0.5), egui::pos2(c.x + d, c.y + d * 0.5)], st);
            painter.line_segment([egui::pos2(c.x - d * 0.5, c.y + d), egui::pos2(c.x + d * 0.5, c.y - d)], st);
        }

        // Вертикальный стык полюсов
        if p > 0 {
            let sx = rect.left() + pole_w * p as f32;
            painter.line_segment(
                [egui::pos2(sx, rect.top() + 2.0), egui::pos2(sx, rect.bottom() - 2.0)],
                egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(203, 213, 225)),
            );
        }
    }

    // 3. Обозначение (QF1) и серия ETIMAT 10 в верхней части пластрона
    painter.text(
        egui::pos2(face.center().x, face.top() + fh * 0.14),
        egui::Align2::CENTER_CENTER,
        format!("{} • ETIMAT 10", dev.designation),
        egui::FontId::proportional((w * 0.072).clamp(8.5, 11.5)),
        egui::Color32::from_rgb(15, 23, 42),
    );

    // 4. Массивная черная объединенная рукоятка с белыми межполюсными ребрами
    let bar_cy = face.top() + fh * 0.44;
    let bar_h = (fh * 0.28).clamp(14.0, 24.0);
    let recess = egui::Rect::from_center_size(
        egui::pos2(face.center().x, bar_cy),
        egui::vec2(w - 10.0, bar_h + 6.0),
    );
    painter.rect_filled(recess, 2.5_f32, egui::Color32::from_rgb(203, 213, 225));
    painter.rect_stroke(
        recess,
        2.5_f32,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(148, 163, 184)),
    );

    // Черная перекладина тумблера
    let lever = egui::Rect::from_center_size(
        egui::pos2(face.center().x, bar_cy + 1.0),
        egui::vec2(w - 14.0, bar_h),
    );
    painter.rect_filled(lever, 2.5_f32, egui::Color32::from_rgb(28, 32, 38));
    // Светлый верхний блик на рукоятке
    painter.rect_filled(
        egui::Rect::from_min_size(lever.min, egui::vec2(lever.width(), (bar_h * 0.30).max(3.0))),
        2.0_f32,
        egui::Color32::from_rgb(64, 72, 84),
    );
    painter.rect_stroke(
        lever,
        2.5_f32,
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(15, 23, 42)),
    );

    // Белые ребра-воротники между полюсами сверху рукоятки (как на фото ETIMAT 10)
    for p in 1..poles {
        let rx = rect.left() + pole_w * p as f32;
        let rib = egui::Rect::from_center_size(
            egui::pos2(rx, recess.top() + 3.0),
            egui::vec2(6.0, 7.0),
        );
        painter.rect_filled(rib, 1.5_f32, egui::Color32::from_rgb(241, 245, 249));
        painter.rect_stroke(
            rib,
            1.5_f32,
            egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(148, 163, 184)),
        );
    }

    // 5. Прямоугольные окошки индикатора состояния под каждым полюсом (зеленые/красные)
    let ind_y = face.top() + fh * 0.72;
    let ind_w = (pole_w * 0.24).clamp(7.0, 12.0);
    let ind_h = (fh * 0.095).clamp(5.0, 8.0);
    for p in 0..poles {
        let ix = rect.left() + pole_w * (p as f32 + 0.36);
        let win = egui::Rect::from_center_size(egui::pos2(ix, ind_y), egui::vec2(ind_w, ind_h));
        painter.rect_filled(win, 1.0_f32, egui::Color32::from_rgb(34, 197, 94));
        painter.rect_stroke(
            win,
            1.0_f32,
            egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(51, 65, 85)),
        );
    }

    // 6. Фирменный малиновый логотип ETI + номинал и 20kA снизу лицевой панели
    let eti_badge = egui::Rect::from_min_size(
        egui::pos2(face.left() + 4.0, face.bottom() - fh * 0.23),
        egui::vec2((w * 0.14).clamp(13.0, 20.0), (fh * 0.18).clamp(9.0, 14.0)),
    );
    painter.rect_filled(eti_badge, 1.5_f32, egui::Color32::from_rgb(219, 39, 119));
    painter.text(
        eti_badge.center(),
        egui::Align2::CENTER_CENTER,
        "ETI",
        egui::FontId::proportional((w * 0.062).clamp(6.5, 8.5)),
        egui::Color32::WHITE,
    );

    painter.text(
        egui::pos2(eti_badge.right() + 5.0, face.bottom() - fh * 0.14),
        egui::Align2::LEFT_CENTER,
        format!("{}  ~400V", dev.rating),
        egui::FontId::proportional((w * 0.068).clamp(7.5, 9.5)),
        egui::Color32::from_rgb(30, 41, 59),
    );

    // 7. Внешняя рамка и подсветка выделения
    let border = if is_selected {
        egui::Stroke::new(2.5_f32, egui::Color32::from_rgb(37, 99, 235))
    } else {
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(100, 116, 139))
    };
    painter.rect_stroke(rect, 3.0_f32, border);
}


/// Рисует модульный автомат ETI ETIMAT 6 3p+N (4М, 70.4×85 мм):
/// белый 4-полюсный корпус, светло-серая объединенная рукоятка с маркировкой I-ON,
/// 4 оранжевых окошка индикации, малиновый логотип ETI, «ETIMAT 6», маркировка N на 4-м полюсе.
fn draw_etimat6_3pn(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let poles: usize = 4;
    let pole_w = w / poles as f32;

    // 1. Белый корпус 85 мм (пластрон 45 мм = ~53% по центру)
    painter.rect_filled(rect, 3.0_f32, egui::Color32::from_rgb(244, 246, 250));

    let bay_h = h * 0.235;
    let face_top = rect.top() + bay_h;
    let face_bot = rect.bottom() - bay_h;

    painter.rect_filled(
        egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), face_top)),
        2.0_f32,
        egui::Color32::from_rgb(230, 234, 240),
    );
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(rect.left(), face_bot), rect.max),
        2.0_f32,
        egui::Color32::from_rgb(230, 234, 240),
    );

    let face = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 1.0, face_top),
        egui::pos2(rect.right() - 1.0, face_bot),
    );
    let fh = face.height();
    painter.rect_filled(face, 1.5_f32, egui::Color32::from_rgb(250, 251, 253));
    painter.line_segment(
        [face.left_top(), face.right_top()],
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(180, 192, 206)),
    );
    painter.line_segment(
        [face.left_bottom(), face.right_bottom()],
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(165, 178, 196)),
    );

    // 2. 4 полюса: винты клемм сверху и снизу + вертикальные швы + метка N на 4-м полюсе
    let screw_r = (pole_w * 0.17).clamp(3.2, 5.8);
    for p in 0..poles {
        let pcx = rect.left() + pole_w * (p as f32 + 0.5);
        draw_terminal_screw(painter, egui::pos2(pcx, rect.top() + bay_h * 0.48), screw_r);
        draw_terminal_screw(painter, egui::pos2(pcx, rect.bottom() - bay_h * 0.48), screw_r);

        if p > 0 {
            let sx = rect.left() + pole_w * p as f32;
            painter.line_segment(
                [egui::pos2(sx, rect.top() + 2.0), egui::pos2(sx, rect.bottom() - 2.0)],
                egui::Stroke::new(0.75_f32, egui::Color32::from_rgb(203, 213, 225)),
            );
        }
    }
    // Маркировка N внизу слева 4-го полюса (чисто, без наезда на винт)
    painter.text(
        egui::pos2(rect.left() + pole_w * 3.12, rect.bottom() - bay_h * 0.24),
        egui::Align2::CENTER_CENTER,
        "N",
        egui::FontId::proportional((pole_w * 0.26).clamp(6.5, 9.0)),
        egui::Color32::from_rgb(51, 65, 85),
    );

    // 3. Обозначение (QF1) в верхней части пластрона
    painter.text(
        egui::pos2(face.center().x, face.top() + fh * 0.13),
        egui::Align2::CENTER_CENTER,
        format!("{} • ETIMAT 6", dev.designation),
        egui::FontId::proportional((w * 0.075).clamp(8.0, 10.5)),
        egui::Color32::from_rgb(15, 23, 42),
    );

    // 4. Фирменная светло-серая объединенная рукоятка ETIMAT 6 с 4 барабанами «I-ON»
    let bar_cy = face.top() + fh * 0.43;
    let bar_h = (fh * 0.28).clamp(13.0, 22.0);
    for p in 0..poles {
        let pcx = rect.left() + pole_w * (p as f32 + 0.5);
        let barrel = egui::Rect::from_center_size(
            egui::pos2(pcx, bar_cy + 1.0),
            egui::vec2((pole_w - 5.0).max(8.0), bar_h),
        );
        painter.rect_filled(barrel, 2.0_f32, egui::Color32::from_rgb(156, 163, 175));
        painter.rect_stroke(
            barrel,
            2.0_f32,
            egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(75, 85, 99)),
        );
        painter.text(
            barrel.center(),
            egui::Align2::CENTER_CENTER,
            "I-ON",
            egui::FontId::proportional((pole_w * 0.19).clamp(5.0, 7.5)),
            egui::Color32::from_rgb(55, 65, 81),
        );
    }
    // Верхняя серая соединительная планка тумблера (в положении ВКЛ — сверху)
    let top_bar = egui::Rect::from_min_size(
        egui::pos2(face.left() + 2.0, bar_cy - bar_h * 0.52),
        egui::vec2(face.width() - 4.0, (bar_h * 0.36).max(5.0)),
    );
    painter.rect_filled(top_bar, 2.0_f32, egui::Color32::from_rgb(175, 182, 192));
    painter.rect_stroke(
        top_bar,
        2.0_f32,
        egui::Stroke::new(0.85_f32, egui::Color32::from_rgb(75, 85, 99)),
    );

    // 5. 4 оранжево-красных окошка индикатора состояния под каждым полюсом
    let ind_y = face.top() + fh * 0.69;
    let ind_w = (pole_w * 0.30).clamp(5.5, 9.5);
    let ind_h = (fh * 0.085).clamp(4.0, 6.5);
    for p in 0..poles {
        let pcx = rect.left() + pole_w * (p as f32 + 0.5);
        let win = egui::Rect::from_center_size(egui::pos2(pcx, ind_y), egui::vec2(ind_w, ind_h));
        painter.rect_filled(win, 1.0_f32, egui::Color32::from_rgb(234, 88, 12));
        painter.rect_stroke(
            win,
            1.0_f32,
            egui::Stroke::new(0.6_f32, egui::Color32::from_rgb(124, 45, 18)),
        );
    }

    // 6. Малиновый логотип ETI + номинал C40 / 6000 (3P+N) внизу пластрона
    let eti_badge = egui::Rect::from_min_size(
        egui::pos2(face.left() + 3.0, face.bottom() - fh * 0.23),
        egui::vec2((w * 0.15).clamp(12.0, 18.0), (fh * 0.18).clamp(8.5, 13.0)),
    );
    painter.rect_filled(eti_badge, 1.5_f32, egui::Color32::from_rgb(219, 39, 119));
    painter.text(
        eti_badge.center(),
        egui::Align2::CENTER_CENTER,
        "ETI",
        egui::FontId::proportional((w * 0.065).clamp(6.0, 8.0)),
        egui::Color32::WHITE,
    );

    painter.text(
        egui::pos2(eti_badge.right() + 4.0, face.bottom() - fh * 0.14),
        egui::Align2::LEFT_CENTER,
        format!("{}  3P+N", dev.rating),
        egui::FontId::proportional((w * 0.072).clamp(7.0, 9.5)),
        egui::Color32::from_rgb(30, 41, 59),
    );

    // 7. Внешняя рамка и подсветка выделения
    let border = if is_selected {
        egui::Stroke::new(2.5_f32, egui::Color32::from_rgb(37, 99, 235))
    } else {
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(100, 116, 139))
    };
    painter.rect_stroke(rect, 3.0_f32, border);
}


/// Рисует независимый расцепитель ETI DA ETIMAT 10 230V (27×90 мм, 1.5М):
/// белый корпус 90 мм, верхняя и нижняя клеммы катушки, черный тумблер «O-OFF»
/// с выступающей сцепной тягой, зеленое окошко индикатора и подпись «DA ETIMAT10 / 230V».
fn draw_da_etimat10(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let cx = rect.center().x;

    // 1. Внешний белый корпус 27×90 мм (пластрон 45 мм = ровно 50% по центру)
    painter.rect_filled(rect, 3.0_f32, egui::Color32::from_rgb(243, 246, 250));

    let bay_h = h * 0.25;
    let face_top = rect.top() + bay_h;
    let face_bot = rect.bottom() - bay_h;

    painter.rect_filled(
        egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), face_top)),
        2.0_f32,
        egui::Color32::from_rgb(228, 233, 240),
    );
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(rect.left(), face_bot), rect.max),
        2.0_f32,
        egui::Color32::from_rgb(228, 233, 240),
    );

    // Верхняя и нижняя круглые клеммы катушки расцепителя
    let screw_r = (w * 0.17).clamp(4.0, 7.2);
    draw_terminal_screw(painter, egui::pos2(cx, rect.top() + bay_h * 0.48), screw_r);
    draw_terminal_screw(painter, egui::pos2(cx, rect.bottom() - bay_h * 0.48), screw_r);

    // 2. Выступающий пластрон 45 мм
    let face = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 1.0, face_top),
        egui::pos2(rect.right() - 1.0, face_bot),
    );
    let fh = face.height();
    painter.rect_filled(face, 1.5_f32, egui::Color32::from_rgb(249, 250, 252));
    painter.line_segment(
        [face.left_top(), face.right_top()],
        egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(175, 187, 204)),
    );
    painter.line_segment(
        [face.left_bottom(), face.right_bottom()],
        egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(160, 173, 192)),
    );

    // Позиционное обозначение (MX1...) сверху пластрона
    painter.text(
        egui::pos2(cx, face.top() + fh * 0.12),
        egui::Align2::CENTER_CENTER,
        &dev.designation,
        egui::FontId::proportional((w * 0.21).clamp(8.0, 10.5)),
        egui::Color32::from_rgb(15, 23, 42),
    );

    // 3. Черный тумблер с маркировкой O-OFF и выступающей перекладиной зацепления
    let tog_y = face.top() + fh * 0.42;
    let tog_w = (w * 0.62).max(14.0);
    let tog_h = (fh * 0.28).clamp(14.0, 22.0);
    let recess = egui::Rect::from_center_size(
        egui::pos2(cx, tog_y),
        egui::vec2(tog_w + 4.0, tog_h + 6.0),
    );
    painter.rect_filled(recess, 2.0_f32, egui::Color32::from_rgb(203, 213, 225));

    let barrel = egui::Rect::from_center_size(egui::pos2(cx, tog_y), egui::vec2(tog_w, tog_h));
    painter.rect_filled(barrel, 2.0_f32, egui::Color32::from_rgb(28, 32, 38));
    painter.rect_stroke(
        barrel,
        2.0_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(15, 23, 42)),
    );
    painter.text(
        egui::pos2(cx, tog_y - 2.0),
        egui::Align2::CENTER_CENTER,
        "O-OFF",
        egui::FontId::proportional((w * 0.14).clamp(5.5, 7.5)),
        egui::Color32::from_rgb(148, 163, 184),
    );

    // Выступающий рычажок внизу барабана (перекладина зацепления с автоматом)
    let lip = egui::Rect::from_min_size(
        egui::pos2(face.left() + 3.0, barrel.bottom() - 5.0),
        egui::vec2(face.width() - 4.0, 6.5),
    );
    painter.rect_filled(lip, 2.0_f32, egui::Color32::from_rgb(38, 44, 54));
    painter.rect_stroke(
        lip,
        2.0_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(15, 23, 42)),
    );

    // 4. Зеленое окошко индикатора состояния под тумблером
    let ind_rect = egui::Rect::from_center_size(
        egui::pos2(cx, face.top() + fh * 0.69),
        egui::vec2((w * 0.34).clamp(8.0, 14.0), (fh * 0.085).clamp(4.5, 7.0)),
    );
    painter.rect_filled(ind_rect, 1.0_f32, egui::Color32::from_rgb(22, 163, 74));
    painter.rect_stroke(
        ind_rect,
        1.0_f32,
        egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(51, 65, 85)),
    );

    // 5. Подчеркнутая маркировка «DA ETIMAT10» и «230V» внизу пластрона
    let lbl_y = face.bottom() - fh * 0.19;
    let da_title = if dev.physical_width_mm() < 22.0 { "DA 10" } else { "DA ETIMAT10" };
    painter.text(
        egui::pos2(cx, lbl_y),
        egui::Align2::CENTER_CENTER,
        da_title,
        egui::FontId::proportional((w * 0.15).clamp(5.5, 7.5)),
        egui::Color32::from_rgb(51, 65, 85),
    );
    painter.line_segment(
        [egui::pos2(face.left() + 3.0, lbl_y + 4.5), egui::pos2(face.right() - 3.0, lbl_y + 4.5)],
        egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(100, 116, 139)),
    );
    painter.text(
        egui::pos2(cx, face.bottom() - fh * 0.07),
        egui::Align2::CENTER_CENTER,
        "230V",
        egui::FontId::proportional((w * 0.16).clamp(6.0, 8.0)),
        egui::Color32::from_rgb(71, 85, 105),
    );

    // 6. Внешняя рамка и подсветка выделения
    let border = if is_selected {
        egui::Stroke::new(2.5_f32, egui::Color32::from_rgb(37, 99, 235))
    } else {
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(100, 116, 139))
    };
    painter.rect_stroke(rect, 3.0_f32, border);
}

/// Рисует реалистичный фасад модульного аппарата на DIN-рейке.

/// Рисует дифавтомат АСКО-УКРЕМ ДВ-2002 (1P+N, 2М, 36×81 мм, пластрон 45 мм):
/// - слева на пластроне крупная синяя кнопка «T», мини-схема, стрелка ВМИК/ВИМК и красное окно состояния;
/// - справа фирменный логотип АСКО-УКРЕМ с синей полосой, ДВ-2002, номинал и синий рычажок;
/// - клеммы N и 1/2 расположены в правой половине корпуса (с подписью «N» слева от нулевого винта).
fn draw_asko_dv2002(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let cy = rect.center().y;

    // 1. Внешний светло-кремовый корпус (81 мм)
    painter.rect_filled(rect, 3.0_f32, egui::Color32::from_rgb(244, 245, 247));

    // Пропорция выступающего пластрона: 45 мм из 81 мм (~55.5%)
    let plastron_h = (h * (45.0 / 81.0)).clamp(h * 0.48, h - 18.0);
    let plastron = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, cy),
        egui::vec2(w, plastron_h),
    );

    // 2. Верхние и нижние клеммы в правой половине корпуса (N на 58%, L на 83% ширины)
    let top_y = (rect.top() + plastron.top()) * 0.5;
    let bot_y = (plastron.bottom() + rect.bottom()) * 0.5;
    let screw_r = (w * 0.085).clamp(3.0, 6.2);
    let n_x = rect.left() + w * 0.58;
    let l_x = rect.left() + w * 0.83;

    draw_terminal_screw(painter, egui::pos2(n_x, top_y), screw_r);
    draw_terminal_screw(painter, egui::pos2(l_x, top_y), screw_r);
    draw_terminal_screw(painter, egui::pos2(n_x, bot_y), screw_r);
    draw_terminal_screw(painter, egui::pos2(l_x, bot_y), screw_r);

    // Маркировка «N» слева от нулевых клемм (как на фото ДВ-2002)
    painter.text(
        egui::pos2(n_x - screw_r * 2.1, top_y),
        egui::Align2::CENTER_CENTER,
        "N",
        egui::FontId::proportional((w * 0.14).clamp(7.0, 10.5)),
        egui::Color32::from_rgb(15, 23, 42),
    );
    painter.text(
        egui::pos2(n_x - screw_r * 2.1, bot_y),
        egui::Align2::CENTER_CENTER,
        "N",
        egui::FontId::proportional((w * 0.14).clamp(7.0, 10.5)),
        egui::Color32::from_rgb(15, 23, 42),
    );

    // 3. Передний пластрон 45 мм (две половины: левая — блок Тест, правая — автомат)
    painter.rect_filled(plastron, 1.5_f32, egui::Color32::from_rgb(252, 253, 255));
    painter.rect_stroke(
        plastron,
        1.5_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(148, 163, 184)),
    );
    let split_x = rect.left() + w * 0.44;
    painter.line_segment(
        [egui::pos2(split_x, plastron.top()), egui::pos2(split_x, plastron.bottom())],
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(203, 213, 225)),
    );

    let left_cx = (plastron.left() + split_x) * 0.5;
    let right_cx = (split_x + plastron.right()) * 0.5;
    let left_w = split_x - plastron.left();
    let right_w = plastron.right() - split_x;

    // 4. Левая половина: крупная синяя кнопка «T» сверху
    let t_btn = egui::Rect::from_min_size(
        egui::pos2(plastron.left() + 2.5, plastron.top() + 2.5),
        egui::vec2((left_w - 5.0).max(8.0), (plastron_h * 0.22).clamp(10.0, 20.0)),
    );
    painter.rect_filled(t_btn, 2.0_f32, egui::Color32::from_rgb(37, 99, 235));
    painter.rect_stroke(
        t_btn,
        2.0_f32,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(29, 78, 216)),
    );
    painter.text(
        t_btn.center(),
        egui::Align2::CENTER_CENTER,
        "T",
        egui::FontId::proportional((t_btn.height() * 0.68).clamp(7.5, 12.0)),
        egui::Color32::WHITE,
    );

    // Обозначение (QFD1) под кнопкой T
    painter.text(
        egui::pos2(left_cx, t_btn.bottom() + plastron_h * 0.14),
        egui::Align2::CENTER_CENTER,
        &dev.designation,
        egui::FontId::proportional((left_w * 0.30).clamp(6.8, 9.8)),
        egui::Color32::from_rgb(15, 23, 42),
    );

    // Мини-иконка схемы + красное окно индикации срабатывания внизу слева
    let ind_y = plastron.bottom() - plastron_h * 0.20;
    let ind_rect = egui::Rect::from_center_size(
        egui::pos2(left_cx, ind_y),
        egui::vec2((left_w * 0.56).clamp(8.0, 18.0), (plastron_h * 0.09).clamp(4.0, 7.5)),
    );
    painter.rect_filled(ind_rect, 1.0_f32, egui::Color32::from_rgb(220, 38, 38));
    painter.rect_stroke(
        ind_rect,
        1.0_f32,
        egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(127, 29, 29)),
    );

    // 5. Правая половина: логотип АСКО-УКРЕМ + синяя полоса + ДВ-2002 + номинал + синий рычажок
    let bar_x = split_x + 2.5;
    let bar_w = (right_w - 5.0).max(10.0);
    // Оранжевый штрих логотипа + синяя плашка
    painter.rect_filled(
        egui::Rect::from_min_size(egui::pos2(bar_x, plastron.top() + 3.0), egui::vec2(bar_w * 0.28, 3.0)),
        0.5_f32,
        egui::Color32::from_rgb(249, 115, 22),
    );
    painter.text(
        egui::pos2(right_cx + 2.0, plastron.top() + 6.0),
        egui::Align2::CENTER_CENTER,
        "аско",
        egui::FontId::proportional((right_w * 0.22).clamp(6.2, 8.8)),
        egui::Color32::from_rgb(30, 58, 138),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(bar_x, plastron.top() + 11.0),
            egui::vec2(bar_w, (plastron_h * 0.07).clamp(3.5, 6.0)),
        ),
        0.5_f32,
        egui::Color32::from_rgb(30, 58, 138),
    );

    // Маркировка ДВ-2002 и номинал
    painter.text(
        egui::pos2(right_cx, plastron.top() + plastron_h * 0.30),
        egui::Align2::CENTER_CENTER,
        "ДВ-2002",
        egui::FontId::proportional((right_w * 0.20).clamp(6.0, 8.5)),
        egui::Color32::from_rgb(30, 58, 138),
    );
    painter.text(
        egui::pos2(right_cx, plastron.top() + plastron_h * 0.43),
        egui::Align2::CENTER_CENTER,
        &dev.rating,
        egui::FontId::proportional((right_w * 0.17).clamp(5.6, 8.0)),
        egui::Color32::from_rgb(15, 23, 42),
    );

    // Синий рычажок АСКО-УКРЕМ в нижней части правой половины
    let handle_c = egui::pos2(right_cx, plastron.bottom() - plastron_h * 0.24);
    let handle_w = (right_w * 0.70).clamp(12.0, 26.0);
    let handle_h = (plastron_h * 0.24).clamp(10.0, 18.0);
    draw_toggle_handle(
        painter,
        handle_c,
        handle_w,
        handle_h,
        egui::Color32::from_rgb(37, 99, 235),
        egui::Color32::from_rgb(96, 165, 250),
        false,
    );

    // Внешняя рамка и подсветка выделения
    let border_col = if is_selected {
        egui::Color32::from_rgb(37, 99, 235)
    } else {
        egui::Color32::from_rgb(100, 116, 139)
    };
    let border_w = if is_selected { 2.4_f32 } else { 1.0_f32 };
    painter.rect_stroke(rect, 3.0_f32, egui::Stroke::new(border_w, border_col));
}


/// Рисует устройство защиты от дугового пробоя Takel AFDD (1P+N, 2М, 35.5×83.5 мм):
/// слева логотип TAKEL, AFDD + номинал, зеленый индикатор и синий рычажок;
/// справа желтая кнопка «T» (ТЕСТ), 3 полосы LED-индикации (МЕРЕЖА / АВАРІЯ / ДУГА) и обозначение;
/// клеммы симметричные (L слева, N справа с маркировкой N).
fn draw_takel_afdd(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let cy = rect.center().y;

    // 1. Внешний светло-серый корпус (83.5 мм)
    painter.rect_filled(rect, 3.0_f32, egui::Color32::from_rgb(242, 244, 247));

    // Пропорция выступающего пластрона: 45 мм из 83.5 мм (~53.9%)
    let plastron_h = (h * (45.0 / 83.5)).clamp(h * 0.48, h - 18.0);
    let plastron = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, cy),
        egui::vec2(w, plastron_h),
    );

    // 2. Симметричные верхние и нижние клеммы (L на 25%, N на 75% ширины — совпадает с wiring.rs)
    let top_y = rect.top() + (h * 0.105).clamp(6.0, 14.0);
    let bot_y = rect.bottom() - (h * 0.105).clamp(6.0, 14.0);
    let screw_r = (w * 0.088).clamp(3.0, 6.2);
    let l_x = rect.left() + w * 0.25;
    let n_x = rect.left() + w * 0.75;

    draw_terminal_screw(painter, egui::pos2(l_x, top_y), screw_r);
    draw_terminal_screw(painter, egui::pos2(n_x, top_y), screw_r);
    draw_terminal_screw(painter, egui::pos2(l_x, bot_y), screw_r);
    draw_terminal_screw(painter, egui::pos2(n_x, bot_y), screw_r);

    // Тиснение «N» в правом верхнем и правом нижнем углу корпуса
    let n_font = egui::FontId::proportional((w * 0.125).clamp(6.5, 9.5));
    let n_col = egui::Color32::from_rgb(100, 116, 139);
    painter.text(
        egui::pos2(rect.right() - w * 0.08, top_y),
        egui::Align2::CENTER_CENTER,
        "N",
        n_font.clone(),
        n_col,
    );
    painter.text(
        egui::pos2(rect.right() - w * 0.08, bot_y),
        egui::Align2::CENTER_CENTER,
        "N",
        n_font,
        n_col,
    );

    // 3. Передняя панель (пластрон 45 мм)
    painter.rect_filled(plastron, 1.5_f32, egui::Color32::from_rgb(250, 251, 253));
    painter.rect_stroke(
        plastron,
        1.5_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(148, 163, 184)),
    );

    let split_x = rect.left() + w * 0.56;
    let left_cx = (plastron.left() + split_x) * 0.5;
    let right_cx = (split_x + plastron.right()) * 0.5;
    let left_w = split_x - plastron.left();
    let right_w = plastron.right() - split_x;

    // 4. Левая часть: логотип TAKEL, AFDD + номинал, зеленый индикатор, синий рычажок
    let logo_y = plastron.top() + plastron_h * 0.11;
    let badge_sz = (plastron_h * 0.11).clamp(5.0, 9.0);
    let badge = egui::Rect::from_center_size(
        egui::pos2(plastron.left() + 3.0 + badge_sz * 0.5, logo_y),
        egui::vec2(badge_sz, badge_sz),
    );
    painter.rect_filled(badge, 1.0_f32, egui::Color32::from_rgb(30, 58, 138));
    painter.text(
        egui::pos2(badge.right() + 2.0, logo_y),
        egui::Align2::LEFT_CENTER,
        "TAKEL",
        egui::FontId::proportional((left_w * 0.21).clamp(6.0, 9.0)),
        egui::Color32::from_rgb(15, 23, 42),
    );

    // Маркировка AFDD и номинал (например, C16)
    let short_amp = dev
        .rating
        .split(|c: char| c == '/' || c.is_whitespace())
        .next()
        .unwrap_or(&dev.rating);
    painter.text(
        egui::pos2(left_cx, plastron.top() + plastron_h * 0.26),
        egui::Align2::CENTER_CENTER,
        "AFDD",
        egui::FontId::proportional((left_w * 0.20).clamp(6.0, 8.8)),
        egui::Color32::from_rgb(15, 23, 42),
    );
    painter.text(
        egui::pos2(left_cx, plastron.top() + plastron_h * 0.39),
        egui::Align2::CENTER_CENTER,
        short_amp,
        egui::FontId::proportional((left_w * 0.24).clamp(6.8, 10.0)),
        egui::Color32::from_rgb(30, 64, 175),
    );

    // Овальный зеленый индикатор состояния контактов
    let pill = egui::Rect::from_center_size(
        egui::pos2(left_cx, plastron.top() + plastron_h * 0.51),
        egui::vec2((left_w * 0.34).clamp(7.0, 14.0), (plastron_h * 0.065).clamp(3.0, 5.5)),
    );
    painter.rect_filled(pill, 2.0_f32, egui::Color32::from_rgb(22, 163, 74));
    painter.rect_stroke(
        pill,
        2.0_f32,
        egui::Stroke::new(0.6_f32, egui::Color32::from_rgb(20, 83, 45)),
    );

    // Синий рычажок в нижней части левой половины
    let handle_c = egui::pos2(left_cx, plastron.bottom() - plastron_h * 0.22);
    let handle_w = (left_w * 0.72).clamp(12.0, 26.0);
    let handle_h = (plastron_h * 0.25).clamp(10.0, 18.0);
    draw_toggle_handle(
        painter,
        handle_c,
        handle_w,
        handle_h,
        egui::Color32::from_rgb(37, 99, 235),
        egui::Color32::from_rgb(96, 165, 250),
        false,
    );

    // 5. Правая часть: желтая кнопка «T» (ТЕСТ), 3 LED-полосы и обозначение (QFD1)
    let t_sz = (right_w * 0.58).clamp(9.0, 18.0);
    let t_btn = egui::Rect::from_center_size(
        egui::pos2(right_cx, plastron.top() + plastron_h * 0.16),
        egui::vec2(t_sz, t_sz * 0.88),
    );
    painter.rect_filled(t_btn, 2.0_f32, egui::Color32::from_rgb(234, 179, 8));
    painter.rect_stroke(
        t_btn,
        2.0_f32,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(161, 98, 7)),
    );
    painter.text(
        t_btn.center(),
        egui::Align2::CENTER_CENTER,
        "T",
        egui::FontId::proportional((t_sz * 0.62).clamp(6.8, 11.0)),
        egui::Color32::from_rgb(113, 63, 18),
    );
    painter.text(
        egui::pos2(right_cx, t_btn.bottom() + plastron_h * 0.065),
        egui::Align2::CENTER_CENTER,
        "ТЕСТ",
        egui::FontId::proportional((right_w * 0.20).clamp(5.2, 7.2)),
        egui::Color32::from_rgb(51, 65, 85),
    );

    // 3 горизонтальных индикатора: МЕРЕЖА (зеленый), АВАРІЯ, ДУГА
    let led_w = (right_w * 0.52).clamp(7.0, 15.0);
    let led_h = (plastron_h * 0.055).clamp(2.5, 4.5);
    let led_colors = [
        egui::Color32::from_rgb(34, 197, 94),   // МЕРЕЖА
        egui::Color32::from_rgb(148, 163, 184), // АВАРІЯ
        egui::Color32::from_rgb(148, 163, 184), // ДУГА
    ];
    for (idx, col) in led_colors.iter().enumerate() {
        let ly = plastron.top() + plastron_h * (0.43 + idx as f32 * 0.115);
        let led_r = egui::Rect::from_center_size(
            egui::pos2(right_cx, ly),
            egui::vec2(led_w, led_h),
        );
        painter.rect_filled(led_r, 0.8_f32, *col);
        painter.rect_stroke(
            led_r,
            0.8_f32,
            egui::Stroke::new(0.6_f32, egui::Color32::from_rgb(71, 85, 105)),
        );
    }

    // Позиционное обозначение (QFD1...) внизу правой части
    painter.text(
        egui::pos2(right_cx, plastron.bottom() - plastron_h * 0.14),
        egui::Align2::CENTER_CENTER,
        &dev.designation,
        egui::FontId::proportional((right_w * 0.28).clamp(6.5, 9.5)),
        egui::Color32::from_rgb(15, 23, 42),
    );

    // Внешняя рамка и подсветка выделения
    let border_col = if is_selected {
        egui::Color32::from_rgb(37, 99, 235)
    } else {
        egui::Color32::from_rgb(100, 116, 139)
    };
    let border_w = if is_selected { 2.4_f32 } else { 1.0_f32 };
    painter.rect_stroke(rect, 3.0_f32, egui::Stroke::new(border_w, border_col));
}


/// Рисует реле напряжения ZUBR D2 red (2М, 36×85 мм):
/// белый корпус с боковыми фасками, клеммы 1(L)/3(N) сверху и 2(L)/4(N) снизу со стрелками,
/// красная LED-индикация «230 V» без темной рамки, 4 овальные белые кнопки (-, +, ≡, i)
/// и зеленый индикатор включения реле по центру.
fn draw_zubr_d2(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let cx = rect.center().x;
    let cy = rect.center().y;

    // 1. Внешний чистый белый корпус (36×85 мм)
    painter.rect_filled(rect, 3.0_f32, egui::Color32::from_rgb(246, 248, 250));

    // Пропорция выступающего пластрона: 45 мм из 85 мм (~52.9%)
    let plastron_h = (h * (45.0 / 85.0)).clamp(h * 0.48, h - 18.0);
    let plastron = egui::Rect::from_center_size(
        egui::pos2(cx, cy),
        egui::vec2(w, plastron_h),
    );

    // 2. Симметричные верхние (1 L, 3 N) и нижние (2 L, 4 N) клеммы
    let top_y = rect.top() + (h * 0.105).clamp(6.0, 14.0);
    let bot_y = rect.bottom() - (h * 0.105).clamp(6.0, 14.0);
    let screw_r = (w * 0.088).clamp(3.0, 6.2);
    let l_x = rect.left() + w * 0.25;
    let n_x = rect.left() + w * 0.75;

    // Вертикальные дорожки от клемм к пластрону
    let track_stroke = egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(148, 163, 184));
    painter.line_segment(
        [egui::pos2(l_x, top_y + screw_r), egui::pos2(l_x, plastron.top() - 1.5)],
        track_stroke,
    );
    painter.line_segment(
        [egui::pos2(n_x, top_y + screw_r), egui::pos2(n_x, plastron.top() - 1.5)],
        track_stroke,
    );
    // Снизу слева — символ разомкнутого контакта, справа — сплошной транзит N
    let bot_mid_y = (plastron.bottom() + bot_y - screw_r) * 0.5;
    painter.line_segment(
        [egui::pos2(l_x, plastron.bottom() + 1.5), egui::pos2(l_x + 2.2, bot_mid_y)],
        track_stroke,
    );
    painter.line_segment(
        [egui::pos2(l_x, bot_mid_y + 1.5), egui::pos2(l_x, bot_y - screw_r)],
        track_stroke,
    );
    painter.line_segment(
        [egui::pos2(n_x, plastron.bottom() + 1.5), egui::pos2(n_x, bot_y - screw_r)],
        track_stroke,
    );

    draw_terminal_screw(painter, egui::pos2(l_x, top_y), screw_r);
    draw_terminal_screw(painter, egui::pos2(n_x, top_y), screw_r);
    draw_terminal_screw(painter, egui::pos2(l_x, bot_y), screw_r);
    draw_terminal_screw(painter, egui::pos2(n_x, bot_y), screw_r);

    // Маркировка клемм (L / N) и стрелки направления тока ↓ по центру
    let lbl_font = egui::FontId::proportional((w * 0.115).clamp(5.8, 8.5));
    let lbl_col = egui::Color32::from_rgb(100, 116, 139);
    painter.text(egui::pos2(rect.left() + w * 0.08, top_y), egui::Align2::CENTER_CENTER, "L", lbl_font.clone(), lbl_col);
    painter.text(egui::pos2(rect.right() - w * 0.08, top_y), egui::Align2::CENTER_CENTER, "N", lbl_font.clone(), lbl_col);
    painter.text(egui::pos2(rect.left() + w * 0.08, bot_y), egui::Align2::CENTER_CENTER, "L", lbl_font.clone(), lbl_col);
    painter.text(egui::pos2(rect.right() - w * 0.08, bot_y), egui::Align2::CENTER_CENTER, "N", lbl_font.clone(), lbl_col);
    painter.text(egui::pos2(cx, top_y), egui::Align2::CENTER_CENTER, "↓", lbl_font.clone(), lbl_col);
    painter.text(egui::pos2(cx, bot_y), egui::Align2::CENTER_CENTER, "↓", lbl_font, lbl_col);

    // 3. Передняя панель (белый пластрон 45 мм с тонкими боковыми фасками)
    painter.rect_filled(plastron, 1.5_f32, egui::Color32::WHITE);
    painter.rect_stroke(
        plastron,
        1.5_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(180, 190, 204)),
    );
    let bevel_stroke = egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(226, 232, 240));
    painter.line_segment(
        [egui::pos2(plastron.left() + w * 0.09, plastron.top() + 1.0), egui::pos2(plastron.left() + w * 0.09, plastron.bottom() - 1.0)],
        bevel_stroke,
    );
    painter.line_segment(
        [egui::pos2(plastron.right() - w * 0.09, plastron.top() + 1.0), egui::pos2(plastron.right() - w * 0.09, plastron.bottom() - 1.0)],
        bevel_stroke,
    );

    // Позиционное обозначение (KV1) в самом верху панели
    painter.text(
        egui::pos2(cx, plastron.top() + plastron_h * 0.09),
        egui::Align2::CENTER_CENTER,
        &dev.designation,
        egui::FontId::proportional((w * 0.14).clamp(6.8, 9.8)),
        egui::Color32::from_rgb(71, 85, 105),
    );

    // 4. Красные светящиеся цифры «230» прямо на белом пластике + «V» справа
    let disp_y = plastron.top() + plastron_h * 0.29;
    let glow_rect = egui::Rect::from_center_size(
        egui::pos2(cx - w * 0.04, disp_y),
        egui::vec2(w * 0.62, plastron_h * 0.24),
    );
    painter.rect_filled(
        glow_rect,
        4.0_f32,
        egui::Color32::from_rgba_unmultiplied(239, 68, 68, 26),
    );
    painter.text(
        egui::pos2(cx - w * 0.05, disp_y),
        egui::Align2::CENTER_CENTER,
        "230",
        egui::FontId::monospace((w * 0.30).clamp(11.0, 21.0)),
        egui::Color32::from_rgb(239, 68, 68),
    );
    painter.text(
        egui::pos2(plastron.right() - w * 0.12, disp_y - plastron_h * 0.03),
        egui::Align2::CENTER_CENTER,
        "V",
        egui::FontId::proportional((w * 0.13).clamp(6.5, 9.5)),
        egui::Color32::from_rgb(100, 116, 139),
    );

    // 5. Сетка 2×2 из белых овальных кнопок (-, +, ≡, i)
    let btn_w = (w * 0.27).clamp(8.5, 18.0);
    let btn_h = (plastron_h * 0.135).clamp(5.5, 11.0);
    let btn_r = btn_h * 0.45;
    let col_l = cx - w * 0.21;
    let col_r = cx + w * 0.21;
    let row_t = plastron.top() + plastron_h * 0.54;
    let row_b = plastron.top() + plastron_h * 0.74;

    let buttons = [
        (col_l, row_t, "−"),
        (col_r, row_t, "+"),
        (col_l, row_b, "≡"),
        (col_r, row_b, "i"),
    ];
    for (bx, by, sym) in buttons {
        let br = egui::Rect::from_center_size(egui::pos2(bx, by), egui::vec2(btn_w, btn_h));
        painter.rect_filled(br, btn_r, egui::Color32::from_rgb(248, 250, 252));
        painter.rect_stroke(
            br,
            btn_r,
            egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(148, 163, 184)),
        );
        painter.text(
            br.center(),
            egui::Align2::CENTER_CENTER,
            sym,
            egui::FontId::proportional((btn_h * 0.78).clamp(6.0, 9.5)),
            egui::Color32::from_rgb(71, 85, 105),
        );
    }

    // 6. Зеленый светодиод включения нагрузки по центру между 4 кнопками
    let led_c = egui::pos2(cx, (row_t + row_b) * 0.5);
    let led_rect = egui::Rect::from_center_size(
        led_c,
        egui::vec2((w * 0.10).clamp(3.5, 6.5), (plastron_h * 0.055).clamp(2.5, 4.5)),
    );
    painter.rect_filled(
        led_rect.expand(1.5),
        2.5_f32,
        egui::Color32::from_rgba_unmultiplied(34, 197, 94, 60),
    );
    painter.rect_filled(led_rect, 1.5_f32, egui::Color32::from_rgb(34, 197, 94));

    // 7. Нижняя маркировка «ZUBR D2» и номинал тока
    let footer = format!("ZUBR {}", dev.rating);
    painter.text(
        egui::pos2(cx, plastron.bottom() - plastron_h * 0.085),
        egui::Align2::CENTER_CENTER,
        footer,
        egui::FontId::proportional((w * 0.135).clamp(6.2, 8.8)),
        egui::Color32::from_rgb(100, 116, 139),
    );

    // Внешняя рамка и подсветка выделения
    let border_col = if is_selected {
        egui::Color32::from_rgb(37, 99, 235)
    } else {
        egui::Color32::from_rgb(100, 116, 139)
    };
    let border_w = if is_selected { 2.4_f32 } else { 1.0_f32 };
    painter.rect_stroke(rect, 3.0_f32, egui::Stroke::new(border_w, border_col));
}


/// Рисует реле контроля напряжения и тока АСКО-УКРЕМ серии RKV 2P (40A / 63A, 2М, 36×86 мм):
/// верхние клеммы L / IN↓ / N, нижние L / ↓OUT / N,
/// два темных 7-сегментных дисплея (V~ и A~), логотип «аскоУКРЕМ» между ними,
/// 4 вертикальных светодиода (>U, <U, >I, Power) слева и 4 синие круглые кнопки (SET, ▲, ▼, OK) снизу.
fn draw_asko_rkv2p(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let cx = rect.center().x;
    let cy = rect.center().y;

    // 1. Внешний светло-белый корпус (36×86 мм)
    painter.rect_filled(rect, 3.0_f32, egui::Color32::from_rgb(245, 247, 250));

    // Выступающий пластрон: 45 мм из 86 мм (~52.3%)
    let plastron_h = (h * (45.0 / 86.0)).clamp(h * 0.48, h - 18.0);
    let plastron = egui::Rect::from_center_size(
        egui::pos2(cx, cy),
        egui::vec2(w, plastron_h),
    );

    // 2. Симметричные клеммы (L слева на 25%, N справа на 75%)
    let top_y = rect.top() + (h * 0.105).clamp(6.0, 14.0);
    let bot_y = rect.bottom() - (h * 0.105).clamp(6.0, 14.0);
    let screw_r = (w * 0.088).clamp(3.0, 6.2);
    let l_x = rect.left() + w * 0.25;
    let n_x = rect.left() + w * 0.75;

    draw_terminal_screw(painter, egui::pos2(l_x, top_y), screw_r);
    draw_terminal_screw(painter, egui::pos2(n_x, top_y), screw_r);
    draw_terminal_screw(painter, egui::pos2(l_x, bot_y), screw_r);
    draw_terminal_screw(painter, egui::pos2(n_x, bot_y), screw_r);

    // Маркировка L / IN / N сверху и L / OUT / N снизу
    let lbl_font = egui::FontId::proportional((w * 0.11).clamp(5.6, 8.2));
    let lbl_col = egui::Color32::from_rgb(100, 116, 139);
    painter.text(egui::pos2(rect.left() + w * 0.08, top_y), egui::Align2::CENTER_CENTER, "L", lbl_font.clone(), lbl_col);
    painter.text(egui::pos2(rect.right() - w * 0.08, top_y), egui::Align2::CENTER_CENTER, "N", lbl_font.clone(), lbl_col);
    painter.text(egui::pos2(cx, top_y), egui::Align2::CENTER_CENTER, "IN", lbl_font.clone(), lbl_col);

    painter.text(egui::pos2(rect.left() + w * 0.08, bot_y), egui::Align2::CENTER_CENTER, "L", lbl_font.clone(), lbl_col);
    painter.text(egui::pos2(rect.right() - w * 0.08, bot_y), egui::Align2::CENTER_CENTER, "N", lbl_font.clone(), lbl_col);
    painter.text(egui::pos2(cx, bot_y), egui::Align2::CENTER_CENTER, "OUT", egui::FontId::proportional((w * 0.09).clamp(5.0, 7.2)), lbl_col);

    // 3. Передняя панель (серо-белая вставка внутри рамки)
    painter.rect_filled(plastron, 1.5_f32, egui::Color32::from_rgb(248, 250, 252));
    painter.rect_stroke(
        plastron,
        1.5_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(148, 163, 184)),
    );
    let inner = plastron.shrink(2.2);
    painter.rect_filled(inner, 1.5_f32, egui::Color32::from_rgb(236, 240, 244));
    painter.rect_stroke(
        inner,
        1.5_f32,
        egui::Stroke::new(0.6_f32, egui::Color32::from_rgb(180, 190, 204)),
    );

    let ih = inner.height();
    let iw = inner.width();

    // 4. Левый столбец: 4 светодиода (>U, <U, >I, Power)
    let led_x = inner.left() + iw * 0.14;
    let led_r = (iw * 0.045).clamp(1.6, 3.0);
    let led_ys = [
        inner.top() + ih * 0.11,
        inner.top() + ih * 0.25,
        inner.top() + ih * 0.39,
        inner.top() + ih * 0.53,
    ];
    for (idx, &ly) in led_ys.iter().enumerate() {
        let col = if idx == 3 {
            egui::Color32::from_rgb(34, 197, 94) // Power — зеленый
        } else {
            egui::Color32::from_rgb(100, 116, 139)
        };
        painter.circle_filled(egui::pos2(led_x, ly), led_r, col);
        painter.circle_stroke(
            egui::pos2(led_x, ly),
            led_r,
            egui::Stroke::new(0.5_f32, egui::Color32::from_rgb(71, 85, 105)),
        );
    }

    // 5. Два темных 7-сегментных дисплея справа (V~ сверху и A~ снизу)
    let disp_x = inner.left() + iw * 0.31;
    let disp_w = (inner.right() - disp_x - 2.0).max(16.0);
    let disp_h = (ih * 0.21).clamp(9.0, 18.0);

    // Верхний дисплей: напряжение 230 V
    let disp_v = egui::Rect::from_min_size(
        egui::pos2(disp_x, inner.top() + ih * 0.06),
        egui::vec2(disp_w, disp_h),
    );
    painter.rect_filled(disp_v, 1.0_f32, egui::Color32::from_rgb(45, 55, 72));
    painter.rect_stroke(
        disp_v,
        1.0_f32,
        egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(15, 23, 42)),
    );
    painter.text(
        disp_v.center(),
        egui::Align2::CENTER_CENTER,
        "230",
        egui::FontId::monospace((disp_h * 0.78).clamp(7.0, 13.0)),
        egui::Color32::from_rgb(248, 113, 113),
    );
    painter.text(
        egui::pos2(disp_x - 3.5, disp_v.center().y),
        egui::Align2::RIGHT_CENTER,
        "V",
        egui::FontId::proportional((iw * 0.11).clamp(5.2, 7.5)),
        egui::Color32::from_rgb(30, 41, 59),
    );

    // Логотип аскоУКРЕМ между дисплеями
    let logo_y = inner.top() + ih * 0.335;
    painter.rect_filled(
        egui::Rect::from_center_size(
            egui::pos2(disp_x + 4.0, logo_y - 1.5),
            egui::vec2(5.5, 2.0),
        ),
        0.5_f32,
        egui::Color32::from_rgb(249, 115, 22),
    );
    painter.text(
        egui::pos2(disp_x + disp_w * 0.56, logo_y),
        egui::Align2::CENTER_CENTER,
        "аско",
        egui::FontId::proportional((iw * 0.14).clamp(5.8, 8.2)),
        egui::Color32::from_rgb(30, 58, 138),
    );

    // Нижний дисплей: ток (например, 12.4 A)
    let disp_a = egui::Rect::from_min_size(
        egui::pos2(disp_x, inner.top() + ih * 0.40),
        egui::vec2(disp_w, disp_h),
    );
    painter.rect_filled(disp_a, 1.0_f32, egui::Color32::from_rgb(45, 55, 72));
    painter.rect_stroke(
        disp_a,
        1.0_f32,
        egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(15, 23, 42)),
    );
    painter.text(
        disp_a.center(),
        egui::Align2::CENTER_CENTER,
        "0.0",
        egui::FontId::monospace((disp_h * 0.78).clamp(7.0, 13.0)),
        egui::Color32::from_rgb(74, 222, 128),
    );
    painter.text(
        egui::pos2(disp_x - 3.5, disp_a.center().y),
        egui::Align2::RIGHT_CENTER,
        "A",
        egui::FontId::proportional((iw * 0.11).clamp(5.2, 7.5)),
        egui::Color32::from_rgb(30, 41, 59),
    );

    // 6. Четыре синие круглые кнопки (SET, ▲, ▼, OK) в овальной рамке
    let btn_y = inner.top() + ih * 0.76;
    let btn_r = (iw * 0.095).clamp(3.2, 6.2);
    let pill = egui::Rect::from_center_size(
        egui::pos2(inner.center().x, btn_y),
        egui::vec2(iw - 3.0, btn_r * 2.55),
    );
    painter.rect_stroke(
        pill,
        btn_r * 1.25,
        egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(100, 116, 139)),
    );
    let btn_syms = ["S", "▲", "▼", "OK"];
    for (idx, sym) in btn_syms.iter().enumerate() {
        let bx = pill.left() + pill.width() * ((idx as f32 + 0.5) / 4.0);
        let bc = egui::pos2(bx, btn_y);
        painter.circle_filled(bc, btn_r, egui::Color32::from_rgb(37, 99, 235));
        painter.circle_stroke(
            bc,
            btn_r,
            egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(29, 78, 216)),
        );
        painter.text(
            bc,
            egui::Align2::CENTER_CENTER,
            *sym,
            egui::FontId::proportional((btn_r * 0.95).clamp(4.5, 7.0)),
            egui::Color32::WHITE,
        );
    }

    // 7. Нижняя строка: обозначение (KV1) + номинал (40A / 63A)
    let footer = format!("{} • {}", dev.designation, dev.rating);
    painter.text(
        egui::pos2(inner.center().x, inner.bottom() - ih * 0.085),
        egui::Align2::CENTER_CENTER,
        footer,
        egui::FontId::proportional((iw * 0.145).clamp(6.0, 8.6)),
        egui::Color32::from_rgb(15, 23, 42),
    );

    // Внешняя рамка и подсветка выделения
    let border_col = if is_selected {
        egui::Color32::from_rgb(37, 99, 235)
    } else {
        egui::Color32::from_rgb(100, 116, 139)
    };
    let border_w = if is_selected { 2.4_f32 } else { 1.0_f32 };
    painter.rect_stroke(rect, 3.0_f32, egui::Stroke::new(border_w, border_col));
}


/// Рисует автоматические выключатели АСКО-УКРЕМ серии ВА-2017 (1P 17.5×79 мм / 2P 35×79 мм):
/// фирменный логотип «аско УКРЕМ», синяя орнамент-полоса («вышиванка»),
/// зеленое окошко индикатора контактов на каждый полюс, номинал C10/C16/C25,
/// рамка «6000» и синий рычажок управления.
fn draw_asko_va2017(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let cx = rect.center().x;
    let cy = rect.center().y;
    let poles = dev.pole_count().clamp(1, 4);

    // 1. Внешний светло-белый корпус (высота 79 мм)
    painter.rect_filled(rect, 3.0_f32, egui::Color32::from_rgb(245, 247, 250));

    // Пропорция выступающего пластрона: 45 мм из 79 мм (~57.0%)
    let plastron_h = (h * (45.0 / 79.0)).clamp(h * 0.48, h - 18.0);
    let plastron = egui::Rect::from_center_size(
        egui::pos2(cx, cy),
        egui::vec2(w, plastron_h),
    );

    // 2. Верхние и нижние клеммы (строго совпадают с wiring.rs: step * (i + 0.5), 10.5% от края)
    let top_y = rect.top() + (h * 0.105).clamp(6.0, 14.0);
    let bot_y = rect.bottom() - (h * 0.105).clamp(6.0, 14.0);
    let pole_w = w / poles as f32;
    let screw_r = (pole_w * 0.175).clamp(3.0, 6.2);

    for i in 0..poles {
        let px = rect.left() + pole_w * (i as f32 + 0.5);
        draw_terminal_screw(painter, egui::pos2(px, top_y), screw_r);
        draw_terminal_screw(painter, egui::pos2(px, bot_y), screw_r);
        // Межполюсная линия стыка корпуса для 2P+
        if i > 0 {
            let seam_x = rect.left() + pole_w * i as f32;
            painter.line_segment(
                [egui::pos2(seam_x, rect.top() + 1.0), egui::pos2(seam_x, rect.bottom() - 1.0)],
                egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(203, 213, 225)),
            );
        }
    }

    // 3. Передний пластрон 45 мм
    painter.rect_filled(plastron, 1.5_f32, egui::Color32::from_rgb(252, 253, 255));
    painter.rect_stroke(
        plastron,
        1.5_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(148, 163, 184)),
    );
    if poles > 1 {
        for i in 1..poles {
            let seam_x = rect.left() + pole_w * i as f32;
            painter.line_segment(
                [egui::pos2(seam_x, plastron.top()), egui::pos2(seam_x, plastron.bottom())],
                egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(218, 225, 235)),
            );
        }
    }

    // 4. Логотип «аско» с оранжевым штрихом в верхней части (на 1-м полюсе)
    let first_pole_cx = rect.left() + pole_w * 0.5;
    let logo_y = plastron.top() + plastron_h * 0.085;
    painter.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(plastron.left() + 2.5, logo_y - 3.0),
            egui::vec2((pole_w * 0.24).clamp(4.0, 8.0), 2.2),
        ),
        0.5_f32,
        egui::Color32::from_rgb(249, 115, 22),
    );
    painter.text(
        egui::pos2(first_pole_cx + 2.0, logo_y),
        egui::Align2::CENTER_CENTER,
        "аско",
        egui::FontId::proportional((pole_w * 0.22).clamp(5.6, 8.5)),
        egui::Color32::from_rgb(30, 58, 138),
    );

    // 5. Фирменная синяя полоса-вышиванка ВА-2017 во всю ширину пластрона
    let orn_h = (plastron_h * 0.055).clamp(2.5, 4.5);
    let orn_rect = egui::Rect::from_min_size(
        egui::pos2(plastron.left() + 1.5, plastron.top() + plastron_h * 0.16),
        egui::vec2((w - 3.0).max(6.0), orn_h),
    );
    painter.rect_filled(orn_rect, 0.5_f32, egui::Color32::from_rgb(219, 234, 254));
    let mut ox = orn_rect.left() + 1.5;
    let step_x = (orn_h * 1.15).max(3.0);
    while ox + 1.5 < orn_rect.right() {
        let dot = egui::Rect::from_center_size(
            egui::pos2(ox, orn_rect.center().y),
            egui::vec2(orn_h * 0.62, orn_h * 0.62),
        );
        painter.rect_filled(dot, 0.5_f32, egui::Color32::from_rgb(49, 78, 168));
        ox += step_x;
    }

    // 6. Позиционное обозначение (QF1...) под орнаментом
    painter.text(
        egui::pos2(cx, plastron.top() + plastron_h * 0.28),
        egui::Align2::CENTER_CENTER,
        &dev.designation,
        egui::FontId::proportional((pole_w * 0.26).clamp(6.5, 9.8)),
        egui::Color32::from_rgb(15, 23, 42),
    );

    // 7. Зеленое овальное окошко индикации положения контактов на каждом полюсе
    let ind_y = plastron.top() + plastron_h * 0.40;
    let ind_w = (pole_w * 0.36).clamp(5.5, 12.0);
    let ind_h = (plastron_h * 0.055).clamp(2.8, 4.8);
    for i in 0..poles {
        let px = rect.left() + pole_w * (i as f32 + 0.5);
        let ind = egui::Rect::from_center_size(egui::pos2(px, ind_y), egui::vec2(ind_w, ind_h));
        painter.rect_filled(ind, ind_h * 0.45, egui::Color32::from_rgb(22, 163, 74));
        painter.rect_stroke(
            ind,
            ind_h * 0.45,
            egui::Stroke::new(0.6_f32, egui::Color32::from_rgb(20, 83, 45)),
        );
    }

    // 8. Номинал (C10 / C16 / C25) и плашка 6000
    painter.text(
        egui::pos2(first_pole_cx, plastron.top() + plastron_h * 0.54),
        egui::Align2::CENTER_CENTER,
        &dev.rating,
        egui::FontId::proportional((pole_w * 0.30).clamp(7.0, 10.8)),
        egui::Color32::from_rgb(15, 23, 42),
    );
    if poles >= 2 {
        let box_cx = rect.left() + pole_w * 1.5;
        let box_r = egui::Rect::from_center_size(
            egui::pos2(box_cx, plastron.top() + plastron_h * 0.54),
            egui::vec2((pole_w * 0.62).clamp(12.0, 22.0), (plastron_h * 0.11).clamp(6.0, 9.5)),
        );
        painter.rect_stroke(
            box_r,
            0.8_f32,
            egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(71, 85, 105)),
        );
        painter.text(
            box_r.center(),
            egui::Align2::CENTER_CENTER,
            "6000",
            egui::FontId::proportional((box_r.height() * 0.72).clamp(5.2, 7.5)),
            egui::Color32::from_rgb(51, 65, 85),
        );
    }

    // 9. Синий рычажок АСКО-УКРЕМ во всю ширину полюсов
    let handle_c = egui::pos2(cx, plastron.bottom() - plastron_h * 0.21);
    let handle_w = (w - 6.0).max(10.0);
    let handle_h = (plastron_h * 0.24).clamp(10.0, 17.5);
    draw_toggle_handle(
        painter,
        handle_c,
        handle_w,
        handle_h,
        egui::Color32::from_rgb(37, 99, 235),
        egui::Color32::from_rgb(96, 165, 250),
        false,
    );

    // Внешняя рамка и подсветка выделения
    let border_col = if is_selected {
        egui::Color32::from_rgb(37, 99, 235)
    } else {
        egui::Color32::from_rgb(100, 116, 139)
    };
    let border_w = if is_selected { 2.4_f32 } else { 1.0_f32 };
    painter.rect_stroke(rect, 3.0_f32, egui::Stroke::new(border_w, border_col));
}


/// Рисует автоматические выключатели Hager серий MCN / MC / MB / HMX (1P–4P):
/// фирменная бирюзовая плашка «:hager», обозначение и номинал (C10 / C16 / B16) с рамкой «6000»,
/// фирменный серо-стальной рычажок с белой риской «I» и нижнее прозрачное окошко-клипса под бирку.
fn draw_hager_mcb(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let cx = rect.center().x;
    let cy = rect.center().y;
    let poles = dev.pole_count().clamp(1, 4);
    let pole_w = w / poles as f32;

    // 1. Внешний светло-серый корпус Hager (85 мм)
    painter.rect_filled(rect, 3.0_f32, egui::Color32::from_rgb(236, 240, 244));

    // Пропорция выступающего пластрона: 45 мм из 85 мм (~52.9%)
    let plastron_h = (h * (45.0 / 85.0)).clamp(h * 0.48, h - 18.0);
    let plastron = egui::Rect::from_center_size(
        egui::pos2(cx, cy),
        egui::vec2(w, plastron_h),
    );

    // 2. Верхние и нижние клеммы (строго совпадают с wiring.rs)
    let top_y = rect.top() + (h * 0.105).clamp(6.0, 14.0);
    let bot_y = rect.bottom() - (h * 0.105).clamp(6.0, 14.0);
    let screw_r = (pole_w * 0.17).clamp(3.0, 6.0);

    for i in 0..poles {
        let px = rect.left() + pole_w * (i as f32 + 0.5);
        draw_terminal_screw(painter, egui::pos2(px, top_y), screw_r);
        draw_terminal_screw(painter, egui::pos2(px, bot_y), screw_r);
        if i > 0 {
            let seam_x = rect.left() + pole_w * i as f32;
            painter.line_segment(
                [egui::pos2(seam_x, rect.top() + 1.0), egui::pos2(seam_x, rect.bottom() - 1.0)],
                egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(198, 208, 220)),
            );
        }
    }

    // 3. Передний пластрон 45 мм
    painter.rect_filled(plastron, 1.5_f32, egui::Color32::from_rgb(247, 249, 251));
    painter.rect_stroke(
        plastron,
        1.5_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(154, 166, 180)),
    );
    if poles > 1 {
        for i in 1..poles {
            let seam_x = rect.left() + pole_w * i as f32;
            painter.line_segment(
                [egui::pos2(seam_x, plastron.top()), egui::pos2(seam_x, plastron.bottom())],
                egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(214, 222, 232)),
            );
        }
    }

    // 4. Фирменная бирюзовая полоска + «:hager» вверху первого полюса
    let hager_blue = egui::Color32::from_rgb(0, 146, 206);
    let logo_y = plastron.top() + plastron_h * 0.085;
    let bar_w = (pole_w * 0.30).clamp(6.0, 14.0);
    let bar_h = (plastron_h * 0.055).clamp(2.6, 4.5);
    let bar_rect = egui::Rect::from_min_size(
        egui::pos2(plastron.left() + 2.5, logo_y - bar_h * 0.5),
        egui::vec2(bar_w, bar_h),
    );
    painter.rect_filled(bar_rect, 1.0_f32, hager_blue);
    painter.text(
        egui::pos2(bar_rect.right() + 1.5, logo_y),
        egui::Align2::LEFT_CENTER,
        ":hager",
        egui::FontId::proportional((pole_w * 0.21).clamp(5.6, 8.6)),
        hager_blue,
    );

    // 5. Обозначение (QF1...) и номинал (C10 / C16 / C25) + рамка 6000
    let first_cx = rect.left() + pole_w * 0.5;
    painter.text(
        egui::pos2(if poles > 1 { cx } else { first_cx }, plastron.top() + plastron_h * 0.22),
        egui::Align2::CENTER_CENTER,
        &dev.designation,
        egui::FontId::proportional((pole_w * 0.25).clamp(6.4, 9.8)),
        egui::Color32::from_rgb(15, 23, 42),
    );

    painter.text(
        egui::pos2(first_cx, plastron.top() + plastron_h * 0.35),
        egui::Align2::CENTER_CENTER,
        &dev.rating,
        egui::FontId::proportional((pole_w * 0.27).clamp(6.8, 10.2)),
        egui::Color32::from_rgb(51, 65, 85),
    );

    if poles >= 2 {
        let box_cx = rect.left() + pole_w * 1.5;
        let box_r = egui::Rect::from_center_size(
            egui::pos2(box_cx, plastron.top() + plastron_h * 0.35),
            egui::vec2((pole_w * 0.56).clamp(11.0, 20.0), (plastron_h * 0.10).clamp(5.5, 8.8)),
        );
        painter.rect_stroke(
            box_r,
            0.8_f32,
            egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(100, 116, 139)),
        );
        painter.text(
            box_r.center(),
            egui::Align2::CENTER_CENTER,
            "6000",
            egui::FontId::proportional((box_r.height() * 0.72).clamp(5.0, 7.4)),
            egui::Color32::from_rgb(71, 85, 105),
        );
    }

    // 6. Фирменный серо-стальной рычажок Hager с барабаном и белой риской «I»
    let lever_y = plastron.top() + plastron_h * 0.56;
    let lever_w = (w - 5.0).max(10.0);
    let lever_h = (plastron_h * 0.22).clamp(9.0, 16.5);

    // Утопленный цилиндр-барабан за рычажком
    let drum = egui::Rect::from_center_size(
        egui::pos2(cx, lever_y + lever_h * 0.12),
        egui::vec2(lever_w, lever_h * 0.92),
    );
    painter.rect_filled(drum, 2.0_f32, egui::Color32::from_rgb(106, 118, 132));
    painter.rect_stroke(
        drum,
        2.0_f32,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(71, 85, 105)),
    );

    // Выступающая серая ручка рычажка (верхняя часть)
    let grip = egui::Rect::from_min_size(
        egui::pos2(drum.left() + 0.5, lever_y - lever_h * 0.44),
        egui::vec2(lever_w - 1.0, lever_h * 0.54),
    );
    painter.rect_filled(grip, 2.0_f32, egui::Color32::from_rgb(144, 156, 170));
    painter.rect_filled(
        egui::Rect::from_min_size(grip.min, egui::vec2(grip.width(), (grip.height() * 0.34).max(1.8))),
        1.5_f32,
        egui::Color32::from_rgb(186, 196, 208),
    );
    painter.rect_stroke(
        grip,
        2.0_f32,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(82, 94, 108)),
    );

    // Белая вертикальная риска «I» на барабане под ручкой для каждого полюса
    for i in 0..poles {
        let px = rect.left() + pole_w * (i as f32 + 0.5);
        painter.line_segment(
            [
                egui::pos2(px, grip.bottom() + 1.5),
                egui::pos2(px, (drum.bottom() - 1.5).max(grip.bottom() + 3.0)),
            ],
            egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(241, 245, 249)),
        );
    }

    // 7. Фирменное прозрачное откидное окошко под бирку (one konekt) внизу пластрона
    let win_top = plastron.top() + plastron_h * 0.74;
    let win_bot = plastron.bottom() - 1.8;
    let label_win = egui::Rect::from_min_max(
        egui::pos2(plastron.left() + 2.2, win_top),
        egui::pos2(plastron.right() - 2.2, win_bot),
    );
    painter.rect_filled(label_win, 1.8_f32, egui::Color32::from_rgb(228, 237, 245));
    // Легкий стеклянный блик по верхнему краю крышки
    painter.line_segment(
        [
            egui::pos2(label_win.left() + 1.5, label_win.top() + 1.2),
            egui::pos2(label_win.right() - 1.5, label_win.top() + 1.2),
        ],
        egui::Stroke::new(1.1_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 200)),
    );
    // Утолщенная прозрачная нижняя кромка-защелка
    painter.line_segment(
        [
            egui::pos2(label_win.left() + 1.0, label_win.bottom() - 0.8),
            egui::pos2(label_win.right() - 1.0, label_win.bottom() - 0.8),
        ],
        egui::Stroke::new(1.6_f32, egui::Color32::from_rgb(156, 186, 210)),
    );
    painter.rect_stroke(
        label_win,
        1.8_f32,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(138, 168, 192)),
    );

    let caption = if !dev.room.is_empty() {
        &dev.room
    } else if !dev.load_label.is_empty() {
        &dev.load_label
    } else {
        &dev.article
    };
    painter.text(
        label_win.center(),
        egui::Align2::CENTER_CENTER,
        caption,
        egui::FontId::proportional((label_win.height() * 0.56).clamp(6.2, 8.8)),
        egui::Color32::from_rgb(30, 41, 59),
    );

    // Внешняя рамка и подсветка выделения
    let border_col = if is_selected {
        egui::Color32::from_rgb(37, 99, 235)
    } else {
        egui::Color32::from_rgb(100, 116, 139)
    };
    let border_w = if is_selected { 2.4_f32 } else { 1.0_f32 };
    painter.rect_stroke(rect, 3.0_f32, egui::Stroke::new(border_w, border_col));
}


/// Рисует модульные рубильники (выключатели нагрузки) Hager серии SBN (2P / 3P / 4P):
/// длинная бирюзовая полоса + «:hager» во всю ширину, маркировка SBN + номинал + 400V~,
/// зеленые индикаторы положения «O» на каждом полюсе, фирменный светлый рычажок SBN
/// и нижнее прозрачное окошко-клипса под бирку.
fn draw_hager_switch(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let cx = rect.center().x;
    let cy = rect.center().y;
    let poles = dev.pole_count().clamp(1, 4);
    let pole_w = w / poles as f32;

    // 1. Внешний светло-серый корпус Hager (85 мм)
    painter.rect_filled(rect, 3.0_f32, egui::Color32::from_rgb(236, 240, 244));

    // Пропорция выступающего пластрона: 45 мм из 85 мм (~52.9%)
    let plastron_h = (h * (45.0 / 85.0)).clamp(h * 0.48, h - 18.0);
    let plastron = egui::Rect::from_center_size(
        egui::pos2(cx, cy),
        egui::vec2(w, plastron_h),
    );

    // 2. Верхние и нижние клеммы (строго совпадают с wiring.rs)
    let top_y = rect.top() + (h * 0.105).clamp(6.0, 14.0);
    let bot_y = rect.bottom() - (h * 0.105).clamp(6.0, 14.0);
    let screw_r = (pole_w * 0.17).clamp(3.0, 6.0);

    for i in 0..poles {
        let px = rect.left() + pole_w * (i as f32 + 0.5);
        draw_terminal_screw(painter, egui::pos2(px, top_y), screw_r);
        draw_terminal_screw(painter, egui::pos2(px, bot_y), screw_r);
        if i > 0 {
            let seam_x = rect.left() + pole_w * i as f32;
            painter.line_segment(
                [egui::pos2(seam_x, rect.top() + 1.0), egui::pos2(seam_x, rect.bottom() - 1.0)],
                egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(198, 208, 220)),
            );
        }
    }

    // 3. Передний пластрон 45 мм
    painter.rect_filled(plastron, 1.5_f32, egui::Color32::from_rgb(247, 249, 251));
    painter.rect_stroke(
        plastron,
        1.5_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(154, 166, 180)),
    );
    if poles > 1 {
        for i in 1..poles {
            let seam_x = rect.left() + pole_w * i as f32;
            painter.line_segment(
                [egui::pos2(seam_x, plastron.top()), egui::pos2(seam_x, plastron.bottom())],
                egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(214, 222, 232)),
            );
        }
    }

    // 4. Длинная бирюзовая полоса во всю ширину + «:hager» справа (как на SBN240)
    let hager_blue = egui::Color32::from_rgb(0, 146, 206);
    let logo_y = plastron.top() + plastron_h * 0.085;
    let logo_txt_w = (pole_w * 0.72).clamp(18.0, 32.0);
    let bar_h = (plastron_h * 0.055).clamp(2.6, 4.5);
    let bar_w = (w - logo_txt_w - 6.0).max(8.0);
    let bar_rect = egui::Rect::from_min_size(
        egui::pos2(plastron.left() + 2.5, logo_y - bar_h * 0.5),
        egui::vec2(bar_w, bar_h),
    );
    painter.rect_filled(bar_rect, 1.0_f32, hager_blue);
    painter.text(
        egui::pos2(plastron.right() - 2.5, logo_y),
        egui::Align2::RIGHT_CENTER,
        ":hager",
        egui::FontId::proportional((pole_w * 0.22).clamp(5.8, 8.8)),
        hager_blue,
    );

    // 5. Обозначение (QS1...), артикул (SBN240) и номинал (40A / 63A)
    let first_cx = rect.left() + pole_w * 0.5;
    painter.text(
        egui::pos2(if poles > 1 { cx } else { first_cx }, plastron.top() + plastron_h * 0.21),
        egui::Align2::CENTER_CENTER,
        &dev.designation,
        egui::FontId::proportional((pole_w * 0.25).clamp(6.4, 9.8)),
        egui::Color32::from_rgb(15, 23, 42),
    );
    painter.text(
        egui::pos2(first_cx, plastron.top() + plastron_h * 0.33),
        egui::Align2::CENTER_CENTER,
        &dev.rating,
        egui::FontId::proportional((pole_w * 0.25).clamp(6.5, 9.5)),
        egui::Color32::from_rgb(71, 85, 105),
    );
    if poles >= 2 {
        let right_cx = rect.right() - pole_w * 0.5;
        painter.text(
            egui::pos2(right_cx, plastron.top() + plastron_h * 0.33),
            egui::Align2::CENTER_CENTER,
            "400V~",
            egui::FontId::proportional((pole_w * 0.18).clamp(5.4, 7.8)),
            egui::Color32::from_rgb(100, 116, 139),
        );
    }

    // 6. Зеленые индикаторы «O» на барабане каждого полюса + светло-серый фирменный рычажок SBN
    let ind_y = plastron.top() + plastron_h * 0.485;
    let ind_w = (pole_w * 0.54).clamp(8.0, 18.0);
    let ind_h = (plastron_h * 0.085).clamp(4.2, 7.5);
    for i in 0..poles {
        let px = rect.left() + pole_w * (i as f32 + 0.5);
        let ind = egui::Rect::from_center_size(egui::pos2(px, ind_y), egui::vec2(ind_w, ind_h));
        painter.rect_filled(ind, 1.2_f32, egui::Color32::from_rgb(0, 148, 86));
        painter.rect_stroke(
            ind,
            1.2_f32,
            egui::Stroke::new(0.6_f32, egui::Color32::from_rgb(6, 95, 70)),
        );
        painter.text(
            ind.center(),
            egui::Align2::CENTER_CENTER,
            "O",
            egui::FontId::proportional((ind_h * 0.78).clamp(4.8, 7.2)),
            egui::Color32::WHITE,
        );
    }

    // Светлый фирменный рычажок рубильника SBN во всю ширину
    let lever_y = plastron.top() + plastron_h * 0.625;
    let lever_w = (w - 4.5).max(10.0);
    let lever_h = (plastron_h * 0.165).clamp(7.5, 13.5);
    let grip = egui::Rect::from_center_size(
        egui::pos2(cx, lever_y),
        egui::vec2(lever_w, lever_h),
    );
    painter.rect_filled(grip, 2.0_f32, egui::Color32::from_rgb(230, 234, 240));
    // Светлая верхняя грань рычажка
    painter.rect_filled(
        egui::Rect::from_min_size(grip.min, egui::vec2(grip.width(), (grip.height() * 0.38).max(2.0))),
        1.5_f32,
        egui::Color32::from_rgb(248, 250, 252),
    );
    painter.rect_stroke(
        grip,
        2.0_f32,
        egui::Stroke::new(0.9_f32, egui::Color32::from_rgb(138, 150, 164)),
    );

    // 7. Прозрачное откидное окошко под бирку внизу пластрона
    let win_top = plastron.top() + plastron_h * 0.75;
    let win_bot = plastron.bottom() - 1.8;
    let label_win = egui::Rect::from_min_max(
        egui::pos2(plastron.left() + 2.2, win_top),
        egui::pos2(plastron.right() - 2.2, win_bot),
    );
    painter.rect_filled(label_win, 1.8_f32, egui::Color32::from_rgb(228, 237, 245));
    painter.line_segment(
        [
            egui::pos2(label_win.left() + 1.5, label_win.top() + 1.2),
            egui::pos2(label_win.right() - 1.5, label_win.top() + 1.2),
        ],
        egui::Stroke::new(1.1_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 200)),
    );
    painter.line_segment(
        [
            egui::pos2(label_win.left() + 1.0, label_win.bottom() - 0.8),
            egui::pos2(label_win.right() - 1.0, label_win.bottom() - 0.8),
        ],
        egui::Stroke::new(1.6_f32, egui::Color32::from_rgb(156, 186, 210)),
    );
    painter.rect_stroke(
        label_win,
        1.8_f32,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(138, 168, 192)),
    );

    let caption = if !dev.room.is_empty() {
        &dev.room
    } else if !dev.load_label.is_empty() {
        &dev.load_label
    } else {
        &dev.article
    };
    painter.text(
        label_win.center(),
        egui::Align2::CENTER_CENTER,
        caption,
        egui::FontId::proportional((label_win.height() * 0.56).clamp(6.2, 8.8)),
        egui::Color32::from_rgb(30, 41, 59),
    );

    // Внешняя рамка и подсветка выделения
    let border_col = if is_selected {
        egui::Color32::from_rgb(37, 99, 235)
    } else {
        egui::Color32::from_rgb(100, 116, 139)
    };
    let border_w = if is_selected { 2.4_f32 } else { 1.0_f32 };
    painter.rect_stroke(rect, 3.0_f32, egui::Stroke::new(border_w, border_col));
}

pub fn draw_device_front(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let art_up = dev.article.to_uppercase();
    if art_up.starts_with("RBD") {
        draw_rbd_block(painter, rect, dev, is_selected);
        return;
    }
    if art_up.starts_with("RD ") || art_up.starts_with("RD-") || art_up.contains("002464028") {
        draw_eti_contactor(painter, rect, dev, is_selected);
        return;
    }
    if art_up.starts_with("APRV") {
        draw_aprv_ats(painter, rect, dev, is_selected);
        return;
    }
    if art_up.starts_with("TOQ5") {
        draw_toq5_ats(painter, rect, dev, is_selected);
        return;
    }
    if art_up.starts_with("ETIMAT10") || art_up.contains("002135731") {
        draw_etimat_heavy(painter, rect, dev, is_selected);
        return;
    }
    if art_up.starts_with("ETIMAT6-3PN") || art_up.contains("2146520") {
        draw_etimat6_3pn(painter, rect, dev, is_selected);
        return;
    }
    if art_up.starts_with("DA-ETIMAT") || art_up.starts_with("DA ") {
        draw_da_etimat10(painter, rect, dev, is_selected);
        return;
    }
    if art_up.starts_with("DV-2002") || art_up.starts_with("ДВ-2002") {
        draw_asko_dv2002(painter, rect, dev, is_selected);
        return;
    }
    if art_up.contains("AFDD") {
        draw_takel_afdd(painter, rect, dev, is_selected);
        return;
    }
    if art_up.starts_with("VDT63") || art_up.starts_with("ВДТ-63") {
        draw_takel_vdt63(painter, rect, dev, is_selected);
        return;
    }
    if art_up.contains("ZUBR") {
        draw_zubr_d2(painter, rect, dev, is_selected);
        return;
    }
    if art_up.starts_with("RKV") {
        draw_asko_rkv2p(painter, rect, dev, is_selected);
        return;
    }
    if art_up.starts_with("VA-2017") || art_up.starts_with("ВА-2017") {
        draw_asko_va2017(painter, rect, dev, is_selected);
        return;
    }
    if dev.brand.eq_ignore_ascii_case("Hager") && dev.category == DeviceCategory::Breaker {
        draw_hager_mcb(painter, rect, dev, is_selected);
        return;
    }
    if dev.brand.eq_ignore_ascii_case("Hager") && dev.category == DeviceCategory::Switch {
        draw_hager_switch(painter, rect, dev, is_selected);
        return;
    }
    let w = rect.width();
    let h = rect.height();
    let module_count = ((dev.width_half_modules as f32) / 2.0).ceil().max(1.0) as usize;
    let is_reserve = dev.article.to_uppercase().contains("RESERVE");

    // 1. Внешний пластиковый корпус (фирменный светло-серый пластик Hager)
    let body_fill = if is_reserve {
        egui::Color32::from_rgb(232, 236, 241)
    } else {
        egui::Color32::from_rgb(245, 247, 250)
    };
    painter.rect_filled(rect, 3.0_f32, body_fill);

    // Легкое разделение на «переднюю выступающую ступеньку» (пластрон 45 мм) и верх/низ под клеммы
    let plastron_top = rect.top() + h * 0.17;
    let plastron_bottom = rect.bottom() - h * 0.17;
    let plastron = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 1.0, plastron_top),
        egui::pos2(rect.right() - 1.0, plastron_bottom),
    );

    if !is_reserve {
        // Верхняя и нижняя зоны клемм — чуть темнее (утоплены вглубь щита)
        painter.rect_filled(
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), plastron_top)),
            2.0_f32,
            egui::Color32::from_rgb(226, 232, 240),
        );
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(rect.left(), plastron_bottom), rect.max),
            2.0_f32,
            egui::Color32::from_rgb(226, 232, 240),
        );

        // Выступающая лицевая панель (белее)
        painter.rect_filled(plastron, 1.0_f32, egui::Color32::from_rgb(250, 251, 253));
        painter.line_segment(
            [plastron.left_top(), plastron.right_top()],
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(180, 192, 206)),
        );
        painter.line_segment(
            [plastron.left_bottom(), plastron.right_bottom()],
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(180, 192, 206)),
        );
    }

    // 2. Вертикальные стыки полюсов и клеммные винты сверху/снизу
    if !is_reserve {
        let step = w / module_count as f32;
        for i in 0..module_count {
            let cx = rect.left() + step * (i as f32 + 0.5);
            // Винты сверху и снизу
            let screw_r = (step * 0.13).clamp(3.0, 5.2);
            draw_terminal_screw(painter, egui::pos2(cx, rect.top() + h * 0.085), screw_r);
            draw_terminal_screw(painter, egui::pos2(cx, rect.bottom() - h * 0.085), screw_r);

            // Тонкая линия стыка между полюсами многополюсного аппарата
            if i > 0 {
                let sx = rect.left() + step * i as f32;
                painter.line_segment(
                    [
                        egui::pos2(sx, rect.top() + 2.0),
                        egui::pos2(sx, rect.bottom() - 2.0),
                    ],
                    egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(203, 213, 225)),
                );
            }
        }
    }

    // 3. Верхняя цветная полоса-маркер категории (тонкая, аккуратная)
    let accent = match dev.category {
        DeviceCategory::Breaker => egui::Color32::from_rgb(30, 64, 175),
        DeviceCategory::Rcd => egui::Color32::from_rgb(21, 128, 61),
        DeviceCategory::Rcbo => egui::Color32::from_rgb(3, 105, 161),
        DeviceCategory::Switch => egui::Color32::from_rgb(185, 28, 28),
        DeviceCategory::Relay => egui::Color32::from_rgb(180, 83, 9),
        DeviceCategory::Spd => egui::Color32::from_rgb(194, 65, 12),
        DeviceCategory::Accessory => egui::Color32::from_rgb(100, 116, 139),
    };
    if !is_reserve {
        painter.rect_filled(
            egui::Rect::from_min_size(plastron.min, egui::vec2(plastron.width(), 4.0)),
            0.0_f32,
            accent,
        );
    }

    // 4. Уникальная начинка лицевой панели для каждой категории
    let mid_y = plastron.center().y + 3.0;
    match dev.category {
        DeviceCategory::Breaker => {
            // Маркировка и номинал в верхней части пластрона
            painter.text(
                egui::pos2(rect.center().x, plastron.top() + 12.0),
                egui::Align2::CENTER_CENTER,
                &dev.designation,
                egui::FontId::proportional(11.0),
                egui::Color32::from_rgb(15, 23, 42),
            );
            painter.text(
                egui::pos2(rect.center().x, plastron.top() + 24.0),
                egui::Align2::CENTER_CENTER,
                &dev.rating,
                egui::FontId::proportional(10.5),
                egui::Color32::from_rgb(30, 64, 175),
            );

            // Общий рычажок (на 1P — один, на 2P/3P/4P — широкая объединенная планка)
            let lever_w = (w - 14.0).max(16.0);
            draw_toggle_handle(
                painter,
                egui::pos2(rect.center().x, mid_y + 11.0),
                lever_w,
                14.0,
                egui::Color32::from_rgb(30, 41, 59),
                egui::Color32::from_rgb(71, 85, 105),
                true,
            );
        }

        DeviceCategory::Switch => {
            painter.text(
                egui::pos2(rect.center().x, plastron.top() + 12.0),
                egui::Align2::CENTER_CENTER,
                &dev.designation,
                egui::FontId::proportional(11.0),
                egui::Color32::from_rgb(15, 23, 42),
            );
            painter.text(
                egui::pos2(rect.center().x, plastron.top() + 24.0),
                egui::Align2::CENTER_CENTER,
                &dev.rating,
                egui::FontId::proportional(10.0),
                egui::Color32::from_rgb(185, 28, 28),
            );

            // Фирменный красный рычажок рубильника Hager SBN
            let lever_w = (w - 14.0).max(18.0);
            draw_toggle_handle(
                painter,
                egui::pos2(rect.center().x, mid_y + 11.0),
                lever_w,
                15.0,
                egui::Color32::from_rgb(220, 38, 38),
                egui::Color32::from_rgb(248, 113, 113),
                false,
            );
        }

        DeviceCategory::Rcd | DeviceCategory::Rcbo => {
            painter.text(
                egui::pos2(rect.center().x, plastron.top() + 12.0),
                egui::Align2::CENTER_CENTER,
                &dev.designation,
                egui::FontId::proportional(11.0),
                egui::Color32::from_rgb(15, 23, 42),
            );
            painter.text(
                egui::pos2(rect.center().x, plastron.top() + 24.0),
                egui::Align2::CENTER_CENTER,
                &dev.rating,
                egui::FontId::proportional(9.5),
                accent,
            );

            // Левая часть: кнопка TEST ("T") + окошко индикатора утечки
            let left_x = rect.left() + w * 0.28;
            let test_btn = egui::Rect::from_center_size(
                egui::pos2(left_x, mid_y + 6.0),
                egui::vec2((w * 0.26).clamp(14.0, 24.0), 14.0),
            );
            let test_color = if dev.category == DeviceCategory::Rcd {
                egui::Color32::from_rgb(37, 99, 235)
            } else {
                egui::Color32::from_rgb(2, 132, 199)
            };
            painter.rect_filled(test_btn, 3.0_f32, test_color);
            painter.rect_stroke(
                test_btn,
                3.0_f32,
                egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(15, 23, 42)),
            );
            painter.text(
                test_btn.center(),
                egui::Align2::CENTER_CENTER,
                "T",
                egui::FontId::proportional(10.0),
                egui::Color32::WHITE,
            );

            // Маленькое окошко индикации утечки под кнопкой T
            let leak_win = egui::Rect::from_center_size(
                egui::pos2(left_x, mid_y + 19.0),
                egui::vec2(10.0, 5.0),
            );
            painter.rect_filled(leak_win, 1.0_f32, egui::Color32::from_rgb(250, 204, 21));
            painter.rect_stroke(
                leak_win,
                1.0_f32,
                egui::Stroke::new(0.6_f32, egui::Color32::from_rgb(113, 63, 18)),
            );

            // Правая часть: рычажок взвода
            let right_x = rect.left() + w * 0.72;
            let lever_w = (w * 0.34).clamp(14.0, 32.0);
            let lever_col = if dev.category == DeviceCategory::Rcd {
                egui::Color32::from_rgb(22, 101, 52)
            } else {
                egui::Color32::from_rgb(30, 41, 59)
            };
            draw_toggle_handle(
                painter,
                egui::pos2(right_x, mid_y + 11.0),
                lever_w,
                14.0,
                lever_col,
                egui::Color32::from_rgb(100, 116, 139),
                true,
            );
        }

        DeviceCategory::Relay => {
            painter.text(
                egui::pos2(rect.center().x, plastron.top() + 11.0),
                egui::Align2::CENTER_CENTER,
                &dev.designation,
                egui::FontId::proportional(11.0),
                egui::Color32::from_rgb(15, 23, 42),
            );

            let is_voltage_relay = dev.article.to_uppercase().contains("ZUBR")
                || dev.designation.to_uppercase().starts_with("KV");

            if is_voltage_relay {
                // Черный цифровой LED-экран с красными цифрами 230V
                let screen = egui::Rect::from_center_size(
                    egui::pos2(rect.center().x, mid_y + 2.0),
                    egui::vec2((w - 14.0).max(24.0), 22.0),
                );
                painter.rect_filled(screen, 2.5_f32, egui::Color32::from_rgb(15, 23, 42));
                painter.rect_stroke(
                    screen,
                    2.5_f32,
                    egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(71, 85, 105)),
                );
                painter.text(
                    screen.center(),
                    egui::Align2::CENTER_CENTER,
                    "230V",
                    egui::FontId::monospace(12.5),
                    egui::Color32::from_rgb(239, 68, 68),
                );

                // 3 кнопки настройки под экраном
                for i in [-1_i32, 0, 1] {
                    let bx = rect.center().x + i as f32 * 13.0;
                    let by = mid_y + 20.0;
                    painter.circle_filled(
                        egui::pos2(bx, by),
                        3.5_f32,
                        egui::Color32::from_rgb(100, 116, 139),
                    );
                }
            } else {
                // Контактор / импульсное реле: индикатор положения + переключатель AUTO/I/0
                painter.text(
                    egui::pos2(rect.center().x, plastron.top() + 23.0),
                    egui::Align2::CENTER_CENTER,
                    &dev.rating,
                    egui::FontId::proportional(9.5),
                    egui::Color32::from_rgb(180, 83, 9),
                );
                let flag = egui::Rect::from_center_size(
                    egui::pos2(rect.center().x, mid_y + 10.0),
                    egui::vec2((w - 16.0).clamp(14.0, 26.0), 16.0),
                );
                painter.rect_filled(flag, 2.0_f32, egui::Color32::from_rgb(254, 243, 199));
                painter.rect_stroke(
                    flag,
                    2.0_f32,
                    egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(180, 83, 9)),
                );
                painter.text(
                    flag.center(),
                    egui::Align2::CENTER_CENTER,
                    "AUTO",
                    egui::FontId::proportional(8.0),
                    egui::Color32::from_rgb(146, 64, 14),
                );
            }
        }

        DeviceCategory::Spd => {
            // УЗИП: вставные сменные картриджи с зелеными окошками исправности
            painter.text(
                egui::pos2(rect.center().x, plastron.top() + 11.0),
                egui::Align2::CENTER_CENTER,
                &dev.designation,
                egui::FontId::proportional(11.0),
                egui::Color32::from_rgb(15, 23, 42),
            );
            let step = w / module_count as f32;
            for i in 0..module_count {
                let cx = rect.left() + step * (i as f32 + 0.5);
                let cart = egui::Rect::from_center_size(
                    egui::pos2(cx, mid_y + 8.0),
                    egui::vec2((step - 6.0).max(10.0), 34.0),
                );
                painter.rect_filled(cart, 2.0_f32, egui::Color32::from_rgb(255, 247, 237));
                painter.rect_stroke(
                    cart,
                    2.0_f32,
                    egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(194, 65, 12)),
                );
                // Зеленый флажок «картридж исправен»
                let ok_box = egui::Rect::from_center_size(
                    egui::pos2(cx, cart.top() + 8.0),
                    egui::vec2((step - 12.0).clamp(6.0, 14.0), 6.0),
                );
                painter.rect_filled(ok_box, 1.0_f32, egui::Color32::from_rgb(34, 197, 94));
                painter.text(
                    egui::pos2(cx, cart.center().y + 5.0),
                    egui::Align2::CENTER_CENTER,
                    "T2",
                    egui::FontId::proportional(8.5),
                    egui::Color32::from_rgb(154, 52, 18),
                );
            }
        }

        DeviceCategory::Accessory => {
            if is_reserve {
                // Гладкая заглушка резервного модуля
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "РЕЗЕРВ",
                    egui::FontId::proportional(9.5),
                    egui::Color32::from_rgb(148, 163, 184),
                );
            } else {
                // Кросс-модуль / клеммник
                painter.text(
                    egui::pos2(rect.center().x, plastron.top() + 12.0),
                    egui::Align2::CENTER_CENTER,
                    &dev.designation,
                    egui::FontId::proportional(11.0),
                    egui::Color32::from_rgb(15, 23, 42),
                );
                let block = egui::Rect::from_center_size(
                    egui::pos2(rect.center().x, mid_y + 10.0),
                    egui::vec2((w - 14.0).max(16.0), 26.0),
                );
                painter.rect_filled(block, 2.0_f32, egui::Color32::from_rgb(219, 234, 254));
                painter.rect_stroke(
                    block,
                    2.0_f32,
                    egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(59, 130, 246)),
                );
                painter.text(
                    block.center(),
                    egui::Align2::CENTER_CENTER,
                    &dev.rating,
                    egui::FontId::proportional(9.5),
                    egui::Color32::from_rgb(30, 64, 175),
                );
            }
        }
    }

    // 5. Нижнее прозрачное окошко под бумажную бирку (как на модулях Hager)
    if !is_reserve {
        let label_box = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 3.0, plastron_bottom - 16.0),
            egui::pos2(rect.right() - 3.0, plastron_bottom - 2.0),
        );
        painter.rect_filled(label_box, 1.5_f32, egui::Color32::from_rgb(241, 245, 249));
        painter.rect_stroke(
            label_box,
            1.5_f32,
            egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(148, 163, 184)),
        );

        let caption = if !dev.room.is_empty() {
            &dev.room
        } else if !dev.load_label.is_empty() {
            &dev.load_label
        } else {
            &dev.article
        };
        painter.text(
            label_box.center(),
            egui::Align2::CENTER_CENTER,
            caption,
            egui::FontId::proportional(9.0),
            egui::Color32::from_rgb(15, 23, 42),
        );
    }

    // 6. Внешняя рамка (синяя толстая подсветка для выбранного аппарата)
    let border = if is_selected {
        egui::Stroke::new(2.5_f32, egui::Color32::from_rgb(37, 99, 235))
    } else {
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(100, 116, 139))
    };
    painter.rect_stroke(rect, 3.0_f32, border);
}

/// Реалистичная фронтальная отрисовка клеммника Hager QuickConnect (как в реальном щите Hager Volta):
/// - Верхние ~60%: цветной полиамид (PE зелёный / L коричневый / N синий) с винтами 16мм² и белыми окошками;
/// - Нижние ~40%: ребристая гребёнка пружинных слотов 4мм² (жёлтая для PE, белая для N и L).
pub fn draw_hager_quickconnect(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
    is_top_bar: bool,
) {
    let art = dev.article.to_uppercase();
    let (body_col, dark_col, teeth_bg, teeth_rib) = if art.ends_with('E') {
        (
            egui::Color32::from_rgb(56, 158, 72),   // Hager PE Green
            egui::Color32::from_rgb(28, 102, 42),
            egui::Color32::from_rgb(232, 212, 62),  // PE Yellow QuickConnect comb (как на реальном щите!)
            egui::Color32::from_rgb(186, 166, 36),
        )
    } else if art.ends_with('P') {
        (
            egui::Color32::from_rgb(148, 96, 56),   // Hager Phase Brown RAL 8014
            egui::Color32::from_rgb(98, 60, 32),
            egui::Color32::from_rgb(238, 240, 244), // White comb
            egui::Color32::from_rgb(186, 194, 204),
        )
    } else {
        (
            egui::Color32::from_rgb(24, 126, 196),  // Hager N Blue RAL 5002
            egui::Color32::from_rgb(14, 82, 134),
            egui::Color32::from_rgb(238, 240, 244), // White comb
            egui::Color32::from_rgb(186, 194, 204),
        )
    };

    let (big_holes, small_slots): (usize, usize) = if art.contains("06") {
        (1, 5)
    } else if art.contains("10") {
        (2, 8)
    } else if art.contains("14") {
        (3, 11)
    } else if art.contains("18") {
        (4, 14)
    } else if art.contains("22") {
        (5, 17)
    } else {
        (2, 8)
    };

    let h = rect.height();
    let body_h = h * 0.62;
    let (body_rect, comb_rect) = if is_top_bar {
        (
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.top() + body_h)),
            egui::Rect::from_min_max(
                egui::pos2(rect.left() + 1.5, rect.top() + body_h - 1.0),
                egui::pos2(rect.right() - 1.5, rect.bottom()),
            ),
        )
    } else {
        (
            egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - body_h), rect.max),
            egui::Rect::from_min_max(
                egui::pos2(rect.left() + 1.5, rect.top()),
                egui::pos2(rect.right() - 1.5, rect.bottom() - body_h + 1.0),
            ),
        )
    };

    // 1. Цветной корпус блока
    painter.rect_filled(body_rect, 2.0_f32, body_col);
    painter.rect_stroke(body_rect, 2.0_f32, egui::Stroke::new(0.9_f32, dark_col));

    // Лёгкий верхний рельеф / вырез клипсы (как у реальных KN)
    let notch_y = if is_top_bar { body_rect.top() + 2.5 } else { body_rect.bottom() - 2.5 };
    painter.line_segment(
        [egui::pos2(body_rect.left() + 3.0, notch_y), egui::pos2(body_rect.right() - 3.0, notch_y)],
        egui::Stroke::new(0.8_f32, dark_col),
    );

    // 2. Углублённые винты 16мм² (стальной крест) + маленькие белые контрольные окошки
    let screw_r = (body_rect.height() * 0.21).clamp(2.4, 4.4);
    let screw_y = if is_top_bar {
        body_rect.top() + body_rect.height() * 0.44
    } else {
        body_rect.bottom() - body_rect.height() * 0.44
    };
    let win_y = if is_top_bar {
        body_rect.bottom() - 4.2
    } else {
        body_rect.top() + 4.2
    };

    for i in 0..big_holes {
        let sx = body_rect.left() + body_rect.width() * ((i as f32 + 0.5) / big_holes as f32);
        // Тёмный колодец винта
        painter.circle_filled(egui::pos2(sx, screw_y), screw_r + 1.4, dark_col);
        // Стальная головка винта
        painter.circle_filled(
            egui::pos2(sx, screw_y),
            screw_r,
            egui::Color32::from_rgb(203, 213, 225),
        );
        // Крестовой шлиц
        let d = screw_r * 0.58;
        let slot_stroke = egui::Stroke::new(0.85_f32, egui::Color32::from_rgb(71, 85, 105));
        painter.line_segment([egui::pos2(sx - d, screw_y), egui::pos2(sx + d, screw_y)], slot_stroke);
        painter.line_segment([egui::pos2(sx, screw_y - d), egui::pos2(sx, screw_y + d)], slot_stroke);

        // Маленький белый прямоугольник под винтом (контрольное окно QuickConnect)
        let win_r = egui::Rect::from_center_size(egui::pos2(sx, win_y), egui::vec2(3.6, 2.4));
        painter.rect_filled(win_r, 0.4_f32, egui::Color32::from_rgb(241, 245, 249));
    }

    // Компактная подпись (XN1 / XPE1 / XL1) мелким белым текстом в углу корпуса (не перекрывая винты)
    painter.text(
        egui::pos2(
            body_rect.left() + 3.0,
            if is_top_bar { body_rect.bottom() - 4.5 } else { body_rect.top() + 4.5 },
        ),
        egui::Align2::LEFT_CENTER,
        &dev.designation,
        egui::FontId::proportional(7.5),
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 220),
    );

    // 3. Ребристая гребёнка QuickConnect 4мм² (жёлтая у PE, белая у N и L)
    painter.rect_filled(comb_rect, 1.5_f32, teeth_bg);
    painter.rect_stroke(comb_rect, 1.5_f32, egui::Stroke::new(0.8_f32, teeth_rib));

    let slot_w = comb_rect.width() / small_slots as f32;
    for i in 0..small_slots {
        let x0 = comb_rect.left() + i as f32 * slot_w;
        // Вертикальное ребро между слотами
        if i > 0 {
            painter.line_segment(
                [egui::pos2(x0, comb_rect.top() + 1.0), egui::pos2(x0, comb_rect.bottom() - 1.0)],
                egui::Stroke::new(0.8_f32, teeth_rib),
            );
        }
        // Тёмное отверстие для жилы 4мм²
        let hole_w = (slot_w - 2.2).clamp(1.2, 4.5);
        let hole_h = (comb_rect.height() * 0.46).clamp(3.0, 7.5);
        let hole_r = egui::Rect::from_center_size(
            egui::pos2(x0 + slot_w * 0.5, comb_rect.center().y),
            egui::vec2(hole_w, hole_h),
        );
        painter.rect_filled(
            hole_r,
            0.5_f32,
            egui::Color32::from_rgba_unmultiplied(71, 85, 105, 115),
        );
    }

    // 4. Рамка выделения
    if is_selected {
        painter.rect_stroke(
            rect.expand(1.5),
            2.5_f32,
            egui::Stroke::new(2.2_f32, egui::Color32::from_rgb(37, 99, 235)),
        );
    }
}

/// Реалистичная отрисовка электромеханического УЗО Takel ВДТ-63 (2P 36×82 мм / 4P 72×82 мм):
/// - Светло-серый тёплый корпус, сверху логотип TAKEL (синий квадрат с молнией + TAKEL);
/// - Слева: «ВДТ-63», рамка [4500] + [~], голубая кнопка «T / ТЕСТ» и «IEC 61008»;
/// - Справа: зелёное окошко индикации, синий номинал (40A / 63A / 25A), «IΔn 100mA» и фирменный синий рычажок TAKEL;
/// - На правой клемме маркировка «N».
fn draw_takel_vdt63(
    painter: &egui::Painter,
    rect: egui::Rect,
    dev: &PlacedDevice,
    is_selected: bool,
) {
    let w = rect.width();
    let h = rect.height();
    let poles = dev.pole_count().clamp(2, 4);
    let takel_blue = egui::Color32::from_rgb(46, 138, 206);
    let takel_blue_dark = egui::Color32::from_rgb(28, 96, 152);
    let body_col = egui::Color32::from_rgb(240, 240, 236);
    let face_col = egui::Color32::from_rgb(247, 247, 244);
    let ink = egui::Color32::from_rgb(30, 41, 59);
    let muted = egui::Color32::from_rgb(100, 116, 139);

    // 1. Внешний корпус
    painter.rect_filled(rect, 3.0_f32, body_col);

    // Верхняя и нижняя клеммные ступеньки + винты + маркировка N справа
    let term_h = h * 0.16;
    let face_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 1.5, rect.top() + term_h),
        egui::pos2(rect.right() - 1.5, rect.bottom() - term_h),
    );
    painter.rect_filled(face_rect, 2.0_f32, face_col);
    painter.rect_stroke(
        face_rect,
        2.0_f32,
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(196, 200, 206)),
    );

    let screw_r = (w / (poles as f32 * 4.2)).clamp(3.0, 5.2);
    for p in 0..poles {
        let sx = rect.left() + w * ((p as f32 + 0.5) / poles as f32);
        for &sy in &[rect.top() + term_h * 0.48, rect.bottom() - term_h * 0.48] {
            painter.circle_filled(egui::pos2(sx, sy), screw_r + 1.1, egui::Color32::from_rgb(185, 190, 196));
            painter.circle_filled(egui::pos2(sx, sy), screw_r, egui::Color32::from_rgb(218, 222, 228));
            let d = screw_r * 0.55;
            let st = egui::Stroke::new(0.85_f32, egui::Color32::from_rgb(71, 85, 105));
            painter.line_segment([egui::pos2(sx - d, sy), egui::pos2(sx + d, sy)], st);
            painter.line_segment([egui::pos2(sx, sy - d), egui::pos2(sx, sy + d)], st);
        }
        if p == poles - 1 {
            painter.text(
                egui::pos2(sx, rect.top() + term_h - 3.5),
                egui::Align2::CENTER_BOTTOM,
                "N",
                egui::FontId::proportional(7.5),
                muted,
            );
        }
    }

    // 2. Шапка: синий квадрат TAKEL + жирный текст TAKEL
    let pad_x = (w * 0.06).clamp(3.0, 6.0);
    let logo_y = face_rect.top() + 8.0;
    let logo_sq = egui::Rect::from_min_size(
        egui::pos2(face_rect.left() + pad_x, face_rect.top() + 4.0),
        egui::vec2(9.0, 9.0),
    );
    painter.rect_filled(logo_sq, 1.2_f32, takel_blue);
    painter.text(
        logo_sq.center(),
        egui::Align2::CENTER_CENTER,
        "T",
        egui::FontId::proportional(7.5),
        egui::Color32::WHITE,
    );
    painter.text(
        egui::pos2(logo_sq.right() + 3.0, logo_y),
        egui::Align2::LEFT_CENTER,
        "TAKEL",
        egui::FontId::proportional((w * 0.14).clamp(8.5, 11.5)),
        ink,
    );

    // 3. Делим лицевую панель на левую зону (маркировка + кнопка ТЕСТ) и правую (номинал + рычажок)
    let split_x = if poles >= 4 {
        face_rect.left() + face_rect.width() * 0.44
    } else {
        face_rect.center().x
    };

    // Разбираем номинал (например "40A/100mA AC" -> "40A" и "100mA")
    let mut parts = dev.rating.split('/');
    let amp_txt = parts.next().unwrap_or("40A").trim();
    let ma_txt = parts
        .next()
        .map(|s| s.split_whitespace().next().unwrap_or("30mA"))
        .unwrap_or("30mA");

    // Левая сторона: ВДТ-63, [4500] [~], кнопка T/ТЕСТ
    painter.text(
        egui::pos2(face_rect.left() + pad_x, face_rect.top() + face_rect.height() * 0.24),
        egui::Align2::LEFT_CENTER,
        "ВДТ-63",
        egui::FontId::proportional(8.0),
        ink,
    );
    painter.text(
        egui::pos2(face_rect.left() + pad_x, face_rect.top() + face_rect.height() * 0.36),
        egui::Align2::LEFT_CENTER,
        &dev.designation,
        egui::FontId::proportional(7.5),
        muted,
    );

    // Рамочка [4500] + [~]
    let box_y = face_rect.top() + face_rect.height() * 0.50;
    let b4500 = egui::Rect::from_min_size(
        egui::pos2(face_rect.left() + pad_x, box_y - 5.0),
        egui::vec2(22.0, 9.5),
    );
    painter.rect_stroke(b4500, 0.8_f32, egui::Stroke::new(0.7_f32, ink));
    painter.text(
        b4500.center(),
        egui::Align2::CENTER_CENTER,
        "4500",
        egui::FontId::proportional(6.8),
        ink,
    );
    let bac = egui::Rect::from_min_size(
        egui::pos2(b4500.right() + 2.0, box_y - 5.0),
        egui::vec2(10.0, 9.5),
    );
    painter.rect_stroke(bac, 0.8_f32, egui::Stroke::new(0.7_f32, ink));
    painter.text(
        bac.center(),
        egui::Align2::CENTER_CENTER,
        "~",
        egui::FontId::proportional(8.0),
        ink,
    );

    // Синяя кнопка «T» (ТЕСТ) внизу слева
    let test_w = (split_x - face_rect.left() - pad_x * 2.0).clamp(16.0, 26.0);
    let test_rect = egui::Rect::from_min_size(
        egui::pos2(face_rect.left() + pad_x + 2.0, face_rect.top() + face_rect.height() * 0.66),
        egui::vec2(test_w, 12.0),
    );
    painter.rect_filled(test_rect, 1.5_f32, takel_blue);
    painter.rect_stroke(test_rect, 1.5_f32, egui::Stroke::new(0.8_f32, takel_blue_dark));
    painter.text(
        test_rect.center(),
        egui::Align2::CENTER_CENTER,
        "T",
        egui::FontId::proportional(8.0),
        egui::Color32::WHITE,
    );
    painter.text(
        egui::pos2(test_rect.center().x, test_rect.bottom() + 5.5),
        egui::Align2::CENTER_CENTER,
        "ТЕСТ",
        egui::FontId::proportional(6.5),
        takel_blue_dark,
    );

    // Правая сторона: зелёный индикатор, синий номинал, IΔn и синий рычажок TAKEL
    let right_cx = (split_x + face_rect.right() - pad_x) * 0.5;
    let ind_rect = egui::Rect::from_center_size(
        egui::pos2(face_rect.right() - pad_x - 6.0, face_rect.top() + face_rect.height() * 0.20),
        egui::vec2(10.0, 3.8),
    );
    painter.rect_filled(ind_rect, 0.8_f32, egui::Color32::from_rgb(46, 148, 76));

    painter.text(
        egui::pos2(right_cx, face_rect.top() + face_rect.height() * 0.34),
        egui::Align2::CENTER_CENTER,
        amp_txt,
        egui::FontId::proportional((w * 0.16).clamp(9.5, 13.0)),
        takel_blue,
    );
    painter.text(
        egui::pos2(right_cx, face_rect.top() + face_rect.height() * 0.47),
        egui::Align2::CENTER_CENTER,
        format!("IΔn {}", ma_txt),
        egui::FontId::proportional(7.0),
        ink,
    );

    // Фирменный синий рычажок TAKEL
    let tog_w = (face_rect.right() - split_x - pad_x * 1.5).clamp(20.0, w * 0.48);
    let tog_h = (face_rect.height() * 0.25).clamp(16.0, 24.0);
    let tog_well = egui::Rect::from_center_size(
        egui::pos2(right_cx, face_rect.top() + face_rect.height() * 0.72),
        egui::vec2(tog_w, tog_h),
    );
    painter.rect_filled(tog_well, 2.0_f32, egui::Color32::from_rgb(206, 212, 220));
    let tog_bar = egui::Rect::from_min_max(
        egui::pos2(tog_well.left() + 1.5, tog_well.top() + 2.0),
        egui::pos2(tog_well.right() - 1.5, tog_well.bottom() - 2.0),
    );
    painter.rect_filled(tog_bar, 2.5_f32, takel_blue);
    painter.rect_stroke(tog_bar, 2.5_f32, egui::Stroke::new(0.9_f32, takel_blue_dark));
    // Нижний выступ рычажка
    let lip = egui::Rect::from_min_max(
        egui::pos2(tog_bar.left(), tog_bar.bottom() - 5.5),
        tog_bar.max,
    );
    painter.rect_filled(lip, 2.0_f32, egui::Color32::from_rgb(72, 162, 226));
    painter.text(
        egui::pos2(tog_bar.center().x, tog_bar.top() + (tog_bar.height() - 5.5) * 0.5),
        egui::Align2::CENTER_CENTER,
        "I",
        egui::FontId::proportional(8.0),
        egui::Color32::WHITE,
    );

    // Подпись помещения / группы на нижней кромке (если задана)
    let caption = if !dev.room.is_empty() {
        dev.room.as_str()
    } else if !dev.load_label.is_empty() {
        dev.load_label.as_str()
    } else {
        ""
    };
    if !caption.is_empty() {
        let cap_r = egui::Rect::from_center_size(
            egui::pos2(face_rect.center().x, face_rect.bottom() - 6.5),
            egui::vec2((face_rect.width() - 6.0).max(20.0), 10.5),
        );
        painter.rect_filled(cap_r, 1.5_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 220));
        painter.text(
            cap_r.center(),
            egui::Align2::CENTER_CENTER,
            caption,
            egui::FontId::proportional(7.5),
            ink,
        );
    }

    // Внешняя рамка
    let border = if is_selected {
        egui::Stroke::new(2.5_f32, egui::Color32::from_rgb(37, 99, 235))
    } else {
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(100, 116, 139))
    };
    painter.rect_stroke(rect, 3.0_f32, border);
}
