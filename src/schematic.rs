use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use eframe::egui;

use crate::models::{DeviceCategory, EnclosurePreset, PlacedDevice, Project};

/// Обрезает строку по символам (безопасно для кириллицы UTF-8).
fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut out: String = s.chars().take(max_chars).collect();
    if s.chars().count() > max_chars {
        out.push('…');
    }
    out
}

/// Структурированная модель ГОСТ-схемы щита:
/// - `incomers`: вводная цепь над главной шиной L1,L2,L3 (рубильник, АВР, реле напряжения и т.п.)
/// - `outgoing`: отходящие линии под главной шиной (выстроены в горизонтальную линейку над таблицей)
/// - `group_parents`: опциональные групповые УЗО/контакторы между главной шиной и группой отходящих автоматов
struct GostPlan {
    incomers: Vec<PlacedDevice>,
    outgoing: Vec<PlacedDevice>,
    /// (групповой аппарат, индексы его колонок в `outgoing`)
    group_buses: Vec<(PlacedDevice, Vec<usize>)>,
    /// Независимые расцепители, привязанные к конкретным автоматам (`target_breaker_id -> shunt_trip`)
    shunt_trips: HashMap<u64, PlacedDevice>,
    total_p_inst: f32,
    demand_k: f32,
    total_p_calc: f32,
    total_i_calc: f32,
    avg_cos_phi: f32,
    is_3phase: bool,
}

fn is_excluded_from_schematic(d: &PlacedDevice) -> bool {
    d.category == DeviceCategory::Accessory
        || d.article.to_uppercase().starts_with("RBD")
        || d.article.to_uppercase().contains("RESERVE")
}

fn build_gost_plan(project: &Project) -> GostPlan {
    let all_raw: Vec<PlacedDevice> = project.all_devices().into_iter().cloned().collect();
    let raw_by_id: HashMap<u64, PlacedDevice> = all_raw.iter().map(|d| (d.id, d.clone())).collect();

    // Исключаем кросс-модули РБД, клеммники и заглушки — они не являются аппаратами защиты
    let devices: Vec<PlacedDevice> = all_raw
        .into_iter()
        .filter(|d| !is_excluded_from_schematic(d))
        .collect();
    let by_id: HashMap<u64, PlacedDevice> = devices.iter().map(|d| (d.id, d.clone())).collect();

    // Если линия была привязана через РБД (например QS1 -> XT1 -> QF1), прозрачно поднимаемся к QS1
    let resolve_parent = |mut pid_opt: Option<u64>, self_id: u64| -> Option<u64> {
        let mut guard = 0;
        while let Some(pid) = pid_opt {
            guard += 1;
            if guard > 32 || pid == self_id {
                return None;
            }
            if by_id.contains_key(&pid) {
                return Some(pid);
            }
            pid_opt = raw_by_id.get(&pid).and_then(|p| p.parent_id);
        }
        None
    };

    // Привязанные независимые расцепители (MX / DA ETIMAT 10) крепятся слева от своего автомата
    let mut shunt_trips: HashMap<u64, PlacedDevice> = HashMap::new();
    let mut attached_shunt_ids: HashSet<u64> = HashSet::new();
    for d in &devices {
        if d.is_shunt_trip() {
            if let Some(target_id) = resolve_parent(d.parent_id, d.id) {
                shunt_trips.insert(target_id, d.clone());
                attached_shunt_ids.insert(d.id);
            }
        }
    }

    let mut children_map: HashMap<u64, Vec<u64>> = HashMap::new();
    let mut reserve_feeders: HashSet<u64> = HashSet::new();
    let mut roots: Vec<u64> = Vec::new();

    for d in &devices {
        if attached_shunt_ids.contains(&d.id) {
            continue;
        }
        if let Some(rid) = resolve_parent(d.reserve_parent_id, d.id) {
            reserve_feeders.insert(rid);
        }
        match resolve_parent(d.parent_id, d.id) {
            Some(pid) if !attached_shunt_ids.contains(&pid) => {
                children_map.entry(pid).or_default().push(d.id);
            }
            _ => roots.push(d.id),
        }
    }

    // 1. Выделяем вводную цепь (над главной шиной):
    //    - Любой корневой аппарат, у которого есть дети, либо АВР / рубильник / реле напряжения
    //    - Идем вниз по одиночной линейной цепочке до первого узла, который питает отходящие линии
    let mut incomer_ids: Vec<u64> = Vec::new();
    let mut incomer_set: HashSet<u64> = HashSet::new();

    for &rid in &roots {
        if let Some(d) = by_id.get(&rid) {
            let kids = children_map.get(&rid).cloned().unwrap_or_default();
            let looks_like_incomer = !kids.is_empty()
                || reserve_feeders.contains(&rid)
                || d.is_ats()
                || d.category == DeviceCategory::Switch
                || (d.category == DeviceCategory::Relay && d.article.to_uppercase().contains("ZUBR"));
            if looks_like_incomer && incomer_set.insert(rid) {
                incomer_ids.push(rid);
                // Продолжаем одиночную вводную цепочку (например QS1 -> KV1), но не затягиваем групповое УЗО в ввод
                let mut cur = rid;
                let mut guard = 0;
                while guard < 8 {
                    guard += 1;
                    let ckids = children_map.get(&cur).cloned().unwrap_or_default();
                    if ckids.len() == 1 {
                        let next_id = ckids[0];
                        if let Some(nd) = by_id.get(&next_id) {
                            let nkids = children_map.get(&next_id).cloned().unwrap_or_default();
                            let is_incomer_stage = !nkids.is_empty()
                                && (nd.is_ats()
                                    || nd.category == DeviceCategory::Switch
                                    || nd.category == DeviceCategory::Relay
                                    || (nd.category == DeviceCategory::Breaker && nkids.len() == 1));
                            if is_incomer_stage && incomer_set.insert(next_id) {
                                incomer_ids.push(next_id);
                                cur = next_id;
                                continue;
                            }
                        }
                    }
                    break;
                }
            }
        }
    }

    // 2. Все конечные аппараты (без детей и не входящие во вводную цепь) становятся колонками отходящих линий!
    //    А промежуточные узлы (например групповое УЗО QFD1), у которых есть конечные дети, станут групповыми аппаратами над их колонками.
    let mut outgoing: Vec<PlacedDevice> = Vec::new();
    let mut outgoing_idx_by_id: HashMap<u64, usize> = HashMap::new();
    let mut group_parent_ids: Vec<u64> = Vec::new();

    for d in &devices {
        if incomer_set.contains(&d.id) || attached_shunt_ids.contains(&d.id) {
            continue;
        }
        let has_kids = children_map.get(&d.id).map(|v| !v.is_empty()).unwrap_or(false);
        if has_kids {
            group_parent_ids.push(d.id);
        } else {
            let idx = outgoing.len();
            outgoing_idx_by_id.insert(d.id, idx);
            outgoing.push(d.clone());
        }
    }

    // Если в щите вообще нет отходящих линий (например, поставили только вводной автомат) — покажем его в отходящей строке, если он не ввод
    let incomers: Vec<PlacedDevice> = incomer_ids
        .iter()
        .filter_map(|id| by_id.get(id).cloned())
        .collect();

    let mut group_buses: Vec<(PlacedDevice, Vec<usize>)> = Vec::new();
    for gid in group_parent_ids {
        if let Some(gdev) = by_id.get(&gid) {
            let mut cols: Vec<usize> = Vec::new();
            if let Some(kids) = children_map.get(&gid) {
                for kid in kids {
                    if let Some(&cidx) = outgoing_idx_by_id.get(kid) {
                        cols.push(cidx);
                    }
                }
            }
            if !cols.is_empty() {
                cols.sort_unstable();
                group_buses.push((gdev.clone(), cols));
            }
        }
    }

    // 3. Суммарные расчетные показатели щита (как в рамке «ЩР1» на рабочем чертеже)
    let total_p_inst: f32 = outgoing.iter().map(|d| d.power_kw.max(0.0)).sum();
    let demand_k = if outgoing.len() <= 3 { 0.85_f32 } else { 0.75_f32 };
    let total_p_calc = total_p_inst * demand_k;
    let is_3phase = if !incomers.is_empty() {
        incomers.iter().any(|d| d.is_three_phase())
    } else {
        devices.iter().any(|d| d.is_three_phase())
            || outgoing.iter().map(|d| d.phase.as_str()).collect::<HashSet<_>>().len() > 1
    };

    let (cos_sum, cos_cnt) = outgoing
        .iter()
        .filter(|d| d.power_kw > 0.0)
        .fold((0.0_f32, 0_usize), |(s, c), d| (s + d.cos_phi.clamp(0.5, 1.0), c + 1));
    let avg_cos_phi = if cos_cnt > 0 { cos_sum / cos_cnt as f32 } else { 0.92_f32 };

    let total_i_calc = if total_p_calc <= 0.0 {
        0.0
    } else if is_3phase {
        (total_p_calc * 1000.0) / (1.73205_f32 * 400.0 * avg_cos_phi)
    } else {
        (total_p_calc * 1000.0) / (230.0 * avg_cos_phi)
    };

    GostPlan {
        incomers,
        outgoing,
        group_buses,
        shunt_trips,
        total_p_inst,
        demand_k,
        total_p_calc,
        total_i_calc,
        avg_cos_phi,
        is_3phase,
    }
}

/// Рисует строгий черный УГО по ГОСТ/ДСТУ на egui::Painter в точке (cx, cy).
fn draw_gost_symbol_egui(painter: &egui::Painter, cx: f32, cy: f32, dev: &PlacedDevice) {
    let blk = egui::Color32::from_rgb(15, 23, 42);
    let st = egui::Stroke::new(1.8_f32, blk);
    let thin = egui::Stroke::new(1.1_f32, blk);

    if dev.is_ats() {
        // АВР: два входа сверху (I, II) + один выход снизу
        painter.line_segment([egui::pos2(cx - 10.0, cy - 22.0), egui::pos2(cx - 10.0, cy - 12.0)], st);
        painter.line_segment([egui::pos2(cx + 10.0, cy - 22.0), egui::pos2(cx + 10.0, cy - 12.0)], st);
        painter.line_segment([egui::pos2(cx, cy + 12.0), egui::pos2(cx, cy + 22.0)], st);
        let r = egui::Rect::from_center_size(egui::pos2(cx, cy), egui::vec2(34.0, 24.0));
        painter.rect_filled(r, 1.5_f32, egui::Color32::WHITE);
        painter.rect_stroke(r, 1.5_f32, st);
        painter.circle_filled(egui::pos2(cx - 10.0, cy - 8.0), 2.0_f32, blk);
        painter.circle_filled(egui::pos2(cx + 10.0, cy - 8.0), 2.0_f32, blk);
        painter.circle_filled(egui::pos2(cx, cy + 8.0), 2.0_f32, blk);
        painter.line_segment([egui::pos2(cx, cy + 8.0), egui::pos2(cx - 9.0, cy - 6.0)], st);
        painter.text(
            egui::pos2(cx + 8.0, cy + 5.0),
            egui::Align2::CENTER_CENTER,
            "АВР",
            egui::FontId::proportional(7.0),
            blk,
        );
        return;
    }

    // Вертикальные выводы УГО
    painter.line_segment([egui::pos2(cx, cy - 32.0), egui::pos2(cx, cy - 10.0)], st);
    painter.line_segment([egui::pos2(cx, cy + 10.0), egui::pos2(cx, cy + 22.0)], st);

    // Косые засечки полюсности высоко над верхним контактом (с чистым зазором от крестика ×)
    let poles = dev.pole_count();
    if poles >= 2 && matches!(
        dev.category,
        DeviceCategory::Breaker | DeviceCategory::Switch | DeviceCategory::Rcd | DeviceCategory::Rcbo
    ) {
        let tick_st = egui::Stroke::new(1.15_f32, blk);
        let base_y = cy - 23.5;
        let spacing = 3.6_f32;
        let start_y = base_y - (poles as f32 - 1.0) * spacing * 0.5;
        for i in 0..poles {
            let ty = start_y + i as f32 * spacing;
            painter.line_segment(
                [egui::pos2(cx - 4.5, ty + 2.5), egui::pos2(cx + 4.5, ty - 2.5)],
                tick_st,
            );
        }
    }

    match dev.category {
        DeviceCategory::Breaker => {
            // Классический ГОСТ автомат: наклонный нож + крестик (×) + дуга расцепителя
            painter.line_segment([egui::pos2(cx, cy + 10.0), egui::pos2(cx - 9.0, cy - 10.0)], st);
            let cr = 3.5_f32;
            painter.line_segment([egui::pos2(cx - cr, cy - 10.0 - cr), egui::pos2(cx + cr, cy - 10.0 + cr)], thin);
            painter.line_segment([egui::pos2(cx - cr, cy - 10.0 + cr), egui::pos2(cx + cr, cy - 10.0 - cr)], thin);
            // Тепловой/ЭМ расцепитель (малый уголок слева)
            painter.line_segment([egui::pos2(cx - 5.0, cy), egui::pos2(cx - 11.0, cy)], thin);
            painter.line_segment([egui::pos2(cx - 11.0, cy - 4.0), egui::pos2(cx - 11.0, cy + 4.0)], thin);
        }
        DeviceCategory::Rcbo | DeviceCategory::Rcd => {
            // УЗО / Дифавтомат по ГОСТ: нож + овал диф. трансформатора внизу + пунктир
            painter.line_segment([egui::pos2(cx, cy + 10.0), egui::pos2(cx - 9.0, cy - 10.0)], st);
            if dev.category == DeviceCategory::Rcbo {
                let cr = 3.5_f32;
                painter.line_segment([egui::pos2(cx - cr, cy - 10.0 - cr), egui::pos2(cx + cr, cy - 10.0 + cr)], thin);
                painter.line_segment([egui::pos2(cx - cr, cy - 10.0 + cr), egui::pos2(cx + cr, cy - 10.0 - cr)], thin);
            } else {
                painter.circle_filled(egui::pos2(cx, cy - 10.0), 2.5_f32, egui::Color32::WHITE);
                painter.circle_stroke(egui::pos2(cx, cy - 10.0), 2.5_f32, thin);
            }
            // Овал трансформатора тока нулевой последовательности
            let oval = egui::Rect::from_center_size(egui::pos2(cx, cy + 16.0), egui::vec2(14.0, 7.0));
            painter.rect_stroke(oval, 3.5_f32, thin);
            // Прямоугольник диф. блока IΔn слева
            let bx = egui::Rect::from_center_size(egui::pos2(cx - 16.0, cy + 2.0), egui::vec2(13.0, 11.0));
            painter.rect_filled(bx, 1.0_f32, egui::Color32::WHITE);
            painter.rect_stroke(bx, 1.0_f32, thin);
            painter.text(bx.center(), egui::Align2::CENTER_CENTER, "ΔI", egui::FontId::proportional(7.5), blk);
            painter.line_segment([egui::pos2(bx.right(), cy + 2.0), egui::pos2(cx - 4.0, cy + 2.0)], thin);
        }
        DeviceCategory::Switch => {
            painter.line_segment([egui::pos2(cx, cy + 10.0), egui::pos2(cx - 9.0, cy - 10.0)], st);
            painter.circle_filled(egui::pos2(cx, cy - 10.0), 2.6_f32, egui::Color32::WHITE);
            painter.circle_stroke(egui::pos2(cx, cy - 10.0), 2.6_f32, thin);
        }
        DeviceCategory::Relay => {
            let r = egui::Rect::from_center_size(egui::pos2(cx, cy), egui::vec2(26.0, 20.0));
            painter.rect_filled(r, 1.0_f32, egui::Color32::WHITE);
            painter.rect_stroke(r, 1.0_f32, st);
            let art_up = dev.article.to_uppercase();
            let des_up = dev.designation.to_uppercase();
            let sym = if art_up.contains("ZUBR") || des_up.starts_with("KV") {
                "U<>"
            } else if art_up.starts_with("DA-") || des_up.starts_with("MX") {
                "MX"
            } else {
                "KM"
            };
            painter.text(r.center(), egui::Align2::CENTER_CENTER, sym, egui::FontId::proportional(9.5), blk);
        }
        DeviceCategory::Spd => {
            let r = egui::Rect::from_center_size(egui::pos2(cx, cy), egui::vec2(22.0, 20.0));
            painter.rect_filled(r, 1.0_f32, egui::Color32::WHITE);
            painter.rect_stroke(r, 1.0_f32, st);
            painter.text(r.center(), egui::Align2::CENTER_CENTER, "FV", egui::FontId::proportional(9.0), blk);
        }
        DeviceCategory::Accessory => {
            painter.line_segment([egui::pos2(cx - 14.0, cy), egui::pos2(cx + 14.0, cy)], egui::Stroke::new(3.0_f32, blk));
            painter.circle_filled(egui::pos2(cx, cy), 3.0_f32, blk);
        }
    }
}


/// Рисует независимый расцепитель [L | MX | N] слева от автомата:
/// - верхний вывод на фазную шину L;
/// - горизонтальная пунктирная механическая связь к подвижному контакту автомата;
/// - нижний вывод N через контакт пожарной сигнализации KF1 (ППКП) возвращается на шину N.
fn draw_attached_shunt_egui(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    breaker_cx: f32,
    breaker_cy: f32,
    bus_l_y: f32,
    bus_n_y: f32,
    shunt: &PlacedDevice,
    selected_device_id: &mut Option<u64>,
) {
    let blk = egui::Color32::from_rgb(15, 23, 42);
    let blue = egui::Color32::from_rgb(37, 99, 235);
    let thin = egui::Stroke::new(1.1_f32, blk);
    let n_st = egui::Stroke::new(1.1_f32, blue);

    let sx = breaker_cx - 36.0;
    let sy = breaker_cy;
    let ret_x = sx - 28.0;

    // 1. Верхний вывод L от катушки вверх на фазную шину L
    painter.line_segment([egui::pos2(sx, bus_l_y), egui::pos2(sx, sy - 15.0)], thin);
    painter.circle_filled(egui::pos2(sx, bus_l_y), 2.5_f32, blk);

    // 2. Трехсекционный блок катушки [ L | MX1 | N ] (как KS** на чертеже ЕТР)
    let coil_r = egui::Rect::from_center_size(egui::pos2(sx, sy), egui::vec2(22.0, 30.0));
    let resp = ui.interact(coil_r.expand(4.0), egui::Id::new(("gost_mx", shunt.id)), egui::Sense::click());
    if resp.clicked() {
        *selected_device_id = Some(shunt.id);
    }
    let fill = if *selected_device_id == Some(shunt.id) {
        egui::Color32::from_rgb(219, 234, 254)
    } else {
        egui::Color32::WHITE
    };
    painter.rect_filled(coil_r, 1.0_f32, fill);
    painter.rect_stroke(coil_r, 1.0_f32, thin);
    painter.line_segment([egui::pos2(coil_r.left(), sy - 5.0), egui::pos2(coil_r.right(), sy - 5.0)], thin);
    painter.line_segment([egui::pos2(coil_r.left(), sy + 5.0), egui::pos2(coil_r.right(), sy + 5.0)], thin);

    painter.text(egui::pos2(sx, sy - 10.0), egui::Align2::CENTER_CENTER, "L", egui::FontId::proportional(7.5), blk);
    painter.text(egui::pos2(sx, sy), egui::Align2::CENTER_CENTER, &shunt.designation, egui::FontId::proportional(7.5), blk);
    painter.text(egui::pos2(sx, sy + 10.0), egui::Align2::CENTER_CENTER, "N", egui::FontId::proportional(7.5), blk);

    // 3. Горизонтальная пунктирная механическая связь от катушки к подвижному ножу автомата
    let mut dx = coil_r.right() + 2.0;
    let end_x = breaker_cx - 6.0;
    while dx < end_x {
        let x2 = (dx + 3.5).min(end_x);
        painter.line_segment([egui::pos2(dx, sy), egui::pos2(x2, sy)], thin);
        dx += 6.0;
    }

    // 4. Цепь срабатывания от ППКП (контакт пожарной сигнализации KF1) с возвратом на шину N
    let kf_y = sy + 36.0;
    // Линия от N катушки вниз к контакту KF1
    painter.line_segment([egui::pos2(sx, coil_r.bottom()), egui::pos2(sx, kf_y)], thin);
    // Нормально открытый контакт KF1 (замыкается при пожаре)
    let k_mid = (ret_x + sx) * 0.5;
    painter.line_segment([egui::pos2(sx, kf_y), egui::pos2(k_mid + 6.0, kf_y)], thin);
    painter.line_segment([egui::pos2(k_mid - 6.0, kf_y), egui::pos2(k_mid + 5.0, kf_y - 6.0)], thin);
    painter.line_segment([egui::pos2(k_mid - 6.0, kf_y), egui::pos2(ret_x, kf_y)], n_st);
    // Возврат от контакта KF1 вверх на синюю шину N
    painter.line_segment([egui::pos2(ret_x, kf_y), egui::pos2(ret_x, bus_n_y)], n_st);
    painter.circle_filled(egui::pos2(ret_x, bus_n_y), 2.5_f32, blue);

    // Пунктирная рамка блока ППКП + подпись (с чистым зазором от подшины)
    let kf_box = egui::Rect::from_center_size(egui::pos2(k_mid, kf_y - 2.0), egui::vec2(24.0, 14.0));
    draw_dashed_rect_egui(painter, kf_box, egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(100, 116, 139)));
    painter.text(
        egui::pos2(k_mid, kf_y + 13.0),
        egui::Align2::CENTER_CENTER,
        "ППКП (пожежа)",
        egui::FontId::proportional(7.5),
        egui::Color32::from_rgb(185, 28, 28),
    );
}

/// Рисует пунктирный прямоугольник (граница щита по ГОСТ).
fn draw_dashed_rect_egui(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    let dash = 8.0_f32;
    let gap = 5.0_f32;
    // Top & bottom
    let mut x = rect.left();
    while x < rect.right() {
        let x2 = (x + dash).min(rect.right());
        painter.line_segment([egui::pos2(x, rect.top()), egui::pos2(x2, rect.top())], stroke);
        painter.line_segment([egui::pos2(x, rect.bottom()), egui::pos2(x2, rect.bottom())], stroke);
        x += dash + gap;
    }
    // Left & right
    let mut y = rect.top();
    while y < rect.bottom() {
        let y2 = (y + dash).min(rect.bottom());
        painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.left(), y2)], stroke);
        painter.line_segment([egui::pos2(rect.right(), y), egui::pos2(rect.right(), y2)], stroke);
        y += dash + gap;
    }
}

/// Интерактивная однолинейная схема в стандарте ГОСТ / ДСТУ (как рабочий чертеж).
pub fn draw_schematic_view(
    ui: &mut egui::Ui,
    project: &Project,
    enclosure: &EnclosurePreset,
    selected_device_id: &mut Option<u64>,
) {
    let plan = build_gost_plan(project);
    if plan.incomers.is_empty() && plan.outgoing.is_empty() {
        ui.label("У щиті поки немає апаратів. Перейди на вкладку «Компонування щита» та додай апарати.");
        return;
    }

    let left_col_w = 134.0_f32;
    let col_w = 118.0_f32;
    let num_cols = plan.outgoing.len().max(4);
    let right_pad = 36.0_f32;
    let top_pad = 42.0_f32;

    let has_group_shunt = plan.group_buses.iter().any(|(g, _)| plan.shunt_trips.contains_key(&g.id));
    let has_out_shunt = plan.outgoing.iter().any(|d| plan.shunt_trips.contains_key(&d.id));

    // Вертикальные зоны чертежа (сверху вниз, как на рабочем листе ЕТР)
    let incomer_zone_h = (plan.incomers.len().max(1) as f32 * 68.0 + 72.0).max(148.0);
    let bus_y_rel = top_pad + incomer_zone_h + 12.0;
    let group_zone_h = if plan.group_buses.is_empty() {
        0.0_f32
    } else if has_group_shunt {
        148.0_f32
    } else {
        116.0_f32
    };
    let breaker_y_rel = bus_y_rel + 46.0 + group_zone_h + 36.0;
    let cable_zone_top = breaker_y_rel + if has_out_shunt { 68.0_f32 } else { 42.0_f32 };
    let cable_zone_h = 92.0_f32;
    let table_top = cable_zone_top + cable_zone_h;

    let row_heights = [52.0_f32, 24.0, 24.0, 24.0, 24.0, 24.0];
    let table_h: f32 = row_heights.iter().sum();

    let total_w = (left_col_w + num_cols as f32 * col_w + right_pad + 20.0).max(860.0);
    let total_h = table_top + table_h + 32.0;

    egui::ScrollArea::both()
        .id_salt("gost_schematic_scroll")
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
        let (canvas_rect, _) = ui.allocate_exact_size(
            egui::vec2(total_w, total_h),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(canvas_rect);
        let ox = canvas_rect.left() + 12.0;
        let oy = canvas_rect.top();

        let blk = egui::Color32::from_rgb(15, 23, 42);
        let gray = egui::Color32::from_rgb(100, 116, 139);
        let grid_st = egui::Stroke::new(1.0_f32, blk);
        let thin_st = egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(71, 85, 105));
        let wire_st = egui::Stroke::new(1.8_f32, blk);

        // Белый чертежный лист
        painter.rect_filled(canvas_rect, 2.0_f32, egui::Color32::WHITE);
        painter.rect_stroke(canvas_rect, 2.0_f32, egui::Stroke::new(1.2_f32, blk));

        // Заголовок листа сверху по центру
        painter.text(
            egui::pos2(canvas_rect.center().x, oy + 20.0),
            egui::Align2::CENTER_CENTER,
            format!("{}. Схема електрична однолінійна", project.title),
            egui::FontId::proportional(14.5),
            blk,
        );

        let grid_left = ox;
        let bus_left = ox + left_col_w;
        let grid_right = bus_left + num_cols as f32 * col_w;

        // ---------------------------------------------------------------
        // 1. ЛЕВЫЙ БОКОВИК (заголовки строк схемы)
        // ---------------------------------------------------------------
        let side_top = oy + top_pad;
        let side_box = egui::Rect::from_min_max(
            egui::pos2(grid_left, side_top),
            egui::pos2(bus_left, oy + cable_zone_top),
        );
        painter.rect_stroke(side_box, 0.0_f32, grid_st);

        // Разделители боковика
        let sep_incomer = oy + bus_y_rel - 22.0;
        painter.line_segment([egui::pos2(grid_left, sep_incomer), egui::pos2(bus_left, sep_incomer)], thin_st);
        painter.line_segment([egui::pos2(grid_left, oy + cable_zone_top), egui::pos2(grid_right, oy + cable_zone_top)], grid_st);

        painter.text(
            egui::pos2(grid_left + 8.0, side_top + 14.0),
            egui::Align2::LEFT_TOP,
            "Джерело живлення\nта ввідний апарат\n(тип, полюси, ном.)",
            egui::FontId::proportional(10.0),
            blk,
        );
        painter.text(
            egui::pos2(grid_left + 8.0, oy + breaker_y_rel - 18.0),
            egui::Align2::LEFT_TOP,
            "Апарати захисту\nМаркування, тип,\nномінал, А",
            egui::FontId::proportional(10.0),
            blk,
        );

        // Зона кабелей в боковике
        let cable_side = egui::Rect::from_min_max(
            egui::pos2(grid_left, oy + cable_zone_top),
            egui::pos2(bus_left, oy + table_top),
        );
        painter.rect_stroke(cable_side, 0.0_f32, grid_st);
        painter.text(
            egui::pos2(grid_left + 8.0, oy + cable_zone_top + 14.0),
            egui::Align2::LEFT_TOP,
            "Марка, переріз\nкабелю, довжина (м)",
            egui::FontId::proportional(10.0),
            blk,
        );

        // ---------------------------------------------------------------
        // 2. ПУНКТИРНАЯ РАМКА ЩИТА + СВОДНАЯ КАРТОЧКА РАСЧЕТНЫХ ДАННЫХ
        // ---------------------------------------------------------------
        let panel_box = egui::Rect::from_min_max(
            egui::pos2(bus_left + 10.0, oy + top_pad + 12.0),
            egui::pos2(grid_right - 8.0, oy + cable_zone_top - 4.0),
        );
        draw_dashed_rect_egui(&painter, panel_box, egui::Stroke::new(1.0_f32, gray));

        // Сводка по щиту справа от вводного автомата (без перекрытия подписи QF1)
        let sum_w = 212.0_f32;
        let sum_x = (grid_right - sum_w - 20.0).max(bus_left + 236.0);
        let sum_y = oy + top_pad + 24.0;
        let sum_rect = egui::Rect::from_min_size(egui::pos2(sum_x, sum_y), egui::vec2(sum_w, 94.0));
        painter.rect_filled(sum_rect, 2.0_f32, egui::Color32::from_rgb(248, 250, 252));
        painter.rect_stroke(sum_rect, 2.0_f32, thin_st);
        painter.text(
            egui::pos2(sum_rect.center().x, sum_y + 13.0),
            egui::Align2::CENTER_CENTER,
            truncate_chars(&enclosure.name, 30),
            egui::FontId::proportional(9.5),
            blk,
        );
        let sum_lines = [
            format!("Pвст = {:.2} кВт", plan.total_p_inst),
            format!("Кп   = {:.2}", plan.demand_k),
            format!("Pрозр = {:.2} кВт", plan.total_p_calc),
            format!("Iрозр = {:.1} А", plan.total_i_calc),
            format!("cos φ = {:.2}", plan.avg_cos_phi),
        ];
        for (i, line) in sum_lines.iter().enumerate() {
            painter.text(
                egui::pos2(sum_rect.left() + 10.0, sum_y + 27.0 + i as f32 * 13.0),
                egui::Align2::LEFT_CENTER,
                line,
                egui::FontId::monospace(9.5),
                blk,
            );
        }

        // ---------------------------------------------------------------
        // 3. ГЛАВНАЯ ШИНА L1, L2, L3 / N / PE
        // ---------------------------------------------------------------
        let bus_y = oy + bus_y_rel;
        let bus_n_y = bus_y + 10.0;
        let bus_pe_y = bus_y + 18.0;

        // Толстая силовая шина L
        painter.line_segment(
            [egui::pos2(bus_left + 18.0, bus_y), egui::pos2(grid_right - 12.0, bus_y)],
            egui::Stroke::new(3.0_f32, blk),
        );
        // Шина N (синяя тонкая) и PE (зеленая) — подписи аккуратно внутри пунктирной рамки
        painter.line_segment(
            [egui::pos2(bus_left + 34.0, bus_n_y), egui::pos2(grid_right - 12.0, bus_n_y)],
            egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(37, 99, 235)),
        );
        painter.line_segment(
            [egui::pos2(bus_left + 34.0, bus_pe_y), egui::pos2(grid_right - 12.0, bus_pe_y)],
            egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(22, 163, 74)),
        );

        let bus_lbl = if plan.is_3phase { "L1,L2,L3   ~400/230 В" } else { "L   ~230 В" };
        painter.text(
            egui::pos2(bus_left + 18.0, bus_y - 9.0),
            egui::Align2::LEFT_CENTER,
            bus_lbl,
            egui::FontId::proportional(9.5),
            blk,
        );
        painter.text(
            egui::pos2(bus_left + 18.0, bus_n_y),
            egui::Align2::LEFT_CENTER,
            "N",
            egui::FontId::proportional(8.0),
            egui::Color32::from_rgb(37, 99, 235),
        );
        painter.text(
            egui::pos2(bus_left + 18.0, bus_pe_y),
            egui::Align2::LEFT_CENTER,
            "PE",
            egui::FontId::proportional(8.0),
            egui::Color32::from_rgb(22, 163, 74),
        );

        // ---------------------------------------------------------------
        // 4. ВВОДНАЯ ЦЕПЬ НАД ШИНОЙ (QS1 / АВР / KV1)
        // ---------------------------------------------------------------
        let inc_x = bus_left + 72.0;
        if plan.incomers.is_empty() {
            // Прямой ввод на шину сверху
            painter.line_segment([egui::pos2(inc_x, oy + top_pad + 4.0), egui::pos2(inc_x, bus_y)], wire_st);
            painter.circle_filled(egui::pos2(inc_x, bus_y), 3.2_f32, blk);
            painter.text(
                egui::pos2(inc_x + 8.0, oy + top_pad + 12.0),
                egui::Align2::LEFT_CENTER,
                "Ввід ~230/400В",
                egui::FontId::proportional(10.0),
                blk,
            );
        } else {
            let n_inc = plan.incomers.len();
            let step_y = (incomer_zone_h - 60.0) / n_inc as f32;
            let mut prev_y = oy + top_pad + 2.0;

            for (idx, dev) in plan.incomers.iter().enumerate() {
                let cy = oy + top_pad + 58.0 + idx as f32 * step_y;
                if idx == 0 && dev.is_ats() {
                    // Два ввода сверху для АВР
                    painter.line_segment([egui::pos2(inc_x - 10.0, oy + top_pad + 2.0), egui::pos2(inc_x - 10.0, cy - 22.0)], wire_st);
                    painter.line_segment(
                        [egui::pos2(inc_x + 10.0, oy + top_pad + 2.0), egui::pos2(inc_x + 10.0, cy - 22.0)],
                        egui::Stroke::new(1.8_f32, egui::Color32::from_rgb(217, 119, 6)),
                    );
                    painter.text(egui::pos2(inc_x - 14.0, oy + top_pad + 6.0), egui::Align2::RIGHT_CENTER, "Мережа (I)", egui::FontId::proportional(8.5), blk);
                    painter.text(egui::pos2(inc_x + 14.0, oy + top_pad + 6.0), egui::Align2::LEFT_CENTER, "Ген. (II)", egui::FontId::proportional(8.5), egui::Color32::from_rgb(217, 119, 6));
                } else {
                    painter.line_segment([egui::pos2(inc_x, prev_y), egui::pos2(inc_x, cy - 32.0)], wire_st);
                }

                let hit = egui::Rect::from_center_size(egui::pos2(inc_x, cy), egui::vec2(110.0, 54.0));
                if ui.interact(hit, egui::Id::new(("gost_inc", dev.id)), egui::Sense::click()).clicked() {
                    *selected_device_id = Some(dev.id);
                }
                if *selected_device_id == Some(dev.id) {
                    painter.rect_filled(hit, 4.0_f32, egui::Color32::from_rgba_unmultiplied(219, 234, 254, 150));
                    painter.rect_stroke(hit, 4.0_f32, egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(37, 99, 235)));
                }

                draw_gost_symbol_egui(&painter, inc_x, cy, dev);
                if let Some(shunt) = plan.shunt_trips.get(&dev.id) {
                    draw_attached_shunt_egui(ui, &painter, inc_x, cy, oy + top_pad + 18.0, bus_n_y, shunt, selected_device_id);
                }
                painter.text(egui::pos2(inc_x + 20.0, cy - 13.0), egui::Align2::LEFT_CENTER, &dev.designation, egui::FontId::proportional(10.5), blk);
                painter.text(egui::pos2(inc_x + 20.0, cy - 1.0), egui::Align2::LEFT_CENTER, truncate_chars(&dev.article, 18), egui::FontId::proportional(8.8), gray);
                painter.text(egui::pos2(inc_x + 20.0, cy + 11.0), egui::Align2::LEFT_CENTER, format!("{}  {}", dev.rating, dev.poles), egui::FontId::proportional(8.5), gray);

                prev_y = cy + 22.0;
            }
            painter.line_segment([egui::pos2(inc_x, prev_y), egui::pos2(inc_x, bus_y)], wire_st);
            painter.circle_filled(egui::pos2(inc_x, bus_y), 3.5_f32, blk);
        }

        // ---------------------------------------------------------------
        // 5. ГРУППОВЫЕ УЗО / КОНТАКТОРЫ (если есть промежуточный уровень)
        // ---------------------------------------------------------------
        let mut col_feed_y: HashMap<usize, f32> = HashMap::new();
        let group_y = bus_y + 66.0;
        let sub_bus_y = group_y + if has_group_shunt { 76.0_f32 } else { 48.0_f32 };

        for (gdev, cols) in &plan.group_buses {
            let first_x = bus_left + cols[0] as f32 * col_w + col_w * 0.5;
            let last_x = bus_left + *cols.last().unwrap() as f32 * col_w + col_w * 0.5;
            let gx = (first_x + last_x) * 0.5;

            // От главной шины к групповому аппарату
            painter.line_segment([egui::pos2(gx, bus_y), egui::pos2(gx, group_y - 22.0)], wire_st);
            painter.circle_filled(egui::pos2(gx, bus_y), 3.0_f32, blk);

            let hit = egui::Rect::from_center_size(egui::pos2(gx, group_y), egui::vec2(104.0, 46.0));
            if ui.interact(hit, egui::Id::new(("gost_grp", gdev.id)), egui::Sense::click()).clicked() {
                *selected_device_id = Some(gdev.id);
            }
            if *selected_device_id == Some(gdev.id) {
                painter.rect_filled(hit, 4.0_f32, egui::Color32::from_rgba_unmultiplied(219, 234, 254, 150));
                painter.rect_stroke(hit, 4.0_f32, egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(37, 99, 235)));
            }

            draw_gost_symbol_egui(&painter, gx, group_y, gdev);
            if let Some(shunt) = plan.shunt_trips.get(&gdev.id) {
                draw_attached_shunt_egui(ui, &painter, gx, group_y, bus_y, bus_n_y, shunt, selected_device_id);
            }
            painter.text(egui::pos2(gx + 16.0, group_y - 7.0), egui::Align2::LEFT_CENTER, &gdev.designation, egui::FontId::proportional(10.0), blk);
            painter.text(egui::pos2(gx + 16.0, group_y + 5.0), egui::Align2::LEFT_CENTER, &gdev.rating, egui::FontId::proportional(8.5), gray);

            // Подшина группы
            painter.line_segment([egui::pos2(gx, group_y + 22.0), egui::pos2(gx, sub_bus_y)], wire_st);
            painter.line_segment([egui::pos2(first_x, sub_bus_y), egui::pos2(last_x, sub_bus_y)], egui::Stroke::new(2.2_f32, blk));
            for &cidx in cols {
                col_feed_y.insert(cidx, sub_bus_y);
            }
        }

        // ---------------------------------------------------------------
        // 6. ОТХОДЯЩИЕ АППАРАТЫ ЗАЩИТЫ, КАБЕЛИ И НИЖНЯЯ ТАБЛИЦА ГОСТ
        // ---------------------------------------------------------------
        let brk_y = oy + breaker_y_rel;
        for (cidx, dev) in plan.outgoing.iter().enumerate() {
            let col_x0 = bus_left + cidx as f32 * col_w;
            let cx = col_x0 + col_w * 0.5;
            let feed_y = col_feed_y.get(&cidx).copied().unwrap_or(bus_y);

            // Линия от шины (или подшины) к автомату
            painter.line_segment([egui::pos2(cx, feed_y), egui::pos2(cx, brk_y - 22.0)], wire_st);
            painter.circle_filled(egui::pos2(cx, feed_y), 2.8_f32, blk);

            // Интерактивная область клика по аппарату
            let hit = egui::Rect::from_center_size(egui::pos2(cx, brk_y), egui::vec2(col_w - 6.0, 62.0));
            if ui.interact(hit, egui::Id::new(("gost_out", dev.id)), egui::Sense::click()).clicked() {
                *selected_device_id = Some(dev.id);
            }
            if *selected_device_id == Some(dev.id) {
                painter.rect_filled(hit, 4.0_f32, egui::Color32::from_rgba_unmultiplied(219, 234, 254, 150));
                painter.rect_stroke(hit, 4.0_f32, egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(37, 99, 235)));
            }

            draw_gost_symbol_egui(&painter, cx, brk_y, dev);
            if let Some(shunt) = plan.shunt_trips.get(&dev.id) {
                draw_attached_shunt_egui(ui, &painter, cx, brk_y, bus_y, bus_n_y, shunt, selected_device_id);
            }

            // Подписи справа от УГО (обозначение, артикул, номинал)
            painter.text(egui::pos2(cx + 12.0, brk_y - 16.0), egui::Align2::LEFT_CENTER, &dev.designation, egui::FontId::proportional(10.0), blk);
            painter.text(egui::pos2(cx + 12.0, brk_y - 3.0), egui::Align2::LEFT_CENTER, truncate_chars(&dev.rating, 11), egui::FontId::proportional(8.8), blk);
            painter.text(egui::pos2(cx + 12.0, brk_y + 10.0), egui::Align2::LEFT_CENTER, truncate_chars(&dev.article, 11), egui::FontId::proportional(8.0), gray);

            // Вертикальная отходящая линия через зону кабелей до таблицы
            painter.line_segment([egui::pos2(cx, brk_y + 22.0), egui::pos2(cx, oy + table_top)], wire_st);
            // Стрелка входа в таблицу
            painter.line_segment([egui::pos2(cx, oy + table_top), egui::pos2(cx - 3.5, oy + table_top - 7.0)], wire_st);
            painter.line_segment([egui::pos2(cx, oy + table_top), egui::pos2(cx + 3.5, oy + table_top - 7.0)], wire_st);

            // Подпись кабеля и длины в кабельной зоне
            let cable_txt = if dev.cable.is_empty() { "ВВГнг 3x2.5" } else { dev.cable.as_str() };
            painter.text(
                egui::pos2(cx + 5.0, oy + cable_zone_top + 28.0),
                egui::Align2::LEFT_CENTER,
                truncate_chars(cable_txt, 14),
                egui::FontId::proportional(8.5),
                blk,
            );
            if dev.cable_len_m > 0.0 {
                painter.text(
                    egui::pos2(cx + 5.0, oy + cable_zone_top + 44.0),
                    egui::Align2::LEFT_CENTER,
                    format!("L = {:.0} м", dev.cable_len_m),
                    egui::FontId::proportional(8.5),
                    gray,
                );
            }
            painter.text(
                egui::pos2(cx + 5.0, oy + cable_zone_top + 60.0),
                egui::Align2::LEFT_CENTER,
                &dev.poles,
                egui::FontId::proportional(8.0),
                gray,
            );
        }

        // ---------------------------------------------------------------
        // 7. НИЖНЯЯ ТАБЛИЦА ПОТРЕБИТЕЛЕЙ ПО ГОСТ (6 строк)
        // ---------------------------------------------------------------
        let row_labels = [
            "Споживач / приміщення",
            "№ групи (маркування)",
            "Pвст, кВт",
            "Iрозр, А",
            "cos φ",
            "Фаза",
        ];

        let mut cur_y = oy + table_top;
        for (r_idx, &rh) in row_heights.iter().enumerate() {
            let row_rect = egui::Rect::from_min_max(
                egui::pos2(grid_left, cur_y),
                egui::pos2(grid_right, cur_y + rh),
            );
            painter.rect_stroke(row_rect, 0.0_f32, grid_st);
            painter.line_segment([egui::pos2(bus_left, cur_y), egui::pos2(bus_left, cur_y + rh)], grid_st);

            painter.text(
                egui::pos2(grid_left + 8.0, cur_y + rh * 0.5),
                egui::Align2::LEFT_CENTER,
                row_labels[r_idx],
                egui::FontId::proportional(9.8),
                blk,
            );

            for (cidx, dev) in plan.outgoing.iter().enumerate() {
                let x0 = bus_left + cidx as f32 * col_w;
                let cx = x0 + col_w * 0.5;
                if cidx > 0 {
                    painter.line_segment([egui::pos2(x0, cur_y), egui::pos2(x0, cur_y + rh)], grid_st);
                }

                let cell_val = match r_idx {
                    0 => build_consumer_cell_lines(dev, 16)
                        .into_iter()
                        .map(|(s, _)| s)
                        .collect::<Vec<_>>()
                        .join("\n"),
                    1 => {
                        if dev.group_no.is_empty() {
                            format!("гр.{}", cidx + 1)
                        } else {
                            dev.group_no.clone()
                        }
                    }
                    2 => format!("{:.2}", dev.power_kw),
                    3 => format!("{:.2}", dev.calc_current_a()),
                    4 => format!("{:.2}", dev.cos_phi),
                    _ => dev.phase.clone(),
                };

                painter.text(
                    egui::pos2(cx, cur_y + rh * 0.5),
                    egui::Align2::CENTER_CENTER,
                    cell_val,
                    egui::FontId::proportional(if r_idx == 0 { 8.5 } else { 9.5 }),
                    blk,
                );
            }

            // Закрываем пустые колонки, если аппаратов < 3
            for cidx in plan.outgoing.len()..num_cols {
                let x0 = bus_left + cidx as f32 * col_w;
                if cidx > 0 {
                    painter.line_segment([egui::pos2(x0, cur_y), egui::pos2(x0, cur_y + rh)], grid_st);
                }
            }

            cur_y += rh;
        }
    });
}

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
    if !current.is_empty() && lines.len() < max_lines {
        lines.push(current);
    }
    lines
}

/// Разбивает название помещения и потребителя на несколько строк для ячейки таблицы ГОСТ.
/// Возвращает пары (текст_строки, жирный_ли_шрифт).
fn build_consumer_cell_lines(dev: &PlacedDevice, max_chars: usize) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    match (dev.room.trim().is_empty(), dev.load_label.trim().is_empty()) {
        (false, false) => {
            for line in wrap_text_lines(&dev.room, max_chars, 2) {
                out.push((line, true));
            }
            for line in wrap_text_lines(&dev.load_label, max_chars, 2) {
                out.push((line, false));
            }
        }
        (false, true) => {
            for line in wrap_text_lines(&dev.room, max_chars, 4) {
                out.push((line, false));
            }
        }
        (true, false) => {
            for line in wrap_text_lines(&dev.load_label, max_chars, 4) {
                out.push((line, false));
            }
        }
        (true, true) => {
            for line in wrap_text_lines(&dev.name, max_chars, 4) {
                out.push((line, false));
            }
        }
    }
    out
}

fn escape_xml(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn svg_gost_symbol(cx: f32, cy: f32, dev: &PlacedDevice) -> String {
    let mut s = String::new();
    if dev.is_ats() {
        s.push_str(&format!(
            r##"  <line x1="{x1:.1}" y1="{t1:.1}" x2="{x1:.1}" y2="{t2:.1}" stroke="#0f172a" stroke-width="1.8" />
  <line x1="{x2:.1}" y1="{t1:.1}" x2="{x2:.1}" y2="{t2:.1}" stroke="#d97706" stroke-width="1.8" />
  <line x1="{cx:.1}" y1="{b1:.1}" x2="{cx:.1}" y2="{b2:.1}" stroke="#0f172a" stroke-width="1.8" />
  <rect x="{rx:.1}" y="{ry:.1}" width="34" height="24" rx="1.5" fill="#ffffff" stroke="#0f172a" stroke-width="1.6" />
  <circle cx="{x1:.1}" cy="{yt:.1}" r="2" fill="#0f172a" />
  <circle cx="{x2:.1}" cy="{yt:.1}" r="2" fill="#0f172a" />
  <circle cx="{cx:.1}" cy="{yb:.1}" r="2" fill="#0f172a" />
  <line x1="{cx:.1}" y1="{yb:.1}" x2="{bx:.1}" y2="{by:.1}" stroke="#0f172a" stroke-width="1.8" />
  <text x="{ax:.1}" y="{ay:.1}" text-anchor="middle" font-family="sans-serif" font-size="7" fill="#0f172a">АВР</text>
"##,
            x1 = cx - 10.0, x2 = cx + 10.0, cx = cx,
            t1 = cy - 22.0, t2 = cy - 12.0, b1 = cy + 12.0, b2 = cy + 22.0,
            rx = cx - 17.0, ry = cy - 12.0, yt = cy - 8.0, yb = cy + 8.0,
            bx = cx - 9.0, by = cy - 6.0, ax = cx + 8.0, ay = cy + 7.0,
        ));
        return s;
    }

    s.push_str(&format!(
        r##"  <line x1="{cx:.1}" y1="{t1:.1}" x2="{cx:.1}" y2="{t2:.1}" stroke="#0f172a" stroke-width="1.8" />
  <line x1="{cx:.1}" y1="{b1:.1}" x2="{cx:.1}" y2="{b2:.1}" stroke="#0f172a" stroke-width="1.8" />
"##,
        cx = cx, t1 = cy - 32.0, t2 = cy - 10.0, b1 = cy + 10.0, b2 = cy + 22.0
    ));

    // Косые засечки полюсности высоко над верхним контактом (с чистым зазором от ×)
    let poles = dev.pole_count();
    if poles >= 2 && matches!(
        dev.category,
        DeviceCategory::Breaker | DeviceCategory::Switch | DeviceCategory::Rcd | DeviceCategory::Rcbo
    ) {
        let base_y = cy - 23.5;
        let spacing = 3.6_f32;
        let start_y = base_y - (poles as f32 - 1.0) * spacing * 0.5;
        for i in 0..poles {
            let ty = start_y + i as f32 * spacing;
            s.push_str(&format!(
                r##"  <line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="#0f172a" stroke-width="1.15" />
"##,
                x1 = cx - 4.5, y1 = ty + 2.5, x2 = cx + 4.5, y2 = ty - 2.5,
            ));
        }
    }

    match dev.category {
        DeviceCategory::Breaker => {
            s.push_str(&format!(
                r##"  <line x1="{cx:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="#0f172a" stroke-width="1.8" />
  <line x1="{kx1:.1}" y1="{ky1:.1}" x2="{kx2:.1}" y2="{ky2:.1}" stroke="#0f172a" stroke-width="1.1" />
  <line x1="{kx1:.1}" y1="{ky2:.1}" x2="{kx2:.1}" y2="{ky1:.1}" stroke="#0f172a" stroke-width="1.1" />
  <line x1="{tx1:.1}" y1="{cy:.1}" x2="{tx2:.1}" y2="{cy:.1}" stroke="#0f172a" stroke-width="1" />
  <line x1="{tx2:.1}" y1="{ty1:.1}" x2="{tx2:.1}" y2="{ty2:.1}" stroke="#0f172a" stroke-width="1" />
"##,
                cx = cx, cy = cy, y1 = cy + 10.0, x2 = cx - 9.0, y2 = cy - 10.0,
                kx1 = cx - 3.5, kx2 = cx + 3.5, ky1 = cy - 13.5, ky2 = cy - 6.5,
                tx1 = cx - 5.0, tx2 = cx - 11.0, ty1 = cy - 4.0, ty2 = cy + 4.0,
            ));
        }
        DeviceCategory::Rcbo | DeviceCategory::Rcd => {
            s.push_str(&format!(
                r##"  <line x1="{cx:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="#0f172a" stroke-width="1.8" />
  <ellipse cx="{cx:.1}" cy="{oy:.1}" rx="7" ry="3.5" fill="none" stroke="#0f172a" stroke-width="1.1" />
  <rect x="{bx:.1}" y="{by:.1}" width="13" height="11" fill="#ffffff" stroke="#0f172a" stroke-width="1.1" />
  <text x="{btx:.1}" y="{bty:.1}" text-anchor="middle" font-family="sans-serif" font-size="7.5" fill="#0f172a">ΔI</text>
  <line x1="{lx1:.1}" y1="{ly:.1}" x2="{lx2:.1}" y2="{ly:.1}" stroke="#0f172a" stroke-width="1" stroke-dasharray="2,2" />
"##,
                cx = cx, y1 = cy + 10.0, x2 = cx - 9.0, y2 = cy - 10.0,
                oy = cy + 16.0, bx = cx - 22.5, by = cy - 3.5,
                btx = cx - 16.0, bty = cy + 4.5, lx1 = cx - 9.5, lx2 = cx - 4.0, ly = cy + 2.0,
            ));
            if dev.category == DeviceCategory::Rcbo {
                s.push_str(&format!(
                    r##"  <line x1="{kx1:.1}" y1="{ky1:.1}" x2="{kx2:.1}" y2="{ky2:.1}" stroke="#0f172a" stroke-width="1.1" />
  <line x1="{kx1:.1}" y1="{ky2:.1}" x2="{kx2:.1}" y2="{ky1:.1}" stroke="#0f172a" stroke-width="1.1" />
"##,
                    kx1 = cx - 3.5, kx2 = cx + 3.5, ky1 = cy - 13.5, ky2 = cy - 6.5,
                ));
            } else {
                s.push_str(&format!(
                    r##"  <circle cx="{cx:.1}" cy="{ky:.1}" r="2.5" fill="#ffffff" stroke="#0f172a" stroke-width="1.1" />
"##,
                    cx = cx, ky = cy - 10.0,
                ));
            }
        }
        DeviceCategory::Switch => {
            s.push_str(&format!(
                r##"  <line x1="{cx:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="#0f172a" stroke-width="1.8" />
  <circle cx="{cx:.1}" cy="{ky:.1}" r="2.6" fill="#ffffff" stroke="#0f172a" stroke-width="1.1" />
"##,
                cx = cx, y1 = cy + 10.0, x2 = cx - 9.0, y2 = cy - 10.0, ky = cy - 10.0,
            ));
        }
        DeviceCategory::Relay => {
            let art_up = dev.article.to_uppercase();
            let des_up = dev.designation.to_uppercase();
            let sym = if art_up.contains("ZUBR") || des_up.starts_with("KV") {
                "U&lt;&gt;"
            } else if art_up.starts_with("DA-") || des_up.starts_with("MX") {
                "MX"
            } else {
                "KM"
            };
            s.push_str(&format!(
                r##"  <rect x="{rx:.1}" y="{ry:.1}" width="26" height="20" fill="#ffffff" stroke="#0f172a" stroke-width="1.6" />
  <text x="{cx:.1}" y="{ty:.1}" text-anchor="middle" font-family="sans-serif" font-size="9.5" fill="#0f172a">{sym}</text>
"##,
                rx = cx - 13.0, ry = cy - 10.0, cx = cx, ty = cy + 3.5, sym = sym,
            ));
        }
        DeviceCategory::Spd => {
            s.push_str(&format!(
                r##"  <rect x="{rx:.1}" y="{ry:.1}" width="22" height="20" fill="#ffffff" stroke="#0f172a" stroke-width="1.6" />
  <text x="{cx:.1}" y="{ty:.1}" text-anchor="middle" font-family="sans-serif" font-size="9" fill="#0f172a">FV</text>
"##,
                rx = cx - 11.0, ry = cy - 10.0, cx = cx, ty = cy + 3.5,
            ));
        }
        DeviceCategory::Accessory => {
            s.push_str(&format!(
                r##"  <line x1="{x1:.1}" y1="{cy:.1}" x2="{x2:.1}" y2="{cy:.1}" stroke="#0f172a" stroke-width="3" />
  <circle cx="{cx:.1}" cy="{cy:.1}" r="3" fill="#0f172a" />
"##,
                x1 = cx - 14.0, x2 = cx + 14.0, cx = cx, cy = cy,
            ));
        }
    }
    s
}


fn svg_attached_shunt(breaker_cx: f32, breaker_cy: f32, bus_l_y: f32, bus_n_y: f32, shunt: &PlacedDevice) -> String {
    let sx = breaker_cx - 36.0;
    let sy = breaker_cy;
    let ret_x = sx - 28.0;
    let kf_y = sy + 36.0;
    let k_mid = (ret_x + sx) * 0.5;
    format!(
        r##"  <line x1="{sx:.1}" y1="{bly:.1}" x2="{sx:.1}" y2="{ct:.1}" stroke="#0f172a" stroke-width="1.1" />
  <circle cx="{sx:.1}" cy="{bly:.1}" r="2.5" fill="#0f172a" />
  <rect x="{rx:.1}" y="{ry:.1}" width="22" height="30" fill="#ffffff" stroke="#0f172a" stroke-width="1.1" />
  <line x1="{rx:.1}" y1="{s1:.1}" x2="{rxr:.1}" y2="{s1:.1}" stroke="#0f172a" stroke-width="1" />
  <line x1="{rx:.1}" y1="{s2:.1}" x2="{rxr:.1}" y2="{s2:.1}" stroke="#0f172a" stroke-width="1" />
  <text x="{sx:.1}" y="{tl:.1}" text-anchor="middle" font-family="sans-serif" font-size="7.5" fill="#0f172a">L</text>
  <text x="{sx:.1}" y="{tm:.1}" text-anchor="middle" font-family="sans-serif" font-size="7.5" fill="#0f172a">{des}</text>
  <text x="{sx:.1}" y="{tn:.1}" text-anchor="middle" font-family="sans-serif" font-size="7.5" fill="#0f172a">N</text>
  <line x1="{dx1:.1}" y1="{sy:.1}" x2="{dx2:.1}" y2="{sy:.1}" stroke="#0f172a" stroke-width="1.1" stroke-dasharray="3,2.5" />
  <line x1="{sx:.1}" y1="{cb:.1}" x2="{sx:.1}" y2="{kfy:.1}" stroke="#0f172a" stroke-width="1.1" />
  <line x1="{sx:.1}" y1="{kfy:.1}" x2="{kr:.1}" y2="{kfy:.1}" stroke="#0f172a" stroke-width="1.1" />
  <line x1="{kl:.1}" y1="{kfy:.1}" x2="{kbl:.1}" y2="{kby:.1}" stroke="#0f172a" stroke-width="1.1" />
  <line x1="{kl:.1}" y1="{kfy:.1}" x2="{retx:.1}" y2="{kfy:.1}" stroke="#2563eb" stroke-width="1.1" />
  <line x1="{retx:.1}" y1="{kfy:.1}" x2="{retx:.1}" y2="{bny:.1}" stroke="#2563eb" stroke-width="1.1" />
  <circle cx="{retx:.1}" cy="{bny:.1}" r="2.5" fill="#2563eb" />
  <rect x="{kbx:.1}" y="{kbyr:.1}" width="24" height="14" fill="none" stroke="#64748b" stroke-width="0.8" stroke-dasharray="3,2" />
  <text x="{kmid:.1}" y="{ktxt:.1}" text-anchor="middle" font-family="sans-serif" font-size="7" fill="#b91c1c">ППКП (пожежа)</text>
"##,
        sx = sx, bly = bus_l_y, bny = bus_n_y, ct = sy - 15.0,
        rx = sx - 11.0, ry = sy - 15.0, rxr = sx + 11.0, s1 = sy - 5.0, s2 = sy + 5.0,
        tl = sy - 7.5, tm = sy + 2.5, tn = sy + 12.5, des = escape_xml(&shunt.designation),
        dx1 = sx + 11.0, dx2 = breaker_cx - 6.0, sy = sy, cb = sy + 15.0,
        kfy = kf_y, kr = k_mid + 6.0, kl = k_mid - 6.0, kbl = k_mid + 5.0, kby = kf_y - 6.0,
        retx = ret_x, kbx = k_mid - 12.0, kbyr = kf_y - 9.0, kmid = k_mid, ktxt = kf_y + 12.0,
    )
}

/// Выгружает чертеж однолинейной схемы в стандарте ГОСТ/ДСТУ в файл SVG.
pub fn export_schematic_svg(
    project: &Project,
    enclosure: &EnclosurePreset,
    output_path: &Path,
) -> Result<(), String> {
    let svg = render_schematic_svg(project, enclosure);
    fs::write(output_path, svg).map_err(|e| format!("Помилка запису schematic.svg: {e}"))
}

/// Генерирует SVG-код однолинейной схемы по ГОСТ/ДСТУ (используется и для экспорта, и для печати альбома).
pub fn render_schematic_svg(project: &Project, enclosure: &EnclosurePreset) -> String {
    let plan = build_gost_plan(project);

    let left_col_w = 134.0_f32;
    let col_w = 112.0_f32;
    let num_cols = plan.outgoing.len().max(4);
    let margin = 20.0_f32;
    let top_pad = 50.0_f32;

    let has_group_shunt = plan.group_buses.iter().any(|(g, _)| plan.shunt_trips.contains_key(&g.id));
    let has_out_shunt = plan.outgoing.iter().any(|d| plan.shunt_trips.contains_key(&d.id));

    let incomer_zone_h = (plan.incomers.len().max(1) as f32 * 68.0 + 72.0).max(148.0);
    let bus_y = top_pad + incomer_zone_h + 12.0;
    let group_zone_h = if plan.group_buses.is_empty() {
        0.0_f32
    } else if has_group_shunt {
        148.0_f32
    } else {
        116.0_f32
    };
    let brk_y = bus_y + 46.0 + group_zone_h + 36.0;
    let cable_top = brk_y + if has_out_shunt { 72.0_f32 } else { 52.0_f32 };
    let cable_h = 115.0_f32;
    let table_top = cable_top + cable_h;

    let row_heights = [52.0_f32, 24.0, 24.0, 24.0, 24.0, 24.0];
    let table_h: f32 = row_heights.iter().sum();
    let stamp_h = 84.0_f32;

    let grid_left = margin + 10.0;
    let bus_left = grid_left + left_col_w;
    let grid_right = bus_left + num_cols as f32 * col_w;
    let total_w = (grid_right + margin + 16.0).max(880.0);
    let total_h = table_top + table_h + stamp_h + margin + 16.0;

    let mut svg = String::new();
    svg.push_str(&format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="285mm" height="198mm" viewBox="0 0 {w:.0} {h:.0}" preserveAspectRatio="xMidYMid meet">
  <style>
    @page {{ size: A4 landscape; margin: 6mm; }}
    .title {{ font: bold 15px sans-serif; fill: #0f172a; }}
    .hdr {{ font: 10px sans-serif; fill: #0f172a; }}
    .cell {{ font: 9.5px sans-serif; fill: #0f172a; }}
    .vtxt {{ font: 9px sans-serif; fill: #0f172a; }}
    .vsub {{ font: 8.5px sans-serif; fill: #475569; }}
    .mono {{ font: 9.5px monospace; fill: #0f172a; }}
  </style>
  <rect x="0" y="0" width="{w:.0}" height="{h:.0}" fill="#ffffff" />
  <!-- Чертежная рамка ГОСТ -->
  <rect x="{m:.0}" y="12" width="{bw:.0}" height="{bh:.0}" fill="none" stroke="#0f172a" stroke-width="1.6" />
  <text x="{tcx:.1}" y="34" text-anchor="middle" class="title">{title}. Схема електрична однолінійна</text>
"##,
        w = total_w,
        h = total_h,
        m = margin,
        bw = total_w - margin - 12.0,
        bh = total_h - 24.0,
        tcx = total_w * 0.5,
        title = escape_xml(&project.title),
    ));

    // Левый боковик
    svg.push_str(&format!(
        r##"  <rect x="{gl:.1}" y="{st:.1}" width="{lw:.1}" height="{sh:.1}" fill="none" stroke="#0f172a" stroke-width="1" />
  <rect x="{gl:.1}" y="{ct:.1}" width="{lw:.1}" height="{ch:.1}" fill="none" stroke="#0f172a" stroke-width="1" />
  <line x1="{gl:.1}" y1="{ct:.1}" x2="{gr:.1}" y2="{ct:.1}" stroke="#0f172a" stroke-width="1" />
  <text x="{tx:.1}" y="{y1:.1}" class="hdr">Джерело живлення</text>
  <text x="{tx:.1}" y="{y2:.1}" class="hdr">та ввідний апарат</text>
  <text x="{tx:.1}" y="{y3:.1}" class="hdr">Апарати захисту</text>
  <text x="{tx:.1}" y="{y4:.1}" class="hdr">(тип, номінал, А)</text>
  <text x="{tx:.1}" y="{y5:.1}" class="hdr">Марка, переріз</text>
  <text x="{tx:.1}" y="{y6:.1}" class="hdr">кабелю, довжина (м)</text>
"##,
        gl = grid_left, st = top_pad, lw = left_col_w, sh = cable_top - top_pad,
        ct = cable_top, ch = cable_h, gr = grid_right, tx = grid_left + 8.0,
        y1 = top_pad + 22.0, y2 = top_pad + 36.0,
        y3 = brk_y - 4.0, y4 = brk_y + 10.0,
        y5 = cable_top + 28.0, y6 = cable_top + 42.0,
    ));

    // Пунктирная граница щита + сводная карточка (справа от вводного автомата)
    let sum_w = 212.0_f32;
    let sum_x = (grid_right - sum_w - 20.0).max(bus_left + 236.0);
    svg.push_str(&format!(
        r##"  <rect x="{px:.1}" y="{py:.1}" width="{pw:.1}" height="{ph:.1}" fill="none" stroke="#64748b" stroke-width="1" stroke-dasharray="7,4" />
  <rect x="{sx:.1}" y="{sy:.1}" width="{sw:.1}" height="94" fill="#f8fafc" stroke="#475569" stroke-width="0.9" />
  <text x="{scx:.1}" y="{sy1:.1}" text-anchor="middle" class="hdr" font-weight="bold">{enc}</text>
  <text x="{stx:.1}" y="{sy2:.1}" class="mono">Pвст  = {pi:.2} кВт</text>
  <text x="{stx:.1}" y="{sy3:.1}" class="mono">Кп    = {kc:.2}</text>
  <text x="{stx:.1}" y="{sy4:.1}" class="mono">Pрозр = {pc:.2} кВт</text>
  <text x="{stx:.1}" y="{sy5:.1}" class="mono">Iрозр = {ic:.1} А</text>
  <text x="{stx:.1}" y="{sy6:.1}" class="mono">cos φ = {cf:.2}</text>
"##,
        px = bus_left + 10.0, py = top_pad + 12.0, pw = grid_right - bus_left - 18.0, ph = cable_top - top_pad - 16.0,
        sx = sum_x, sw = sum_w, sy = top_pad + 24.0, scx = sum_x + sum_w * 0.5, stx = sum_x + 12.0,
        sy1 = top_pad + 38.0, sy2 = top_pad + 53.0, sy3 = top_pad + 66.0, sy4 = top_pad + 79.0,
        sy5 = top_pad + 92.0, sy6 = top_pad + 105.0,
        enc = escape_xml(&truncate_chars(&enclosure.name, 30)),
        pi = plan.total_p_inst, kc = plan.demand_k, pc = plan.total_p_calc, ic = plan.total_i_calc, cf = plan.avg_cos_phi,
    ));

    // Главная шина L1,L2,L3 / N / PE
    let bus_lbl = if plan.is_3phase { "L1,L2,L3   ~400/230 В" } else { "L   ~230 В" };
    svg.push_str(&format!(
        r##"  <line x1="{bx1:.1}" y1="{by:.1}" x2="{bx2:.1}" y2="{by:.1}" stroke="#0f172a" stroke-width="3" />
  <line x1="{bxn:.1}" y1="{bny:.1}" x2="{bx2:.1}" y2="{bny:.1}" stroke="#2563eb" stroke-width="1.1" />
  <line x1="{bxn:.1}" y1="{bpey:.1}" x2="{bx2:.1}" y2="{bpey:.1}" stroke="#16a34a" stroke-width="1.1" />
  <text x="{blx:.1}" y="{bly:.1}" class="hdr">{blbl}</text>
  <text x="{blx:.1}" y="{bnyt:.1}" font-family="sans-serif" font-size="8" fill="#2563eb">N</text>
  <text x="{blx:.1}" y="{bpeyt:.1}" font-family="sans-serif" font-size="8" fill="#16a34a">PE</text>
"##,
        bx1 = bus_left + 18.0, bxn = bus_left + 34.0, bx2 = grid_right - 12.0,
        by = bus_y, bny = bus_y + 10.0, bpey = bus_y + 18.0,
        bnyt = bus_y + 12.5, bpeyt = bus_y + 20.5,
        blx = bus_left + 18.0, bly = bus_y - 6.0, blbl = bus_lbl,
    ));

    // Вводная цепь
    let inc_x = bus_left + 72.0;
    if plan.incomers.is_empty() {
        svg.push_str(&format!(
            r##"  <line x1="{ix:.1}" y1="{y1:.1}" x2="{ix:.1}" y2="{by:.1}" stroke="#0f172a" stroke-width="1.8" />
  <circle cx="{ix:.1}" cy="{by:.1}" r="3.2" fill="#0f172a" />
"##,
            ix = inc_x, y1 = top_pad + 4.0, by = bus_y,
        ));
    } else {
        let step_y = (incomer_zone_h - 60.0) / plan.incomers.len() as f32;
        let mut prev_y = top_pad + 2.0;
        for (idx, dev) in plan.incomers.iter().enumerate() {
            let cy = top_pad + 58.0 + idx as f32 * step_y;
            if idx == 0 && dev.is_ats() {
                svg.push_str(&format!(
                    r##"  <line x1="{x1:.1}" y1="{y0:.1}" x2="{x1:.1}" y2="{yt:.1}" stroke="#0f172a" stroke-width="1.8" />
  <line x1="{x2:.1}" y1="{y0:.1}" x2="{x2:.1}" y2="{yt:.1}" stroke="#d97706" stroke-width="1.8" />
"##,
                    x1 = inc_x - 10.0, x2 = inc_x + 10.0, y0 = top_pad + 2.0, yt = cy - 22.0,
                ));
            } else {
                svg.push_str(&format!(
                    r##"  <line x1="{ix:.1}" y1="{py:.1}" x2="{ix:.1}" y2="{yt:.1}" stroke="#0f172a" stroke-width="1.8" />
"##,
                    ix = inc_x, py = prev_y, yt = cy - 32.0,
                ));
            }
            svg.push_str(&svg_gost_symbol(inc_x, cy, dev));
            if let Some(shunt) = plan.shunt_trips.get(&dev.id) {
                svg.push_str(&svg_attached_shunt(inc_x, cy, top_pad + 18.0, bus_y + 10.0, shunt));
            }
            svg.push_str(&format!(
                r##"  <text x="{tx:.1}" y="{y1:.1}" class="hdr" font-weight="bold">{d}</text>
  <text x="{tx:.1}" y="{y2:.1}" class="vsub">{a}</text>
  <text x="{tx:.1}" y="{y3:.1}" class="vsub">{r} {p}</text>
"##,
                tx = inc_x + 20.0, y1 = cy - 8.0, y2 = cy + 4.0, y3 = cy + 16.0,
                d = escape_xml(&dev.designation), a = escape_xml(&truncate_chars(&dev.article, 18)),
                r = escape_xml(&dev.rating), p = escape_xml(&dev.poles),
            ));
            prev_y = cy + 22.0;
        }
        svg.push_str(&format!(
            r##"  <line x1="{ix:.1}" y1="{py:.1}" x2="{ix:.1}" y2="{by:.1}" stroke="#0f172a" stroke-width="1.8" />
  <circle cx="{ix:.1}" cy="{by:.1}" r="3.5" fill="#0f172a" />
"##,
            ix = inc_x, py = prev_y, by = bus_y,
        ));
    }

    // Групповые УЗО/контакторы
    let mut col_feed_y: HashMap<usize, f32> = HashMap::new();
    let group_y = bus_y + 66.0;
    let sub_bus_y = group_y + if has_group_shunt { 76.0_f32 } else { 48.0_f32 };
    for (gdev, cols) in &plan.group_buses {
        let first_x = bus_left + cols[0] as f32 * col_w + col_w * 0.5;
        let last_x = bus_left + *cols.last().unwrap() as f32 * col_w + col_w * 0.5;
        let gx = (first_x + last_x) * 0.5;
        svg.push_str(&format!(
            r##"  <line x1="{gx:.1}" y1="{by:.1}" x2="{gx:.1}" y2="{gt:.1}" stroke="#0f172a" stroke-width="1.8" />
  <circle cx="{gx:.1}" cy="{by:.1}" r="3" fill="#0f172a" />
"##,
            gx = gx, by = bus_y, gt = group_y - 22.0,
        ));
        svg.push_str(&svg_gost_symbol(gx, group_y, gdev));
        if let Some(shunt) = plan.shunt_trips.get(&gdev.id) {
            svg.push_str(&svg_attached_shunt(gx, group_y, bus_y, bus_y + 10.0, shunt));
        }
        svg.push_str(&format!(
            r##"  <text x="{tx:.1}" y="{y1:.1}" class="hdr" font-weight="bold">{d}</text>
  <text x="{tx:.1}" y="{y2:.1}" class="vsub">{r}</text>
  <line x1="{gx:.1}" y1="{gb:.1}" x2="{gx:.1}" y2="{sb:.1}" stroke="#0f172a" stroke-width="1.8" />
  <line x1="{fx:.1}" y1="{sb:.1}" x2="{lx:.1}" y2="{sb:.1}" stroke="#0f172a" stroke-width="2.2" />
"##,
            tx = gx + 16.0, y1 = group_y - 4.0, y2 = group_y + 8.0,
            d = escape_xml(&gdev.designation), r = escape_xml(&gdev.rating),
            gx = gx, gb = group_y + 22.0, sb = sub_bus_y, fx = first_x, lx = last_x,
        ));
        for &cidx in cols {
            col_feed_y.insert(cidx, sub_bus_y);
        }
    }

    // Отходящие автоматы + повернутые на 90° вертикальные подписи по ГОСТ!
    for (cidx, dev) in plan.outgoing.iter().enumerate() {
        let cx = bus_left + cidx as f32 * col_w + col_w * 0.5;
        let feed_y = col_feed_y.get(&cidx).copied().unwrap_or(bus_y);

        svg.push_str(&format!(
            r##"  <line x1="{cx:.1}" y1="{fy:.1}" x2="{cx:.1}" y2="{bt:.1}" stroke="#0f172a" stroke-width="1.8" />
  <circle cx="{cx:.1}" cy="{fy:.1}" r="2.8" fill="#0f172a" />
"##,
            cx = cx, fy = feed_y, bt = brk_y - 22.0,
        ));
        svg.push_str(&svg_gost_symbol(cx, brk_y, dev));
        if let Some(shunt) = plan.shunt_trips.get(&dev.id) {
            svg.push_str(&svg_attached_shunt(cx, brk_y, bus_y, bus_y + 10.0, shunt));
        }

        // Повернутая на 90° подпись аппарата справа от УГО (не перекрывает блок ΔI слева у ПЗВ/дифавтоматов и не вылезает за рамку)
        let rx1 = cx + 22.0;
        let rx2 = cx + 32.5;
        let rx3 = cx + 42.5;
        svg.push_str(&format!(
            r##"  <text x="{rx1:.1}" y="{by:.1}" text-anchor="middle" class="vtxt" font-weight="bold" transform="rotate(-90 {rx1:.1} {by:.1})">{d}</text>
  <text x="{rx2:.1}" y="{by:.1}" text-anchor="middle" class="vsub" transform="rotate(-90 {rx2:.1} {by:.1})">{a}</text>
  <text x="{rx3:.1}" y="{by:.1}" text-anchor="middle" class="vsub" transform="rotate(-90 {rx3:.1} {by:.1})">{r}</text>
"##,
            rx1 = rx1, rx2 = rx2, rx3 = rx3, by = brk_y,
            d = escape_xml(&dev.designation),
            a = escape_xml(&truncate_chars(&dev.article, 16)),
            r = escape_xml(&truncate_chars(&dev.rating, 16)),
        ));

        // Линия кабеля вниз до таблицы + повернутая на 90° маркировка кабеля
        let cable_txt = if dev.cable.is_empty() { "ВВГнг 3x2.5" } else { dev.cable.as_str() };
        let grp_str = if dev.group_no.is_empty() {
            format!("гр.{}", cidx + 1)
        } else {
            dev.group_no.clone()
        };
        let cable_line = if dev.cable_len_m > 0.0 {
            format!("{} — L={:.0}м", cable_txt, dev.cable_len_m)
        } else {
            cable_txt.to_string()
        };
        let cy_cab = cable_top + cable_h * 0.5;
        svg.push_str(&format!(
            r##"  <line x1="{cx:.1}" y1="{bb:.1}" x2="{cx:.1}" y2="{tt:.1}" stroke="#0f172a" stroke-width="1.6" />
  <text x="{vx1:.1}" y="{vy:.1}" text-anchor="middle" class="vtxt" transform="rotate(-90 {vx1:.1} {vy:.1})">{gl}</text>
  <text x="{vx2:.1}" y="{vy:.1}" text-anchor="middle" class="vsub" transform="rotate(-90 {vx2:.1} {vy:.1})">{cl}</text>
"##,
            cx = cx, bb = brk_y + 22.0, tt = table_top,
            vx1 = cx - 7.0, vx2 = cx + 11.0, vy = cy_cab,
            gl = escape_xml(&format!("{} - {:.2}кВт", grp_str, dev.power_kw)),
            cl = escape_xml(&cable_line),
        ));
    }

    // Нижняя таблица ГОСТ (6 строк)
    let row_labels = [
        "Споживач / приміщення",
        "№ групи (маркування)",
        "Pвст, кВт",
        "Iрозр, А",
        "cos φ",
        "Фаза",
    ];
    let mut cur_y = table_top;
    for (r_idx, &rh) in row_heights.iter().enumerate() {
        svg.push_str(&format!(
            r##"  <rect x="{gl:.1}" y="{ry:.1}" width="{tw:.1}" height="{rh:.1}" fill="none" stroke="#0f172a" stroke-width="1" />
  <line x1="{bl:.1}" y1="{ry:.1}" x2="{bl:.1}" y2="{rb:.1}" stroke="#0f172a" stroke-width="1" />
  <text x="{lx:.1}" y="{ty:.1}" class="hdr">{lbl}</text>
"##,
            gl = grid_left, ry = cur_y, tw = grid_right - grid_left, rh = rh,
            bl = bus_left, rb = cur_y + rh, lx = grid_left + 8.0, ty = cur_y + rh * 0.5 + 3.5,
            lbl = row_labels[r_idx],
        ));

        for cidx in 0..num_cols {
            let x0 = bus_left + cidx as f32 * col_w;
            let cx = x0 + col_w * 0.5;
            if cidx > 0 {
                svg.push_str(&format!(
                    r##"  <line x1="{x0:.1}" y1="{ry:.1}" x2="{x0:.1}" y2="{rb:.1}" stroke="#0f172a" stroke-width="1" />
"##,
                    x0 = x0, ry = cur_y, rb = cur_y + rh,
                ));
            }
            if let Some(dev) = plan.outgoing.get(cidx) {
                if r_idx == 0 {
                    let lines = build_consumer_cell_lines(dev, 16);
                    let line_h = 11.5_f32;
                    let block_h = (lines.len().saturating_sub(1) as f32) * line_h;
                    let start_y = cur_y + rh * 0.5 - block_h * 0.5 + 3.0;
                    for (li, (line_txt, is_bold)) in lines.iter().enumerate() {
                        let ly = start_y + li as f32 * line_h;
                        let weight = if *is_bold { r#" font-weight="bold""# } else { "" };
                        svg.push_str(&format!(
                            r##"  <text x="{cx:.1}" y="{ly:.1}" text-anchor="middle" class="cell"{w}>{v}</text>
"##,
                            cx = cx, ly = ly, w = weight, v = escape_xml(line_txt),
                        ));
                    }
                } else {
                    let val = match r_idx {
                        1 => if dev.group_no.is_empty() { format!("гр.{}", cidx + 1) } else { dev.group_no.clone() },
                        2 => format!("{:.2}", dev.power_kw),
                        3 => format!("{:.2}", dev.calc_current_a()),
                        4 => format!("{:.2}", dev.cos_phi),
                        _ => dev.phase.clone(),
                    };
                    svg.push_str(&format!(
                        r##"  <text x="{cx:.1}" y="{ty:.1}" text-anchor="middle" class="cell">{v}</text>
"##,
                        cx = cx, ty = cur_y + rh * 0.5 + 3.5, v = escape_xml(&val),
                    ));
                }
            }
        }
        cur_y += rh;
    }

    // Основная надпись (Штамп ЕСКД справа внизу)
    let stamp_w = 340.0_f32;
    let stamp_x = total_w - 12.0 - stamp_w;
    let stamp_y = total_h - 12.0 - stamp_h + 8.0;
    svg.push_str(&format!(
        r##"  <!-- Основная надпись (Штамп ЕСКД) -->
  <rect x="{sx:.1}" y="{sy:.1}" width="{sw:.1}" height="68" fill="#ffffff" stroke="#0f172a" stroke-width="1.4" />
  <line x1="{sx:.1}" y1="{y1:.1}" x2="{sxr:.1}" y2="{y1:.1}" stroke="#0f172a" stroke-width="1" />
  <line x1="{sx:.1}" y1="{y2:.1}" x2="{sxr:.1}" y2="{y2:.1}" stroke="#0f172a" stroke-width="1" />
  <line x1="{vx:.1}" y1="{y1:.1}" x2="{vx:.1}" y2="{syb:.1}" stroke="#0f172a" stroke-width="1" />
  <text x="{cx1:.1}" y="{ty0:.1}" text-anchor="middle" class="hdr" font-weight="bold">{title}</text>
  <text x="{cx2:.1}" y="{ty1:.1}" text-anchor="middle" class="cell">Схема електрична однолінійна</text>
  <text x="{cx2:.1}" y="{ty2:.1}" text-anchor="middle" class="vsub">Щит: {enc}</text>
  <text x="{cx3:.1}" y="{ty1:.1}" text-anchor="middle" class="hdr" font-weight="bold">РП</text>
  <text x="{cx3:.1}" y="{ty2:.1}" text-anchor="middle" class="cell">Аркуш 1</text>
</svg>
"##,
        sx = stamp_x, sy = stamp_y, sw = stamp_w, sxr = stamp_x + stamp_w, syb = stamp_y + 68.0,
        y1 = stamp_y + 22.0, y2 = stamp_y + 45.0, vx = stamp_x + 250.0,
        cx1 = stamp_x + stamp_w * 0.5, cx2 = stamp_x + 125.0, cx3 = stamp_x + 295.0,
        ty0 = stamp_y + 15.0, ty1 = stamp_y + 37.0, ty2 = stamp_y + 60.0,
        title = escape_xml(&project.title),
        enc = escape_xml(&truncate_chars(&enclosure.name, 34)),
    ));

    svg
}
