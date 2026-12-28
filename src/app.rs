use std::fs;
use std::path::{Path, PathBuf};

use eframe::egui;

use crate::device_render::{draw_device_front, draw_din_rail_metal, draw_hager_quickconnect};
use crate::export::{export_bom_csv, export_labels_svg};
use crate::print_export::export_printable_project_html;
use crate::schematic::{draw_schematic_view, export_schematic_svg};
use crate::models::{
    BusbarPoles, CombBusbar, DeviceCategory, DeviceTemplate, EnclosurePreset, LabelPresets,
    PlacedDevice, Project, TerminalRef, TerminalSide, WireColor, WireConnection,
};
use crate::wiring::{
    collect_device_terminals, collect_terminal_bar_terminals, comb_busbar_rect, draw_comb_busbar,
    draw_wire_polyline, hit_test_wire_polyline, pick_auto_lane, route_preview_points,
    route_wire_points, wire_color32, WireDragAxis, WiringGeometry,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    Layout,
    Schematic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TerminalBarPos {
    Top,
    Bottom,
}

impl TerminalBarPos {
    fn label_uk(self) -> &'static str {
        match self {
            TerminalBarPos::Top => "Верхня клемна планка (VZ463)",
            TerminalBarPos::Bottom => "Нижня клемна планка (VZ463)",
        }
    }

    fn virtual_rail_idx(self) -> usize {
        match self {
            TerminalBarPos::Top => 1000,
            TerminalBarPos::Bottom => 1001,
        }
    }
}

/// Главное состояние приложения.
pub struct DinSchemaApp {
    catalog: Vec<DeviceTemplate>,
    enclosures: Vec<EnclosurePreset>,
    presets: LabelPresets,
    project: Project,

    active_row: usize,
    selected_device_id: Option<u64>,
    selected_category: Option<DeviceCategory>,
    search_query: String,
    status_message: String,
    px_per_mm: f32,
    view_mode: ViewMode,
    dragging_device_id: Option<u64>,
    dragging_catalog_item: Option<DeviceTemplate>,
    drop_target: Option<(usize, usize)>,
    drop_can_fit: bool,
    active_terminal_bar: TerminalBarPos,
    terminal_drop_target: Option<(TerminalBarPos, usize)>,
    terminal_drop_can_fit: bool,
    undo_stack: Vec<Project>,
    redo_stack: Vec<Project>,
    wiring_mode: bool,
    show_wires: bool,
    active_wire_color: WireColor,
    active_busbar_poles: Option<BusbarPoles>,
    wiring_start: Option<TerminalRef>,
    selected_wire_id: Option<u64>,
    selected_busbar_id: Option<u64>,
    dragging_wire: Option<(u64, WireDragAxis)>,
    current_file_path: Option<PathBuf>,
    saved_snapshot: String,
    show_exit_dialog: bool,
    allowed_to_close: bool,
}

impl DinSchemaApp {
    pub fn new() -> Self {
        let enclosures: Vec<EnclosurePreset> = load_json_or_panic("data/enclosures.json");
        let catalog: Vec<DeviceTemplate> = load_json_or_panic("data/catalog.json");
        let presets: LabelPresets =
            load_json_optional("data/presets.json").unwrap_or_default();

        // За замовчуванням відкриваємо Hager Volta 2x12М (volta_24)
        let default_enc = enclosures
            .iter()
            .find(|e| e.id == "volta_24")
            .unwrap_or(&enclosures[0]);

        let project = Project::new(default_enc);

        let mut app = Self {
            catalog,
            enclosures,
            presets,
            project,
            active_row: 0,
            selected_device_id: None,
            selected_category: None,
            search_query: String::new(),
            status_message: "Готово. Обери секцію/ряд і клікни по апарату зліва.".to_string(),
            px_per_mm: 1.85_f32,
            view_mode: ViewMode::Layout,
            dragging_device_id: None,
            dragging_catalog_item: None,
            drop_target: None,
            drop_can_fit: true,
            active_terminal_bar: TerminalBarPos::Top,
            terminal_drop_target: None,
            terminal_drop_can_fit: true,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            wiring_mode: false,
            show_wires: true,
            active_wire_color: WireColor::L1,
            active_busbar_poles: None,
            wiring_start: None,
            selected_wire_id: None,
            selected_busbar_id: None,
            dragging_wire: None,
            current_file_path: None,
            saved_snapshot: String::new(),
            show_exit_dialog: false,
            allowed_to_close: false,
        };

        app.add_demo_layout();
        app.undo_stack.clear();
        app.redo_stack.clear();
        app.mark_saved_snapshot();
        app
    }

    fn add_demo_layout(&mut self) {
        let demo_articles = [
            ("SBN240", "Ввід", "Ввідний рубильник", ""),
            ("ZUBR-D2-63", "Щит", "Захист від стрибків", ""),
            ("CD240J", "Група 1", "ПЗВ розетки", ""),
            ("MC116A", "Кухня", "Розетки робоча зона", "ВВГнг 3x2.5"),
            ("MC110A", "Кімната", "Освітлення", "ВВГнг 3x1.5"),
        ];

        let mut ids: Vec<u64> = Vec::new();
        for (art, room, load, cable) in demo_articles {
            if let Some(tpl) = self.catalog.iter().find(|d| d.article == art).cloned() {
                if let Some(id) = self.place_device_on_row(&tpl, 0) {
                    if let Some(dev) = self.find_device_mut(id) {
                        dev.room = room.to_string();
                        dev.load_label = load.to_string();
                        dev.cable = cable.to_string();
                    }
                    ids.push(id);
                }
            }
        }

        // Связываем стартовый пример в дерево: QS1 -> KV1 -> QFD1 -> (QF2, QF3) и задаем мощности для таблицы ГОСТ
        if ids.len() >= 5 {
            let (qs1, kv1, qfd1, qf2, qf3) = (ids[0], ids[1], ids[2], ids[3], ids[4]);
            if let Some(d) = self.find_device_mut(kv1) { d.parent_id = Some(qs1); }
            if let Some(d) = self.find_device_mut(qfd1) { d.parent_id = Some(kv1); }
            if let Some(d) = self.find_device_mut(qf2) {
                d.parent_id = Some(qfd1);
                d.group_no = "гр.1".to_string();
                d.power_kw = 2.2;
                d.cos_phi = 0.92;
                d.phase = "L1".to_string();
                d.cable_len_m = 25.0;
            }
            if let Some(d) = self.find_device_mut(qf3) {
                d.parent_id = Some(qfd1);
                d.group_no = "гр.2".to_string();
                d.power_kw = 0.45;
                d.cos_phi = 0.95;
                d.phase = "L1".to_string();
                d.cable_len_m = 18.0;
            }
        }

        // Стартові клемники N + PE на верхній планці VZ463
        for (art, label) in [("KN10N", "Нуль N (ПЗВ)"), ("KN10E", "Заземлення PE")] {
            if let Some(tpl) = self.catalog.iter().find(|d| d.article == art).cloned() {
                if let Some(id) = self.place_terminal_on_bar(&tpl, TerminalBarPos::Top, None) {
                    if let Some(dev) = self.find_device_mut(id) {
                        dev.load_label = label.to_string();
                    }
                }
            }
        }
        self.selected_device_id = None;
    }

    fn current_enclosure(&self) -> &EnclosurePreset {
        self.enclosures
            .iter()
            .find(|e| e.id == self.project.enclosure_id)
            .unwrap_or(&self.enclosures[0])
    }

    fn push_undo_snapshot(&mut self) {
        self.undo_stack.push(self.project.clone());
        if self.undo_stack.len() > 100 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn action_undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.project.clone());
            self.project = prev;
            if let Some(id) = self.selected_device_id {
                if self.find_device_location(id).is_none() && self.find_terminal_location(id).is_none() {
                    self.selected_device_id = None;
                }
            }
            if let Some(wid) = self.selected_wire_id {
                if !self.project.wires.iter().any(|w| w.id == wid) {
                    self.selected_wire_id = None;
                }
            }
            if let Some(bid) = self.selected_busbar_id {
                if !self.project.busbars.iter().any(|b| b.id == bid) {
                    self.selected_busbar_id = None;
                }
            }
            self.wiring_start = None;
            self.dragging_wire = None;
            self.dragging_device_id = None;
            self.dragging_catalog_item = None;
            self.status_message = "Скасовано дію (Ctrl+Z).".to_string();
        }
    }

    fn action_redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.project.clone());
            self.project = next;
            if let Some(id) = self.selected_device_id {
                if self.find_device_location(id).is_none() && self.find_terminal_location(id).is_none() {
                    self.selected_device_id = None;
                }
            }
            if let Some(wid) = self.selected_wire_id {
                if !self.project.wires.iter().any(|w| w.id == wid) {
                    self.selected_wire_id = None;
                }
            }
            if let Some(bid) = self.selected_busbar_id {
                if !self.project.busbars.iter().any(|b| b.id == bid) {
                    self.selected_busbar_id = None;
                }
            }
            self.wiring_start = None;
            self.dragging_wire = None;
            self.dragging_device_id = None;
            self.dragging_catalog_item = None;
            self.status_message = "Повернено дію (Ctrl+Y).".to_string();
        }
    }

    fn place_device_on_row(&mut self, tpl: &DeviceTemplate, row_idx: usize) -> Option<u64> {
        self.place_device_at(tpl, row_idx, None)
    }

    fn place_device_at(
        &mut self,
        tpl: &DeviceTemplate,
        row_idx: usize,
        insert_idx: Option<usize>,
    ) -> Option<u64> {
        let enc = self.current_enclosure().clone();
        let max_mm = enc.rail_width_mm();
        let row = self.project.rows.get(row_idx)?;
        let used_mm = row.used_width_mm();
        let need_mm = tpl.physical_width_mm();

        if used_mm + need_mm > max_mm + 0.1 {
            self.status_message = format!(
                "Не вистачає місця ({}): потрібно {:.0} мм, вільно {:.0} мм.",
                enc.rail_label(row_idx),
                need_mm,
                (max_mm - used_mm).max(0.0)
            );
            return None;
        }

        self.push_undo_snapshot();
        let id = self.project.next_device_id;
        self.project.next_device_id += 1;
        let designation = self.project.next_designation(&tpl.default_prefix);

        let placed = PlacedDevice {
            id,
            article: tpl.article.clone(),
            brand: tpl.brand.clone(),
            name: tpl.name.clone(),
            category: tpl.category,
            width_half_modules: tpl.width_half_modules,
            width_mm: tpl.width_mm,
            height_mm: tpl.height_mm,
            poles: tpl.poles.clone(),
            designation,
            rating: tpl.default_rating.clone(),
            room: String::new(),
            load_label: String::new(),
            note: String::new(),
            parent_id: None,
            reserve_parent_id: None,
            cable: String::new(),
            group_no: String::new(),
            power_kw: 0.0,
            cos_phi: 0.95,
            phase: if tpl.poles.contains('3') || tpl.poles.contains('4') {
                "L1,L2,L3".to_string()
            } else {
                "L1".to_string()
            },
            cable_len_m: 0.0,
        };

        let len = self.project.rows[row_idx].devices.len();
        let pos = insert_idx.unwrap_or(len).min(len);
        self.project.rows[row_idx].devices.insert(pos, placed);
        self.active_row = row_idx;
        self.selected_device_id = Some(id);
        self.selected_wire_id = None;
        self.status_message = format!("Додано {} ({}).", tpl.article, enc.rail_label(row_idx));
        Some(id)
    }
    fn terminal_bar_devices(&self, pos: TerminalBarPos) -> &Vec<PlacedDevice> {
        match pos {
            TerminalBarPos::Top => &self.project.top_terminals,
            TerminalBarPos::Bottom => &self.project.bottom_terminals,
        }
    }

    fn terminal_bar_devices_mut(&mut self, pos: TerminalBarPos) -> &mut Vec<PlacedDevice> {
        match pos {
            TerminalBarPos::Top => &mut self.project.top_terminals,
            TerminalBarPos::Bottom => &mut self.project.bottom_terminals,
        }
    }

    fn terminal_bar_used_mm(&self, pos: TerminalBarPos) -> f32 {
        self.terminal_bar_devices(pos)
            .iter()
            .map(|d| d.physical_width_mm())
            .sum()
    }

    fn find_terminal_location(&self, id: u64) -> Option<(TerminalBarPos, usize)> {
        if let Some(idx) = self.project.top_terminals.iter().position(|d| d.id == id) {
            return Some((TerminalBarPos::Top, idx));
        }
        if let Some(idx) = self.project.bottom_terminals.iter().position(|d| d.id == id) {
            return Some((TerminalBarPos::Bottom, idx));
        }
        None
    }

    fn place_terminal_on_bar(
        &mut self,
        tpl: &DeviceTemplate,
        bar: TerminalBarPos,
        insert_idx: Option<usize>,
    ) -> Option<u64> {
        let enc = self.current_enclosure().clone();
        let max_mm = enc.rail_width_mm().max(270.0);
        let used_mm = self.terminal_bar_used_mm(bar);
        let need_mm = tpl.physical_width_mm();

        if used_mm + need_mm > max_mm + 0.1 {
            self.status_message = format!(
                "На «{}» немає місця: потрібно {:.0} мм, вільно {:.0} мм.",
                bar.label_uk(),
                need_mm,
                (max_mm - used_mm).max(0.0)
            );
            return None;
        }

        self.push_undo_snapshot();
        let id = self.project.next_device_id;
        self.project.next_device_id += 1;
        let designation = self.project.next_designation(&tpl.default_prefix);

        let placed = PlacedDevice {
            id,
            article: tpl.article.clone(),
            brand: tpl.brand.clone(),
            name: tpl.name.clone(),
            category: tpl.category,
            width_half_modules: tpl.width_half_modules,
            width_mm: tpl.width_mm,
            height_mm: tpl.height_mm,
            designation,
            rating: tpl.default_rating.clone(),
            poles: tpl.poles.clone(),
            room: String::new(),
            load_label: String::new(),
            cable: String::new(),
            note: String::new(),
            parent_id: None,
            reserve_parent_id: None,
            group_no: String::new(),
            power_kw: 0.0,
            cos_phi: 0.95,
            phase: "L1".to_string(),
            cable_len_m: 0.0,
        };

        let list = self.terminal_bar_devices_mut(bar);
        let pos = insert_idx.unwrap_or(list.len()).min(list.len());
        list.insert(pos, placed);
        self.active_terminal_bar = bar;
        self.selected_device_id = Some(id);
        self.selected_wire_id = None;
        self.status_message = format!("Додано клемник {} ({}).", tpl.article, bar.label_uk());
        Some(id)
    }

    fn move_terminal_to(&mut self, id: u64, target_bar: TerminalBarPos, mut insert_idx: usize) {
        let Some((src_bar, src_idx)) = self.find_terminal_location(id) else {
            return;
        };

        if src_bar == target_bar {
            if src_idx < insert_idx {
                insert_idx -= 1;
            }
            if src_idx == insert_idx {
                return;
            }
            self.push_undo_snapshot();
            let list = self.terminal_bar_devices_mut(src_bar);
            let dev = list.remove(src_idx);
            let len = list.len();
            list.insert(insert_idx.min(len), dev);
            self.active_terminal_bar = target_bar;
            return;
        }

        let enc = self.current_enclosure().clone();
        let max_mm = enc.rail_width_mm().max(270.0);
        let dev_mm = self.terminal_bar_devices(src_bar)[src_idx].physical_width_mm();
        let target_used = self.terminal_bar_used_mm(target_bar);
        if target_used + dev_mm > max_mm + 0.1 {
            self.status_message = format!("На «{}» немає вільного місця.", target_bar.label_uk());
            return;
        }

        self.push_undo_snapshot();
        let dev = self.terminal_bar_devices_mut(src_bar).remove(src_idx);
        let desig = dev.designation.clone();
        let list = self.terminal_bar_devices_mut(target_bar);
        let len = list.len();
        list.insert(insert_idx.min(len), dev);
        self.active_terminal_bar = target_bar;
        self.status_message = format!("Перенесено {} на «{}».", desig, target_bar.label_uk());
    }


    fn duplicate_selected(&mut self) {
        let Some(id) = self.selected_device_id else {
            return;
        };
        if let Some((bar, t_idx)) = self.find_terminal_location(id) {
            let enc = self.current_enclosure().clone();
            let orig = self.terminal_bar_devices(bar)[t_idx].clone();
            let max_mm = enc.rail_width_mm().max(270.0);
            let used_mm = self.terminal_bar_used_mm(bar);
            let need_mm = orig.physical_width_mm();
            if used_mm + need_mm > max_mm + 0.1 {
                self.status_message = format!("На «{}» немає місця для дублювання.", bar.label_uk());
                return;
            }
            self.push_undo_snapshot();
            let prefix: String = orig.designation.chars().take_while(|c| !c.is_ascii_digit()).collect();
            let prefix_str = if prefix.trim().is_empty() { "XN" } else { prefix.trim() };
            let new_id = self.project.next_device_id;
            self.project.next_device_id += 1;
            let new_desig = self.project.next_designation(prefix_str);
            let mut dup = orig.clone();
            dup.id = new_id;
            dup.designation = new_desig.clone();
            self.terminal_bar_devices_mut(bar).insert(t_idx + 1, dup);
            self.selected_device_id = Some(new_id);
            self.selected_wire_id = None;
            self.active_terminal_bar = bar;
            self.status_message = format!("Здубльовано {} → {}.", orig.designation, new_desig);
            return;
        }
        let Some((r_idx, d_idx)) = self.find_device_location(id) else {
            return;
        };
        let enc = self.current_enclosure().clone();
        let orig = self.project.rows[r_idx].devices[d_idx].clone();
        let max_mm = enc.rail_width_mm();
        let used_mm = self.project.rows[r_idx].used_width_mm();
        let need_mm = orig.physical_width_mm();

        if used_mm + need_mm > max_mm + 0.1 {
            self.status_message = format!(
                "Не вистачає місця ({}) для дублювання: потрібно {:.0} мм, вільно {:.0} мм.",
                enc.rail_label(r_idx),
                need_mm,
                (max_mm - used_mm).max(0.0)
            );
            return;
        }

        self.push_undo_snapshot();
        let prefix: String = orig
            .designation
            .chars()
            .take_while(|c| !c.is_ascii_digit())
            .collect();
        let prefix_str = if prefix.trim().is_empty() { "QF" } else { prefix.trim() };

        let new_id = self.project.next_device_id;
        self.project.next_device_id += 1;
        let new_desig = self.project.next_designation(prefix_str);

        let mut dup = orig.clone();
        dup.id = new_id;
        dup.designation = new_desig.clone();

        self.project.rows[r_idx].devices.insert(d_idx + 1, dup);
        self.selected_device_id = Some(new_id);
        self.selected_wire_id = None;
        self.active_row = r_idx;
        self.status_message = format!("Здубльовано {} → {}.", orig.designation, new_desig);
    }

    fn find_device_mut(&mut self, id: u64) -> Option<&mut PlacedDevice> {
        for row in &mut self.project.rows {
            if let Some(dev) = row.devices.iter_mut().find(|d| d.id == id) {
                return Some(dev);
            }
        }
        if let Some(dev) = self.project.top_terminals.iter_mut().find(|d| d.id == id) {
            return Some(dev);
        }
        if let Some(dev) = self.project.bottom_terminals.iter_mut().find(|d| d.id == id) {
            return Some(dev);
        }
        None
    }

    fn find_device_location(&self, id: u64) -> Option<(usize, usize)> {
        for (r_idx, row) in self.project.rows.iter().enumerate() {
            if let Some(d_idx) = row.devices.iter().position(|d| d.id == id) {
                return Some((r_idx, d_idx));
            }
        }
        None
    }

    fn move_selected_horizontal(&mut self, delta: isize) {
        let Some(id) = self.selected_device_id else {
            return;
        };
        if let Some((bar, t_idx)) = self.find_terminal_location(id) {
            let target = t_idx as isize + delta;
            let len = self.terminal_bar_devices(bar).len();
            if target >= 0 && (target as usize) < len {
                self.push_undo_snapshot();
                self.terminal_bar_devices_mut(bar).swap(t_idx, target as usize);
            }
            return;
        }
        let Some((r_idx, d_idx)) = self.find_device_location(id) else {
            return;
        };
        let target = d_idx as isize + delta;
        let len = self.project.rows[r_idx].devices.len();
        if target >= 0 && (target as usize) < len {
            self.push_undo_snapshot();
            self.project.rows[r_idx].devices.swap(d_idx, target as usize);
        }
    }

    fn move_selected_to_row(&mut self, target_row: usize) {
        let Some(id) = self.selected_device_id else {
            return;
        };
        let Some((r_idx, d_idx)) = self.find_device_location(id) else {
            return;
        };
        if r_idx == target_row || target_row >= self.project.rows.len() {
            return;
        }

        let enc = self.current_enclosure().clone();
        let dev_mm = self.project.rows[r_idx].devices[d_idx].physical_width_mm();
        let max_mm = enc.rail_width_mm();
        let target_used = self.project.rows[target_row].used_width_mm();

        if target_used + dev_mm > max_mm + 0.1 {
            self.status_message = format!(
                "У «{}» немає вільного місця.",
                enc.rail_label(target_row)
            );
            return;
        }

        self.push_undo_snapshot();
        let dev = self.project.rows[r_idx].devices.remove(d_idx);
        self.project.rows[target_row].devices.push(dev);
        self.active_row = target_row;
    }

    /// Перетаскивает аппарат `id` в указанную рейку и позицию `insert_idx` (внутри рейки или между рейками).
    fn move_device_to(&mut self, id: u64, target_rail: usize, mut insert_idx: usize) {
        let Some((src_rail, src_idx)) = self.find_device_location(id) else {
            return;
        };
        if target_rail >= self.project.rows.len() {
            return;
        }

        if src_rail == target_rail {
            if src_idx < insert_idx {
                insert_idx -= 1;
            }
            if src_idx == insert_idx {
                return;
            }
            self.push_undo_snapshot();
            let dev = self.project.rows[src_rail].devices.remove(src_idx);
            let len = self.project.rows[target_rail].devices.len();
            self.project.rows[target_rail]
                .devices
                .insert(insert_idx.min(len), dev);
            self.active_row = target_rail;
            return;
        }

        let enc = self.current_enclosure().clone();
        let dev_mm = self.project.rows[src_rail].devices[src_idx].physical_width_mm();
        let max_mm = enc.rail_width_mm();
        let target_used = self.project.rows[target_rail].used_width_mm();

        if target_used + dev_mm > max_mm + 0.1 {
            self.status_message = format!(
                "У «{}» немає вільного місця для перенесення.",
                enc.rail_label(target_rail)
            );
            return;
        }

        self.push_undo_snapshot();
        let dev = self.project.rows[src_rail].devices.remove(src_idx);
        let len = self.project.rows[target_rail].devices.len();
        let desig = dev.designation.clone();
        self.project.rows[target_rail]
            .devices
            .insert(insert_idx.min(len), dev);
        self.active_row = target_rail;
        self.status_message = format!("Перенесено {} у «{}».", desig, enc.rail_label(target_rail));
    }

    fn delete_selected(&mut self) {
        let Some(id) = self.selected_device_id else {
            return;
        };
        if let Some((r_idx, d_idx)) = self.find_device_location(id) {
            self.push_undo_snapshot();
            let removed = self.project.rows[r_idx].devices.remove(d_idx);
            for row in &mut self.project.rows {
                for dev in &mut row.devices {
                    if dev.parent_id == Some(removed.id) {
                        dev.parent_id = removed.parent_id;
                    }
                    if dev.reserve_parent_id == Some(removed.id) {
                        dev.reserve_parent_id = None;
                    }
                }
            }
            self.project
                .wires
                .retain(|w| w.from.device_id != removed.id && w.to.device_id != removed.id);
            if self.wiring_start.map(|t| t.device_id) == Some(removed.id) {
                self.wiring_start = None;
            }
            self.selected_device_id = None;
            self.status_message = format!("Видалено {} ({}).", removed.designation, removed.article);
        } else if let Some((bar, t_idx)) = self.find_terminal_location(id) {
            self.push_undo_snapshot();
            let removed = self.terminal_bar_devices_mut(bar).remove(t_idx);
            self.project
                .wires
                .retain(|w| w.from.device_id != removed.id && w.to.device_id != removed.id);
            if self.wiring_start.map(|t| t.device_id) == Some(removed.id) {
                self.wiring_start = None;
            }
            self.selected_device_id = None;
            self.status_message = format!("Видалено клемник {} ({}).", removed.designation, removed.article);
        }
    }

    fn delete_selected_wire(&mut self) {
        let Some(wid) = self.selected_wire_id else {
            return;
        };
        if self.project.wires.iter().any(|w| w.id == wid) {
            self.push_undo_snapshot();
        }
        let before = self.project.wires.len();
        self.project.wires.retain(|w| w.id != wid);
        if self.project.wires.len() < before {
            self.selected_wire_id = None;
            self.status_message = "Провід видалено.".to_string();
        }
    }

    fn delete_selected_busbar(&mut self) {
        let Some(bid) = self.selected_busbar_id else {
            return;
        };
        self.push_undo_snapshot();
        self.project.busbars.retain(|b| b.id != bid);
        self.selected_busbar_id = None;
        self.status_message = "Фазну шину видалено.".to_string();
    }

    fn describe_terminal(&self, t: TerminalRef) -> String {
        let des = self
            .project
            .all_devices()
            .into_iter()
            .find(|d| d.id == t.device_id)
            .map(|d| d.designation.as_str())
            .unwrap_or("?");
        format!("{} ({} #{})", des, t.side.label_ru(), t.index + 1)
    }

    /// Рисует одну DIN-рейку внутри своей секции.
    fn draw_din_rail(
        &mut self,
        ui: &mut egui::Ui,
        enc: &EnclosurePreset,
        rail_idx: usize,
        px_per_mm: f32,
        rail_height_px: f32,
        geom: &mut WiringGeometry,
    ) {
        let rail_width_px = enc.rail_width_mm() * px_per_mm;
        let is_active = self.active_row == rail_idx;
        let used_mm = self.project.rows[rail_idx].used_width_mm();

        ui.horizontal(|ui| {
            let label = format!(
                "{}  ({:.1} / {} М • {:.0} мм)",
                enc.rail_label(rail_idx),
                used_mm / 18.0,
                enc.modules_per_row,
                used_mm
            );
            if ui.selectable_label(is_active, label).clicked() {
                self.active_row = rail_idx;
            }
        });

        let (rail_rect, rail_resp) = ui.allocate_exact_size(
            egui::vec2(rail_width_px + 16.0, rail_height_px),
            egui::Sense::click(),
        );
        geom.rail_rects.insert(rail_idx, rail_rect);
        if rail_resp.clicked() {
            self.active_row = rail_idx;
        }

        let painter = ui.painter_at(rail_rect);

        let pointer_pos = ui.ctx().pointer_interact_pos();
        let dragging_is_terminal = self
            .dragging_catalog_item
            .as_ref()
            .map(|t| t.is_terminal_bar_device())
            .unwrap_or(false)
            || self
                .dragging_device_id
                .and_then(|id| self.find_terminal_location(id))
                .is_some();
        let is_any_drag = !dragging_is_terminal
            && (self.dragging_device_id.is_some() || self.dragging_catalog_item.is_some());
        let is_drag_hover = is_any_drag
            && pointer_pos.map(|p| rail_rect.expand2(egui::vec2(4.0, 8.0)).contains(p)).unwrap_or(false);

        let drag_fits_here = if let Some(drag_id) = self.dragging_device_id {
            if let Some((src_r, src_d)) = self.find_device_location(drag_id) {
                if src_r == rail_idx {
                    true
                } else {
                    let need_mm = self.project.rows[src_r].devices[src_d].physical_width_mm();
                    used_mm + need_mm <= enc.rail_width_mm() + 0.1
                }
            } else {
                false
            }
        } else if let Some(ref tpl) = self.dragging_catalog_item {
            used_mm + tpl.physical_width_mm() <= enc.rail_width_mm() + 0.1
        } else {
            true
        };

        let frame_border = if is_drag_hover {
            if drag_fits_here {
                egui::Color32::from_rgb(16, 185, 129)
            } else {
                egui::Color32::from_rgb(220, 38, 38)
            }
        } else if is_active {
            egui::Color32::from_rgb(37, 99, 235)
        } else {
            egui::Color32::from_rgb(148, 163, 184)
        };
        painter.rect_filled(rail_rect, 6.0_f32, egui::Color32::from_rgb(241, 245, 249));
        painter.rect_stroke(rail_rect, 6.0_f32, egui::Stroke::new(2.0_f32, frame_border));

        // Оцинкованная перфорированная DIN-рейка
        draw_din_rail_metal(&painter, rail_rect);

        // Деления модулей
        let start_x = rail_rect.left() + 8.0;
        for m in 0..=enc.modules_per_row {
            let x = start_x + m as f32 * 18.0 * px_per_mm;
            painter.line_segment(
                [
                    egui::pos2(x, rail_rect.top() + 8.0),
                    egui::pos2(x, rail_rect.bottom() - 8.0),
                ],
                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(226, 232, 240)),
            );
        }

        // Отрисовка установленных аппаратов + расчет позиции вставки при перетаскивании мышкой
        let mut cursor_x = start_x;
        let devices_snapshot = self.project.rows[rail_idx].devices.clone();
        let mut slot_xs: Vec<f32> = Vec::with_capacity(devices_snapshot.len() + 1);
        let mut mid_xs: Vec<f32> = Vec::with_capacity(devices_snapshot.len());
        slot_xs.push(start_x);

        for dev in &devices_snapshot {
            // Честный масштаб 1:1 по обеим осям (X и Y используют один и тот же px_per_mm!)
            let w = dev.physical_width_mm() * px_per_mm;
            let dev_h = (dev.height_mm * px_per_mm).min(rail_height_px - 6.0);
            let top_y = rail_rect.center().y - dev_h / 2.0;
            let dev_rect = egui::Rect::from_min_size(
                egui::pos2(cursor_x + 0.75, top_y),
                egui::vec2((w - 1.5).max(12.0), dev_h),
            );

            collect_device_terminals(geom, dev, rail_idx, dev_rect);

            if !self.wiring_mode {
                let dev_resp = ui.interact(
                    dev_rect,
                    egui::Id::new(("dev_rect", dev.id)),
                    egui::Sense::click_and_drag(),
                );
                if dev_resp.clicked() {
                    self.selected_device_id = Some(dev.id);
                    self.selected_wire_id = None;
                    self.selected_busbar_id = None;
                    self.active_row = rail_idx;
                }
                if dev_resp.drag_started() {
                    self.dragging_device_id = Some(dev.id);
                    self.selected_device_id = Some(dev.id);
                    self.selected_wire_id = None;
                    self.active_row = rail_idx;
                }
                if dev_resp.hovered() && self.dragging_device_id.is_none() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
            }

            let is_selected = self.selected_device_id == Some(dev.id);
            draw_device_front(&painter, dev_rect, dev, is_selected);

            // Приглушаем исходное место перетаскиваемого модуля
            if self.dragging_device_id == Some(dev.id) {
                painter.rect_filled(
                    dev_rect,
                    3.0_f32,
                    egui::Color32::from_rgba_unmultiplied(241, 245, 249, 150),
                );
            }

            mid_xs.push(cursor_x + w * 0.5);
            cursor_x += w;
            slot_xs.push(cursor_x);
        }
        geom.rail_seams.insert(rail_idx, slot_xs.clone());

        // Если мышь с перетаскиваемым модулем над этой рейкой — рисуем синий маркер вставки
        if is_drag_hover {
            if let Some(pos) = pointer_pos {
                let insert_idx = mid_xs
                    .iter()
                    .position(|&mx| pos.x < mx)
                    .unwrap_or(devices_snapshot.len());
                self.drop_target = Some((rail_idx, insert_idx));
                self.drop_can_fit = drag_fits_here;

                let bar_x = slot_xs[insert_idx];
                let bar_top = rail_rect.top() + 6.0;
                let bar_bot = rail_rect.bottom() - 6.0;
                let bar_col = if drag_fits_here {
                    egui::Color32::from_rgb(37, 99, 235)
                } else {
                    egui::Color32::from_rgb(220, 38, 38)
                };
                painter.line_segment(
                    [egui::pos2(bar_x, bar_top), egui::pos2(bar_x, bar_bot)],
                    egui::Stroke::new(3.5_f32, bar_col),
                );
                painter.circle_filled(egui::pos2(bar_x, bar_top), 4.0_f32, bar_col);
                painter.circle_filled(egui::pos2(bar_x, bar_bot), 4.0_f32, bar_col);
            }
        }
    }


    /// Отрисовывает верхнюю или нижнюю клеммную планку Hager VZ463 (вне DIN-реек) с блоками QuickConnect.
    fn draw_terminal_bar(
        &mut self,
        ui: &mut egui::Ui,
        enc: &EnclosurePreset,
        bar: TerminalBarPos,
        px_per_mm: f32,
        wiring_geom: &mut WiringGeometry,
    ) {
        let max_mm = enc.rail_width_mm().max(270.0);
        let used_mm = self.terminal_bar_used_mm(bar);
        let bar_w = (max_mm * px_per_mm).max(260.0);
        let devices_snapshot = self.terminal_bar_devices(bar).clone();
        let bar_h = if devices_snapshot.is_empty() {
            (22.0_f32 * px_per_mm).clamp(28.0, 38.0)
        } else {
            (34.0_f32 * px_per_mm).clamp(44.0, 62.0)
        };
        let is_active = self.active_terminal_bar == bar;
        let is_top = bar == TerminalBarPos::Top;

        ui.horizontal(|ui| {
            let lbl = if is_active {
                egui::RichText::new(format!("▶ {}", bar.label_uk())).strong()
            } else {
                egui::RichText::new(bar.label_uk()).color(egui::Color32::from_rgb(71, 85, 105))
            };
            if ui.selectable_label(is_active, lbl).clicked() {
                self.active_terminal_bar = bar;
            }
            ui.small(format!(
                "{:.0} / {:.0} мм • {} клем.",
                used_mm,
                max_mm,
                devices_snapshot.len()
            ));
        });

        let (bar_rect, bar_resp) =
            ui.allocate_exact_size(egui::vec2(bar_w, bar_h), egui::Sense::click());
        if bar_resp.clicked() {
            self.active_terminal_bar = bar;
        }
        let painter = ui.painter_at(bar_rect);

        let pointer_pos = ui.ctx().pointer_interact_pos();
        let dragging_is_terminal = self
            .dragging_catalog_item
            .as_ref()
            .map(|t| t.is_terminal_bar_device())
            .unwrap_or(false)
            || self
                .dragging_device_id
                .and_then(|id| self.find_terminal_location(id))
                .is_some();
        let is_drag_hover = dragging_is_terminal
            && pointer_pos
                .map(|p| bar_rect.expand2(egui::vec2(6.0, 10.0)).contains(p))
                .unwrap_or(false);

        let drag_fits_here = if let Some(drag_id) = self.dragging_device_id {
            if let Some((src_bar, src_idx)) = self.find_terminal_location(drag_id) {
                if src_bar == bar {
                    true
                } else {
                    let need_mm = self.terminal_bar_devices(src_bar)[src_idx].physical_width_mm();
                    used_mm + need_mm <= max_mm + 0.1
                }
            } else {
                false
            }
        } else if let Some(ref tpl) = self.dragging_catalog_item {
            tpl.is_terminal_bar_device() && (used_mm + tpl.physical_width_mm() <= max_mm + 0.1)
        } else {
            true
        };

        // Чёрный несущий держатель VZ463 (RAL 9005) с рёбрами жёсткости
        let border_col = if is_drag_hover {
            if drag_fits_here {
                egui::Color32::from_rgb(16, 185, 129)
            } else {
                egui::Color32::from_rgb(220, 38, 38)
            }
        } else if is_active {
            egui::Color32::from_rgb(37, 99, 235)
        } else {
            egui::Color32::from_rgb(51, 65, 85)
        };

        // Светлая монтажная ниша щита (в едином стиле с DIN-рейками)
        painter.rect_filled(bar_rect, 4.0_f32, egui::Color32::from_rgb(245, 247, 250));
        painter.rect_stroke(
            bar_rect,
            4.0_f32,
            egui::Stroke::new(
                if is_active || is_drag_hover { 1.8_f32 } else { 0.9_f32 },
                if is_active || is_drag_hover { border_col } else { egui::Color32::from_rgb(203, 213, 225) },
            ),
        );
        // Узкая чёрная несущая планка VZ463 по центру ниши (как в реальном Hager Volta)
        let rail_strip_h = (bar_h * 0.42).clamp(12.0, 22.0);
        let carrier_rect = egui::Rect::from_center_size(
            bar_rect.center(),
            egui::vec2((bar_rect.width() - 10.0).max(40.0), rail_strip_h),
        );
        painter.rect_filled(carrier_rect, 2.5_f32, egui::Color32::from_rgb(28, 32, 38));
        // Боковые защёлки держателя VZ463
        let clip_w = 10.0_f32;
        painter.rect_filled(
            egui::Rect::from_min_size(carrier_rect.min - egui::vec2(2.0, 2.0), egui::vec2(clip_w, rail_strip_h + 4.0)),
            2.0_f32,
            egui::Color32::from_rgb(45, 52, 62),
        );
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(carrier_rect.right() - clip_w + 2.0, carrier_rect.top() - 2.0),
                egui::vec2(clip_w, rail_strip_h + 4.0),
            ),
            2.0_f32,
            egui::Color32::from_rgb(45, 52, 62),
        );

        let v_rail = bar.virtual_rail_idx();
        wiring_geom.rail_rects.insert(v_rail, bar_rect);

        let mut cursor_x = bar_rect.left() + 18.0;
        let mut slot_xs: Vec<f32> = Vec::with_capacity(devices_snapshot.len() + 1);
        let mut mid_xs: Vec<f32> = Vec::with_capacity(devices_snapshot.len());
        let mut seams: Vec<f32> = vec![bar_rect.left() + 4.0];

        if devices_snapshot.is_empty() {
            painter.text(
                bar_rect.center(),
                egui::Align2::CENTER_CENTER,
                "Перетягніть сюди N / PE / L клемник QuickConnect або натисніть «+»",
                egui::FontId::proportional(10.5),
                egui::Color32::from_rgb(148, 163, 184),
            );
            slot_xs.push(cursor_x);
        } else {
            let block_h = (31.0_f32 * px_per_mm).clamp(36.0, bar_h - 4.0);
            let block_top = bar_rect.center().y - block_h * 0.5;
            for dev in &devices_snapshot {
                slot_xs.push(cursor_x);
                let w = (dev.physical_width_mm() * px_per_mm).max(30.0);
                let dev_rect = egui::Rect::from_min_size(
                    egui::pos2(cursor_x, block_top),
                    egui::vec2(w, block_h),
                );
                mid_xs.push(dev_rect.center().x);

                let is_selected = self.selected_device_id == Some(dev.id);
                let is_being_dragged = self.dragging_device_id == Some(dev.id);

                draw_hager_quickconnect(&painter, dev_rect, dev, is_selected, is_top);
                if is_being_dragged {
                    painter.rect_filled(
                        dev_rect,
                        3.0_f32,
                        egui::Color32::from_rgba_unmultiplied(37, 99, 235, 70),
                    );
                }

                collect_terminal_bar_terminals(dev, dev_rect, v_rail, is_top, wiring_geom);

                let resp = ui.interact(
                    dev_rect,
                    egui::Id::new(("tbar_dev", dev.id)),
                    egui::Sense::click_and_drag(),
                );
                if resp.clicked() {
                    self.selected_device_id = Some(dev.id);
                    self.selected_wire_id = None;
                    self.active_terminal_bar = bar;
                }
                if !self.wiring_mode && resp.drag_started() {
                    self.selected_device_id = Some(dev.id);
                    self.selected_wire_id = None;
                    self.active_terminal_bar = bar;
                    self.dragging_device_id = Some(dev.id);
                }
                if !self.wiring_mode
                    && resp.hovered()
                    && self.dragging_device_id.is_none()
                    && self.dragging_catalog_item.is_none()
                {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }

                let tip = format!(
                    "{} ({}) — {}
{} | {:.0} мм",
                    dev.designation,
                    dev.article,
                    dev.name,
                    dev.rating,
                    dev.physical_width_mm()
                );
                resp.on_hover_text(tip);

                cursor_x += w + 1.5;
                seams.push(cursor_x - 0.75);
            }
            slot_xs.push(cursor_x);
        }
        wiring_geom.rail_seams.insert(v_rail, seams);

        // Индикатор места вставки при Drag & Drop клеммника
        if is_drag_hover {
            if let Some(pos) = pointer_pos {
                let insert_idx = mid_xs
                    .iter()
                    .position(|&mx| pos.x < mx)
                    .unwrap_or(devices_snapshot.len());
                self.terminal_drop_target = Some((bar, insert_idx));
                self.terminal_drop_can_fit = drag_fits_here;

                let bar_x = slot_xs.get(insert_idx).copied().unwrap_or(cursor_x);
                let bar_col = if drag_fits_here {
                    egui::Color32::from_rgb(56, 189, 248)
                } else {
                    egui::Color32::from_rgb(239, 68, 68)
                };
                painter.line_segment(
                    [
                        egui::pos2(bar_x, bar_rect.top() + 3.0),
                        egui::pos2(bar_x, bar_rect.bottom() - 3.0),
                    ],
                    egui::Stroke::new(3.5_f32, bar_col),
                );
            }
        }
    }

    /// Рисует монтажные провода, интерактивные клеммы и поддерживает перетаскивание участков провода мышкой.
    fn draw_wires_overlay(&mut self, ui: &mut egui::Ui, geom: &WiringGeometry) {
        if !self.show_wires && !self.wiring_mode {
            self.dragging_wire = None;
            return;
        }

        let painter = ui.painter();
        let px_per_mm = self.px_per_mm;
        let pointer_pos = ui.ctx().pointer_hover_pos();
        let primary_pressed = ui.ctx().input(|i| i.pointer.primary_pressed());
        let primary_down = ui.ctx().input(|i| i.pointer.primary_down());
        let pointer_delta = ui.ctx().input(|i| i.pointer.delta());
        let secondary_clicked = ui.ctx().input(|i| i.pointer.secondary_clicked());

        if self.wiring_mode && secondary_clicked && self.wiring_start.is_some() {
            self.wiring_start = None;
            self.status_message = "Прокладання проводу скасовано.".to_string();
        }

        // Активное перетаскивание сегмента провода мышкой
        if let Some((drag_wid, axis)) = self.dragging_wire {
            if primary_down {
                ui.ctx().set_cursor_icon(match axis {
                    WireDragAxis::Horizontal1 | WireDragAxis::Horizontal2 => {
                        egui::CursorIcon::ResizeVertical
                    }
                    WireDragAxis::Vertical => egui::CursorIcon::ResizeHorizontal,
                });
                if let Some(w) = self.project.wires.iter_mut().find(|w| w.id == drag_wid) {
                    let dx_mm = pointer_delta.x / px_per_mm;
                    let dy_mm = pointer_delta.y / px_per_mm;
                    match axis {
                        WireDragAxis::Horizontal1 => {
                            w.offset_y1_mm = (w.offset_y1_mm + dy_mm).clamp(-140.0, 140.0);
                        }
                        WireDragAxis::Vertical => {
                            w.offset_x_mm = (w.offset_x_mm + dx_mm).clamp(-360.0, 360.0);
                        }
                        WireDragAxis::Horizontal2 => {
                            w.offset_y2_mm = (w.offset_y2_mm + dy_mm).clamp(-140.0, 140.0);
                        }
                    }
                }
            } else {
                self.dragging_wire = None;
            }
        }

        // 0. Отрисовка установленных фазных шин-гребёнок Hager KDN (1P / 2P / 3P)
        let busbars_snapshot = self.project.busbars.clone();
        let mut hovered_busbar: Option<u64> = None;
        for b in &busbars_snapshot {
            if let Some(&rail_rect) = geom.rail_rects.get(&b.rail_idx) {
                let rect = comb_busbar_rect(rail_rect, b.side, b.poles, b.start_mm, b.length_mm, px_per_mm);
                let is_hov = self.dragging_wire.is_none()
                    && pointer_pos.map(|mp| rect.expand(2.0).contains(mp)).unwrap_or(false);
                if is_hov {
                    hovered_busbar = Some(b.id);
                }
                let is_sel = self.selected_busbar_id == Some(b.id);
                draw_comb_busbar(
                    painter,
                    rail_rect,
                    b.side,
                    b.poles,
                    b.start_mm,
                    b.length_mm,
                    px_per_mm,
                    is_sel,
                    is_hov,
                    false,
                );
            }
        }

        // 1. Отрисовка всех сохраненных проводов + определение наведения на сегмент
        let wires_snapshot = self.project.wires.clone();
        let mut hovered_wire: Option<(u64, Option<WireDragAxis>)> = None;
        let mut best_dist = 8.0_f32;
        let mut routed: Vec<(WireConnection, Vec<egui::Pos2>)> =
            Vec::with_capacity(wires_snapshot.len());

        for w in wires_snapshot {
            if let (Some(&p1), Some(&p2)) =
                (geom.terminals.get(&w.from), geom.terminals.get(&w.to))
            {
                let pts = route_wire_points(p1, p2, &w, px_per_mm, geom);
                if self.dragging_wire.is_none() {
                    if let Some(mp) = pointer_pos {
                        let (d, axis) = hit_test_wire_polyline(mp, &pts);
                        if d < best_dist {
                            best_dist = d;
                            hovered_wire = Some((w.id, axis));
                        }
                    }
                }
                routed.push((w, pts));
            }
        }

        let hovered_wid = hovered_wire.map(|(id, _)| id);

        for (w, pts) in &routed {
            let is_sel = self.selected_wire_id == Some(w.id);
            let is_hov = hovered_wid == Some(w.id);
            if !is_sel && !is_hov {
                draw_wire_polyline(painter, pts, w.color, false, false, None);
            }
        }
        for (w, pts) in &routed {
            let is_sel = self.selected_wire_id == Some(w.id);
            let is_hov = hovered_wid == Some(w.id);
            if is_sel || is_hov {
                let badge = if !w.label.is_empty() {
                    format!("{} • {}", w.color.short_label(), w.label)
                } else {
                    w.color.short_label().to_string()
                };
                draw_wire_polyline(painter, pts, w.color, is_sel, is_hov, Some(&badge));
            }
        }

        // 2. В режиме «Провода (монтаж)» показываем кликабельные клеммы и превью нового провода
        let mut clicked_terminal: Option<TerminalRef> = None;
        let mut any_terminal_hovered = false;
        if self.wiring_mode {
            if let (Some(start_ref), Some(mp)) = (self.wiring_start, pointer_pos) {
                if let Some(&p1) = geom.terminals.get(&start_ref) {
                    if let Some(poles) = self.active_busbar_poles {
                        if let Some(&ridx) = geom.device_rail.get(&start_ref.device_id) {
                            if let Some(&rail_rect) = geom.rail_rects.get(&ridx) {
                                let origin_x = rail_rect.left() + 8.0;
                                let min_x = p1.x.min(mp.x);
                                let max_x = p1.x.max(mp.x);
                                let start_mm = ((min_x - origin_x) / px_per_mm - 9.0).max(0.0);
                                let end_mm = ((max_x - origin_x) / px_per_mm + 9.0).max(start_mm + 18.0);
                                draw_comb_busbar(
                                    painter,
                                    rail_rect,
                                    start_ref.side,
                                    poles,
                                    start_mm,
                                    (end_mm - start_mm).max(18.0),
                                    px_per_mm,
                                    false,
                                    true,
                                    true,
                                );
                            }
                        }
                    } else {
                        let preview_pts = route_preview_points(p1, start_ref, mp, geom);
                        draw_wire_polyline(
                            painter,
                            &preview_pts,
                            self.active_wire_color,
                            false,
                            true,
                            Some(self.active_wire_color.short_label()),
                        );
                    }
                }
            }

            let active_col = wire_color32(self.active_wire_color);
            for (&tref, &pos) in &geom.terminals {
                let term_rect = egui::Rect::from_center_size(pos, egui::vec2(13.0, 13.0));
                let resp = ui.interact(
                    term_rect,
                    egui::Id::new(("wire_term", tref.device_id, tref.side as u8, tref.index)),
                    egui::Sense::click(),
                );
                let is_start = self.wiring_start == Some(tref);
                let is_hov = resp.hovered() && self.dragging_wire.is_none();
                if is_hov {
                    any_terminal_hovered = true;
                }

                if is_start {
                    painter.circle_filled(pos, 6.2_f32, active_col);
                    painter.circle_stroke(
                        pos,
                        6.2_f32,
                        egui::Stroke::new(2.0_f32, egui::Color32::WHITE),
                    );
                } else if is_hov {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                    painter.circle_filled(pos, 5.8_f32, active_col);
                    painter.circle_stroke(
                        pos,
                        5.8_f32,
                        egui::Stroke::new(1.8_f32, egui::Color32::WHITE),
                    );
                    if let Some(lbl) = geom.terminal_labels.get(&tref) {
                        let tw = (lbl.chars().count() as f32 * 6.0 + 12.0).clamp(64.0, 180.0);
                        let tip = egui::Rect::from_center_size(
                            pos + egui::vec2(0.0, -16.0),
                            egui::vec2(tw, 17.0),
                        );
                        painter.rect_filled(tip, 4.0_f32, egui::Color32::from_rgb(15, 23, 42));
                        painter.text(
                            tip.center(),
                            egui::Align2::CENTER_CENTER,
                            lbl,
                            egui::FontId::proportional(9.5),
                            egui::Color32::WHITE,
                        );
                    }
                } else {
                    painter.circle_filled(
                        pos,
                        4.0_f32,
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 210),
                    );
                    painter.circle_stroke(
                        pos,
                        4.0_f32,
                        egui::Stroke::new(1.3_f32, egui::Color32::from_rgb(37, 99, 235)),
                    );
                }

                if resp.clicked() && self.dragging_wire.is_none() {
                    clicked_terminal = Some(tref);
                }
            }
        }

        // Подсказываем курсором ↕ / ↔, что сегмент провода можно потянуть мышкой
        if self.dragging_wire.is_none() && self.wiring_start.is_none() && !any_terminal_hovered {
            if let Some((_, Some(axis))) = hovered_wire {
                ui.ctx().set_cursor_icon(match axis {
                    WireDragAxis::Horizontal1 | WireDragAxis::Horizontal2 => {
                        egui::CursorIcon::ResizeVertical
                    }
                    WireDragAxis::Vertical => egui::CursorIcon::ResizeHorizontal,
                });
            }
        }

        // 3. Обработка клика по клемме (создание провода или фазной шины) или выбора шины/провода
        if let Some(tref) = clicked_terminal {
            if let Some(poles) = self.active_busbar_poles {
                match self.wiring_start {
                    None => {
                        let ridx = geom.device_rail.get(&tref.device_id).copied();
                        if ridx.map(|r| r >= 1000).unwrap_or(true) {
                            self.status_message = "Фазна шина-гребінка встановлюється на клеми апаратів DIN-рейки.".to_string();
                        } else {
                            self.wiring_start = Some(tref);
                            self.selected_wire_id = None;
                            self.selected_busbar_id = None;
                            self.status_message = format!(
                                "Шина {}: початок {}. Клікни останню клему на тій же рейці (Esc — скасувати).",
                                poles.short_label(),
                                self.describe_terminal(tref)
                            );
                        }
                    }
                    Some(start) => {
                        if start == tref {
                            self.wiring_start = None;
                            self.status_message = "Встановлення шини скасовано.".to_string();
                        } else {
                            let r1 = geom.device_rail.get(&start.device_id).copied();
                            let r2 = geom.device_rail.get(&tref.device_id).copied();
                            if r1 != r2 || r1.map(|r| r >= 1000).unwrap_or(true) {
                                self.status_message = "Обидві клеми шини мають бути на одній DIN-рейці.".to_string();
                            } else if start.side != tref.side {
                                self.status_message = "Обидві клеми шини мають бути з одного боку (обидві знизу або обидві зверху).".to_string();
                            } else if let (Some(rail_idx), Some(&p1), Some(&p2)) = (
                                r1,
                                geom.terminals.get(&start),
                                geom.terminals.get(&tref),
                            ) {
                                if let Some(&rail_rect) = geom.rail_rects.get(&rail_idx) {
                                    let origin_x = rail_rect.left() + 8.0;
                                    let min_x = p1.x.min(p2.x);
                                    let max_x = p1.x.max(p2.x);
                                    let start_mm = (((min_x - origin_x) / px_per_mm - 9.0).max(0.0) * 2.0).round() / 2.0;
                                    let end_mm = (((max_x - origin_x) / px_per_mm + 9.0).max(start_mm + 18.0) * 2.0).round() / 2.0;
                                    let length_mm = (end_mm - start_mm).max(18.0);
                                    self.push_undo_snapshot();
                                    let bid = self.project.next_busbar_id;
                                    self.project.next_busbar_id += 1;
                                    self.project.busbars.push(CombBusbar {
                                        id: bid,
                                        rail_idx,
                                        side: start.side,
                                        poles,
                                        start_mm,
                                        length_mm,
                                        note: String::new(),
                                    });
                                    self.selected_busbar_id = Some(bid);
                                    self.selected_wire_id = None;
                                    self.selected_device_id = None;
                                    self.wiring_start = None;
                                    self.status_message = format!(
                                        "Встановлено шину Hager {} ({:.0} мм, ~{:.0}М).",
                                        poles.short_label(),
                                        length_mm,
                                        (length_mm / 18.0).round()
                                    );
                                }
                            }
                        }
                    }
                }
            } else {
                match self.wiring_start {
                    None => {
                        self.wiring_start = Some(tref);
                        self.selected_wire_id = None;
                        self.selected_busbar_id = None;
                        self.status_message = format!(
                            "Початок проводу: {}. Клікни другу клему (Esc — скасувати).",
                            self.describe_terminal(tref)
                        );
                    }
                    Some(start) => {
                        if start == tref {
                            self.wiring_start = None;
                            self.status_message = "Прокладання проводу скасовано.".to_string();
                        } else {
                            self.push_undo_snapshot();
                            let wid = self.project.next_wire_id;
                            self.project.next_wire_id += 1;
                            let lane = pick_auto_lane(&self.project.wires, start, tref, geom);
                            self.project.wires.push(WireConnection {
                                id: wid,
                                from: start,
                                to: tref,
                                color: self.active_wire_color,
                                section: String::new(),
                                lane,
                                label: String::new(),
                                offset_y1_mm: 0.0,
                                offset_x_mm: 0.0,
                                offset_y2_mm: 0.0,
                            });
                            self.selected_wire_id = Some(wid);
                            self.selected_busbar_id = None;
                            self.wiring_start = None;
                            self.status_message = format!(
                                "З'єднано: {} → {} ({}).",
                                self.describe_terminal(start),
                                self.describe_terminal(tref),
                                self.active_wire_color.short_label()
                            );
                        }
                    }
                }
            }
        } else if primary_pressed
            && self.wiring_start.is_none()
            && self.dragging_wire.is_none()
            && !any_terminal_hovered
        {
            if let Some((wid, axis_opt)) = hovered_wire {
                self.selected_wire_id = Some(wid);
                self.selected_busbar_id = None;
                self.selected_device_id = None;
                if let Some(axis) = axis_opt {
                    self.push_undo_snapshot();
                    self.dragging_wire = Some((wid, axis));
                }
            } else if let Some(bid) = hovered_busbar {
                self.selected_busbar_id = Some(bid);
                self.selected_wire_id = None;
                self.selected_device_id = None;
            }
        }
    }

    fn sanitize_filename(title: &str) -> String {
        let cleaned: String = title
            .chars()
            .map(|c| match c {
                '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
                _ => c,
            })
            .collect();
        let trimmed = cleaned.trim().trim_matches('.');
        if trimmed.is_empty() {
            "project".to_string()
        } else {
            trimmed.to_string()
        }
    }

    /// Возвращает путь для экспорта рядом с открытым файлом проекта (или в папке программы, если проект новый).
    fn export_path_for(&self, suffix: &str, fallback: &str) -> PathBuf {
        if let Some(ref p) = self.current_file_path {
            let dir = p.parent().unwrap_or_else(|| Path::new("."));
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("project");
            dir.join(format!("{stem}_{suffix}"))
        } else {
            PathBuf::from(fallback)
        }
    }

    /// Открывает сохраненный файл в программе по умолчанию Windows (браузер для SVG, Excel для CSV).
    fn open_file_in_os(path: &Path) {
        #[cfg(target_os = "windows")]
        {
            if let Some(p) = path.to_str() {
                let _ = std::process::Command::new("cmd")
                    .args(["/C", "start", "", p])
                    .spawn();
            }
        }
    }

    /// Показывает системный диалог «Сохранить как…» для экспорта SVG/CSV.
    fn pick_export_path(&self, filter_label: &str, ext: &str, suffix: &str) -> Option<PathBuf> {
        let stem = self
            .current_file_path
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| Self::sanitize_filename(&self.project.title));
        let default_name = format!("{stem}_{suffix}.{ext}");
        let mut dlg = rfd::FileDialog::new()
            .add_filter(filter_label, &[ext])
            .set_file_name(&default_name);
        if let Some(dir) = self.current_file_path.as_ref().and_then(|p| p.parent()) {
            dlg = dlg.set_directory(dir);
        }
        dlg.save_file().map(|mut p| {
            if p.extension().is_none() {
                p.set_extension(ext);
            }
            p
        })
    }

    fn mark_saved_snapshot(&mut self) {
        self.saved_snapshot = serde_json::to_string(&self.project).unwrap_or_default();
    }

    fn has_unsaved_changes(&self) -> bool {
        serde_json::to_string(&self.project)
            .map(|cur| cur != self.saved_snapshot)
            .unwrap_or(true)
    }

    fn save_project_to_path(&mut self, path: &Path) -> bool {
        match serde_json::to_string_pretty(&self.project) {
            Ok(json) => match fs::write(path, json) {
                Ok(_) => {
                    self.current_file_path = Some(path.to_path_buf());
                    self.mark_saved_snapshot();
                    self.status_message = format!("Збережено: {}", path.display());
                    true
                }
                Err(e) => {
                    self.status_message = format!("Помилка збереження: {e}");
                    false
                }
            },
            Err(e) => {
                self.status_message = format!("Помилка серіалізації: {e}");
                false
            }
        }
    }

    fn action_save_as(&mut self) -> bool {
        let default_name = format!("{}.json", Self::sanitize_filename(&self.project.title));
        let mut dlg = rfd::FileDialog::new()
            .add_filter("Проєкт DIN-Schema (*.json)", &["json"])
            .set_file_name(&default_name);
        if let Some(dir) = self.current_file_path.as_ref().and_then(|p| p.parent()) {
            dlg = dlg.set_directory(dir);
        }
        if let Some(mut path) = dlg.save_file() {
            if path.extension().is_none() {
                path.set_extension("json");
            }
            self.save_project_to_path(&path)
        } else {
            false
        }
    }

    fn action_save(&mut self) -> bool {
        if let Some(path) = self.current_file_path.clone() {
            self.save_project_to_path(&path)
        } else {
            self.action_save_as()
        }
    }

    fn action_open(&mut self) {
        let mut dlg = rfd::FileDialog::new()
            .add_filter("Проєкт DIN-Schema (*.json)", &["json"]);
        if let Some(dir) = self.current_file_path.as_ref().and_then(|p| p.parent()) {
            dlg = dlg.set_directory(dir);
        }
        if let Some(path) = dlg.pick_file() {
            match fs::read_to_string(&path) {
                Ok(text) => match serde_json::from_str::<Project>(&text) {
                    Ok(mut loaded) => {
                        let total_rails = self
                            .enclosures
                            .iter()
                            .find(|e| e.id == loaded.enclosure_id)
                            .map(|e| e.total_rails())
                            .unwrap_or(loaded.rows.len());
                        loaded.resize_rows(total_rails);
                        self.project = loaded;
                        self.current_file_path = Some(path.clone());
                        self.selected_device_id = None;
                        self.selected_wire_id = None;
                        self.selected_busbar_id = None;
                        self.wiring_start = None;
                        self.dragging_wire = None;
                        self.active_row = 0;
                        self.undo_stack.clear();
                        self.redo_stack.clear();
                        self.mark_saved_snapshot();
                        self.status_message = format!("Відкрито проєкт: {}", path.display());
                    }
                    Err(e) => self.status_message = format!("Некоректний формат JSON: {e}"),
                },
                Err(e) => self.status_message = format!("Не вдалося відкрити файл: {e}"),
            }
        }
    }

    fn action_new_project(&mut self) {
        let enc = self.current_enclosure().clone();
        self.project = Project::new(&enc);
        self.current_file_path = None;
        self.selected_device_id = None;
        self.selected_wire_id = None;
        self.selected_busbar_id = None;
        self.wiring_start = None;
        self.dragging_wire = None;
        self.active_row = 0;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.mark_saved_snapshot();
        self.status_message = "Створено новий порожній проєкт.".to_string();
    }
}

impl eframe::App for DinSchemaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Перехват закрытия окна (крестик / Alt+F4): спрашиваем о сохранении, если есть изменения
        if ctx.input(|i| i.viewport().close_requested()) {
            if !self.allowed_to_close && self.has_unsaved_changes() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.show_exit_dialog = true;
            }
        }
        // Быстрое сохранение проекта по Ctrl+S
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S)) {
            self.action_save();
        }
        // Отмена / повтор (Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z) и дублирование (Ctrl+D)
        if !ctx.wants_keyboard_input() {
            if ctx.input(|i| i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::Z)) {
                self.action_undo();
            } else if ctx.input(|i| {
                i.modifiers.command
                    && (i.key_pressed(egui::Key::Y)
                        || (i.modifiers.shift && i.key_pressed(egui::Key::Z)))
            }) {
                self.action_redo();
            } else if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::D)) {
                self.duplicate_selected();
            }
        }
        // Удаление выбранного провода или модуля по клавише Delete (если курсор не в поле ввода текста)
        if !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
            if self.selected_busbar_id.is_some() {
                self.delete_selected_busbar();
            } else if self.selected_wire_id.is_some() {
                self.delete_selected_wire();
            } else if self.selected_device_id.is_some() {
                self.delete_selected();
            }
        }
        // Отмена перетаскивания или прокладки провода по Escape
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.wiring_start.is_some() {
                self.wiring_start = None;
                self.status_message = "Прокладання скасовано.".to_string();
            } else if self.active_busbar_poles.is_some() {
                self.active_busbar_poles = None;
                self.status_message = "Повернено режим прокладання проводів.".to_string();
            }
            self.dragging_wire = None;
            if self.dragging_device_id.is_some() || self.dragging_catalog_item.is_some() {
                self.dragging_device_id = None;
                self.dragging_catalog_item = None;
                self.drop_target = None;
                self.drop_can_fit = true;
                self.terminal_drop_target = None;
                self.terminal_drop_can_fit = true;
            }
        }
        // Сбрасываем целевую позицию вставки перед перерисовкой реек текущего кадра
        self.drop_target = None;
        self.drop_can_fit = true;
        self.terminal_drop_target = None;
        self.terminal_drop_can_fit = true;

        // 1. ВЕРХНЯЯ ПАНЕЛЬ
        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Проєкт:");
                ui.add(egui::TextEdit::singleline(&mut self.project.title).desired_width(220.0));

                ui.separator();

                let current_enc_name = self.current_enclosure().name.clone();
                let mut chosen_enc_id = self.project.enclosure_id.clone();

                egui::ComboBox::from_label("Щит")
                    .selected_text(current_enc_name)
                    .show_ui(ui, |ui| {
                        for enc in &self.enclosures {
                            ui.selectable_value(&mut chosen_enc_id, enc.id.clone(), &enc.name);
                        }
                    });

                if chosen_enc_id != self.project.enclosure_id {
                    self.push_undo_snapshot();
                    self.project.enclosure_id = chosen_enc_id;
                    let total_rails = self.current_enclosure().total_rails();
                    self.project.resize_rows(total_rails);
                    if self.active_row >= total_rails {
                        self.active_row = total_rails.saturating_sub(1);
                    }
                    self.status_message =
                        format!("Обрано щит: {}", self.current_enclosure().name);
                }

                ui.separator();

                if ui.button("Новий").clicked() {
                    self.action_new_project();
                }
                if ui.button("Відкрити…").clicked() {
                    self.action_open();
                }
                if ui.button("Зберегти").clicked() {
                    self.action_save();
                }
                if ui.button("Зберегти як…").clicked() {
                    self.action_save_as();
                }

                ui.separator();

                if ui
                    .add_enabled(!self.undo_stack.is_empty(), egui::Button::new("<-"))
                    .on_hover_text("Скасувати (Ctrl+Z)")
                    .clicked()
                {
                    self.action_undo();
                }
                if ui
                    .add_enabled(!self.redo_stack.is_empty(), egui::Button::new("->"))
                    .on_hover_text("Повернути (Ctrl+Y)")
                    .clicked()
                {
                    self.action_redo();
                }

                ui.separator();

                if ui.button("Схема (SVG)").clicked() {
                    if let Some(out) =
                        self.pick_export_path("Однолінійна схема (*.svg)", "svg", "schematic")
                    {
                        let enc = self.current_enclosure().clone();
                        match export_schematic_svg(&self.project, &enc, &out) {
                            Ok(_) => {
                                Self::open_file_in_os(&out);
                                self.status_message =
                                    format!("Однолінійну схему збережено: {}", out.display());
                            }
                            Err(e) => self.status_message = e,
                        }
                    }
                }

                if ui.button("Наліпки (SVG 1:1)").clicked() {
                    if let Some(out) =
                        self.pick_export_path("Наліпки 1:1 (*.svg)", "svg", "labels")
                    {
                        let enc = self.current_enclosure().clone();
                        match export_labels_svg(&self.project, &enc, &out) {
                            Ok(_) => {
                                Self::open_file_in_os(&out);
                                self.status_message = format!(
                                    "Наліпки збережено: {} (масштаб друку {:.1}%).",
                                    out.display(),
                                    self.project.label_print_scale_pct
                                );
                            }
                            Err(e) => self.status_message = e,
                        }
                    }
                }
                ui.add(
                    egui::DragValue::new(&mut self.project.label_print_scale_pct)
                        .range(70.0_f32..=130.0_f32)
                        .speed(0.1_f32)
                        .fixed_decimals(1)
                        .suffix("%"),
                )
                .on_hover_text(
                    "Масштаб друку наліпок (%) — наприклад, 95.7% якщо принтер розтягує 100 мм до 104.5 мм",
                );
                ui.checkbox(&mut self.project.show_label_ruler, "Шкала")
                    .on_hover_text("Додати контрольну шкалу 100 мм внизу аркуша наліпок для перевірки масштабу друку");

                if ui.button("Специфікація (CSV)").clicked() {
                    if let Some(out) =
                        self.pick_export_path("Специфікація Excel / CSV (*.csv)", "csv", "bom")
                    {
                        let enc = self.current_enclosure().clone();
                        match export_bom_csv(&self.project, &enc, &out) {
                            Ok(_) => {
                                Self::open_file_in_os(&out);
                                self.status_message =
                                    format!("Специфікацію збережено: {}", out.display());
                            }
                            Err(e) => self.status_message = e,
                        }
                    }
                }

                ui.separator();
                let print_btn = egui::Button::new(
                    egui::RichText::new("Друк проєкту").color(egui::Color32::WHITE).strong(),
                )
                .fill(egui::Color32::from_rgb(37, 99, 235));
                if ui.add(print_btn).clicked() {
                    let enc = self.current_enclosure().clone();
                    let out = self.export_path_for("print.html", "print_project.html");
                    match export_printable_project_html(&self.project, &enc, &out) {
                        Ok(_) => {
                            self.status_message = format!(
                                "Відкрито альбом для друку: {}",
                                out.display()
                            )
                        }
                        Err(e) => self.status_message = e,
                    }
                }
            });
            ui.add_space(4.0);
        });

        // Нижняя строка статуса
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let file_lbl = self
                    .current_file_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or("Новий проєкт (не збережено)");
                ui.strong(format!("Файл: {file_lbl}"));
                ui.separator();
                ui.label(&self.status_message);
            });
        });

        // 2. ЛЕВАЯ ПАНЕЛЬ — каталог аппаратов
        egui::SidePanel::left("catalog_panel")
            .default_width(270.0)
            .show(ctx, |ui| {
                ui.heading("Каталог апаратів");
                ui.horizontal(|ui| {
                    ui.label("Пошук:");
                    ui.text_edit_singleline(&mut self.search_query);
                });

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_label(self.selected_category.is_none(), "Усі")
                        .clicked()
                    {
                        self.selected_category = None;
                    }
                    for &cat in DeviceCategory::all() {
                        if ui
                            .selectable_label(self.selected_category == Some(cat), cat.label_ru())
                            .clicked()
                        {
                            self.selected_category = Some(cat);
                        }
                    }
                });

                ui.separator();
                let active_label = self.current_enclosure().rail_label(self.active_row);
                ui.label(format!("Активна рейка: {active_label}"));
                ui.add_space(4.0);

                let query = self.search_query.to_lowercase();
                let mut to_add: Option<DeviceTemplate> = None;
                let mut drag_started_tpl: Option<DeviceTemplate> = None;
                let allow_cat_drag = !self.wiring_mode && self.view_mode == ViewMode::Layout;
                let any_active_drag =
                    self.dragging_device_id.is_some() || self.dragging_catalog_item.is_some();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    for tpl in &self.catalog {
                        if let Some(cat) = self.selected_category {
                            if tpl.category != cat {
                                continue;
                            }
                        }
                        if !query.is_empty()
                            && !tpl.name.to_lowercase().contains(&query)
                            && !tpl.article.to_lowercase().contains(&query)
                            && !tpl.brand.to_lowercase().contains(&query)
                        {
                            continue;
                        }

                        let mut plus_left = f32::MAX;
                        let card = ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.strong(&tpl.article);
                                ui.label(format!("• {:.1}М", tpl.width_modules_f32()));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let btn = ui.button("+");
                                        plus_left = btn.rect.left();
                                        if btn.clicked() {
                                            to_add = Some(tpl.clone());
                                        }
                                    },
                                );
                            });
                            ui.small(format!("{} — {}", tpl.brand, tpl.name));
                        });
                        if allow_cat_drag {
                            let mut drag_rect = card.response.rect;
                            if plus_left < drag_rect.max.x {
                                drag_rect.max.x = (plus_left - 4.0).max(drag_rect.min.x + 12.0);
                            }
                            let drag_resp = ui.interact(
                                drag_rect,
                                egui::Id::new(("cat_drag", &tpl.article)),
                                egui::Sense::drag(),
                            );
                            if drag_resp.drag_started() {
                                drag_started_tpl = Some(tpl.clone());
                            }
                            if drag_resp.hovered() && !any_active_drag {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                            }
                        }
                        ui.add_space(2.0);
                    }
                });

                if let Some(tpl) = drag_started_tpl {
                    self.dragging_catalog_item = Some(tpl);
                }

                if let Some(tpl) = to_add {
                    if tpl.is_terminal_bar_device() {
                        self.place_terminal_on_bar(&tpl, self.active_terminal_bar, None);
                    } else {
                        self.place_device_on_row(&tpl, self.active_row);
                    }
                }
            });

        // 3. ПРАВАЯ ПАНЕЛЬ — инспектор (аппарат или монтажный провод)
        egui::SidePanel::right("inspector_panel")
            .default_width(285.0)
            .show(ctx, |ui| {
                if let Some(bid) = self.selected_busbar_id {
                    ui.heading("Властивості фазної шини");
                    ui.separator();
                    let exists = self.project.busbars.iter().any(|b| b.id == bid);
                    if exists {
                        if ui.button("Видалити шину (Del)").clicked() {
                            self.delete_selected_busbar();
                            return;
                        }
                        ui.separator();
                        if let Some(b) = self.project.busbars.iter_mut().find(|b| b.id == bid) {
                            ui.strong(format!("Hager {}", b.poles.article()));
                            ui.small(b.poles.name_uk());
                            ui.add_space(6.0);

                            ui.label("Полюсність / модель:");
                            ui.horizontal_wrapped(|ui| {
                                for &p in BusbarPoles::all() {
                                    let is_cur = b.poles == p;
                                    let btn = egui::Button::new(
                                        egui::RichText::new(p.short_label()).color(if is_cur {
                                            egui::Color32::WHITE
                                        } else {
                                            egui::Color32::from_rgb(15, 23, 42)
                                        }),
                                    )
                                    .fill(if is_cur {
                                        egui::Color32::from_rgb(180, 98, 52)
                                    } else {
                                        egui::Color32::from_rgb(241, 245, 249)
                                    });
                                    if ui.add(btn).clicked() {
                                        b.poles = p;
                                    }
                                }
                            });

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("Сторона:");
                                if ui.selectable_label(b.side == TerminalSide::Bottom, "Низ (вилка)").clicked() {
                                    b.side = TerminalSide::Bottom;
                                }
                                if ui.selectable_label(b.side == TerminalSide::Top, "Верх").clicked() {
                                    b.side = TerminalSide::Top;
                                }
                            });

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("Початок (мм):");
                                ui.add(egui::DragValue::new(&mut b.start_mm).speed(1.0).range(0.0..=500.0));
                            });
                            ui.horizontal(|ui| {
                                ui.label("Довжина (мм):");
                                ui.add(egui::DragValue::new(&mut b.length_mm).speed(1.0).range(18.0..=1000.0));
                                if ui.small_button("-1М").clicked() {
                                    b.length_mm = (b.length_mm - 18.0).max(18.0);
                                }
                                if ui.small_button("+1М").clicked() {
                                    b.length_mm = (b.length_mm + 18.0).min(1000.0);
                                }
                            });
                            ui.small(format!("Охоплено модулів: ~{:.1}М", b.length_mm / 18.0));

                            ui.add_space(6.0);
                            ui.label("Примітка:");
                            ui.text_edit_singleline(&mut b.note);
                        }
                    } else {
                        self.selected_busbar_id = None;
                    }
                    return;
                }
                if let Some(wid) = self.selected_wire_id {
                    ui.heading("Властивості проводу");
                    ui.separator();
                    let wire_info = self
                        .project
                        .wires
                        .iter()
                        .find(|w| w.id == wid)
                        .map(|w| (self.describe_terminal(w.from), self.describe_terminal(w.to)));

                    if let Some((from_txt, to_txt)) = wire_info {
                        ui.strong(format!("{from_txt} → {to_txt}"));
                        ui.add_space(6.0);
                        if ui.button("Видалити провід (Del)").clicked() {
                            self.delete_selected_wire();
                            return;
                        }
                        ui.separator();
                        if let Some(w) = self.project.wires.iter_mut().find(|w| w.id == wid) {
                            ui.label("Колір жили (ПУЕ / ДСТУ):");
                            ui.horizontal_wrapped(|ui| {
                                for &c in WireColor::all() {
                                    let is_cur = w.color == c;
                                    let col = wire_color32(c);
                                    let txt = egui::RichText::new(c.short_label()).color(
                                        if is_cur && !c.needs_dark_text() {
                                            egui::Color32::WHITE
                                        } else {
                                            egui::Color32::from_rgb(15, 23, 42)
                                        },
                                    );
                                    let btn = egui::Button::new(txt)
                                        .fill(if is_cur {
                                            col
                                        } else {
                                            egui::Color32::from_rgb(241, 245, 249)
                                        })
                                        .stroke(egui::Stroke::new(1.5_f32, col));
                                    if ui.add(btn).clicked() {
                                        w.color = c;
                                    }
                                }
                            });
                            ui.small(w.color.full_label_ru());

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("Доріжка:");
                                ui.add(egui::DragValue::new(&mut w.lane).range(-4..=4));
                                if ui.button("Скинути зсув").clicked() {
                                    w.offset_y1_mm = 0.0;
                                    w.offset_x_mm = 0.0;
                                    w.offset_y2_mm = 0.0;
                                }
                            });
                            ui.small("Будь-яку ділянку проводу можна просто потягнути мишкою прямо на схемі.");

                            ui.add_space(6.0);
                            ui.label("Підпис / бірка (наприклад ПВ-3):");
                            ui.text_edit_singleline(&mut w.label);
                        }
                        return;
                    } else {
                        self.selected_wire_id = None;
                    }
                }

                ui.heading("Властивості апарата");
                ui.separator();

                let Some(selected_id) = self.selected_device_id else {
                    if self.wiring_mode {
                        ui.label("Режим монтажу проводів: клікни по першій клемі, потім по другій клемі. Клік по готовому проводу — змінити колір, підпис або видалити.");
                    } else {
                        ui.label("Клікни по будь-якому апарату на DIN-рейці (або по проводу), щоб змінити його властивості.");
                    }
                    return;
                };

                let enc = self.current_enclosure().clone();
                let total_rails = self.project.rows.len();
                let current_loc = self.find_device_location(selected_id);
                let current_tbar_loc = self.find_terminal_location(selected_id);
                let mut deleted = false;

                ui.horizontal_wrapped(|ui| {
                    if ui.button("<- Ліворуч").clicked() {
                        self.move_selected_horizontal(-1);
                    }
                    if ui.button("Праворуч ->").clicked() {
                        self.move_selected_horizontal(1);
                    }
                    if ui
                        .button("Дублювати")
                        .on_hover_text("Дублювати апарат (Ctrl+D)")
                        .clicked()
                    {
                        self.duplicate_selected();
                    }
                    if ui.button("Видалити").clicked() {
                        self.delete_selected();
                        deleted = true;
                    }
                });

                if deleted {
                    return;
                }

                if let Some((r_idx, _)) = current_loc {
                    ui.add_space(4.0);
                    ui.label("Перенести на рейку:");
                    ui.horizontal_wrapped(|ui| {
                        for target in 0..total_rails {
                            if ui
                                .selectable_label(r_idx == target, enc.rail_short_label(target))
                                .clicked()
                            {
                                self.move_selected_to_row(target);
                            }
                        }
                    });
                } else if let Some((cur_bar, _)) = current_tbar_loc {
                    let other_bar = match cur_bar {
                        TerminalBarPos::Top => TerminalBarPos::Bottom,
                        TerminalBarPos::Bottom => TerminalBarPos::Top,
                    };
                    let btn_txt = match other_bar {
                        TerminalBarPos::Top => "↑ На верхню планку",
                        TerminalBarPos::Bottom => "↓ На нижню планку",
                    };
                    if ui.button(btn_txt).clicked() {
                        let target_len = self.terminal_bar_devices(other_bar).len();
                        self.move_terminal_to(selected_id, other_bar, target_len);
                    }
                }

                ui.separator();

                let rooms = self.presets.rooms.clone();
                let loads = self.presets.loads.clone();

                if let Some(dev) = self.find_device_mut(selected_id) {
                    ui.strong(format!("{} {}", dev.brand, dev.article));
                    ui.label(format!(
                        "{} ({:.0}×{:.0} мм, {})",
                        dev.name,
                        dev.height_mm,
                        dev.physical_width_mm(),
                        dev.poles
                    ));
                    ui.add_space(8.0);

                    ui.label("Позначення (QF1, QFD1...):");
                    ui.text_edit_singleline(&mut dev.designation);

                    ui.add_space(4.0);
                    ui.label("Номінал / характеристика:");
                    ui.text_edit_singleline(&mut dev.rating);

                    ui.add_space(4.0);
                    ui.label("Приміщення:");
                    ui.text_edit_singleline(&mut dev.room);
                    if !rooms.is_empty() {
                        egui::ComboBox::from_label("Зі списку приміщень")
                            .selected_text("Обрати...")
                            .show_ui(ui, |ui| {
                                for r in &rooms {
                                    if ui.selectable_label(dev.room == *r, r).clicked() {
                                        dev.room = r.clone();
                                    }
                                }
                            });
                    }

                    ui.add_space(4.0);
                    ui.label("Споживач / лінія:");
                    ui.text_edit_singleline(&mut dev.load_label);
                    if !loads.is_empty() {
                        egui::ComboBox::from_label("Зі списку навантажень")
                            .selected_text("Обрати...")
                            .show_ui(ui, |ui| {
                                for l in &loads {
                                    if ui.selectable_label(dev.load_label == *l, l).clicked() {
                                        dev.load_label = l.clone();
                                    }
                                }
                            });
                    }

                    ui.add_space(6.0);
                    ui.label("Кабель лінії, що відходить:");
                    ui.text_edit_singleline(&mut dev.cable);
                    ui.horizontal_wrapped(|ui| {
                        for preset in ["ВВГнг 3x1.5", "ВВГнг 3x2.5", "ВВГнг 3x4", "ВВГнг 5x2.5"] {
                            if ui.small_button(preset).clicked() {
                                dev.cable = preset.to_string();
                            }
                        }
                    });

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("Група:");
                        ui.add(egui::TextEdit::singleline(&mut dev.group_no).desired_width(60.0));
                        ui.label("L (м):");
                        ui.add(egui::DragValue::new(&mut dev.cable_len_m).speed(1.0).range(0.0..=500.0));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Pвст (кВт):");
                        ui.add(egui::DragValue::new(&mut dev.power_kw).speed(0.1).range(0.0..=200.0).fixed_decimals(2));
                        ui.label("cos φ:");
                        ui.add(egui::DragValue::new(&mut dev.cos_phi).speed(0.01).range(0.5..=1.0).fixed_decimals(2));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Фаза:");
                        for ph in ["L1", "L2", "L3", "L1,L2,L3"] {
                            let short = if ph == "L1,L2,L3" { "3Ф" } else { ph };
                            if ui.selectable_label(dev.phase == ph, short).clicked() {
                                dev.phase = ph.to_string();
                            }
                        }
                    });
                    if dev.power_kw > 0.0 {
                        ui.small(format!("Розрахунковий струм: {:.2} А", dev.calc_current_a()));
                    }

                    ui.add_space(4.0);
                    ui.label("Нотатка (клема / прим.):");
                    ui.text_edit_singleline(&mut dev.note);
                }

                let is_passive_accessory = |d: &PlacedDevice| {
                    let art = d.article.to_uppercase();
                    d.category == DeviceCategory::Accessory
                        || art.starts_with("RBD")
                        || art.contains("RESERVE")
                };

                let (selected_is_accessory, is_ats, is_shunt, current_parent, current_reserve) = self
                    .project
                    .all_devices()
                    .into_iter()
                    .find(|d| d.id == selected_id)
                    .map(|d| (is_passive_accessory(d), d.is_ats(), d.is_shunt_trip(), d.parent_id, d.reserve_parent_id))
                    .unwrap_or((false, false, false, None, None));

                if selected_is_accessory {
                    return;
                }

                // Привязка питания для однолинейной схемы (без РБД, клемм и заглушек)
                ui.add_space(8.0);
                ui.separator();
                ui.strong("Зв'язок на однолінійній схемі");
                let candidates: Vec<(u64, String)> = self
                    .project
                    .all_devices()
                    .into_iter()
                    .filter(|d| !is_passive_accessory(d) && !self.project.would_create_cycle(selected_id, d.id))
                    .map(|d| (d.id, format!("{} — {} ({})", d.designation, d.rating, d.article)))
                    .collect();

                let default_main_txt = if is_ats {
                    "— Ввід I (Мережа ~230/400В) —"
                } else if is_shunt {
                    "— Не прив'язаний до автомата —"
                } else {
                    "— Ввід (корінь схеми) —"
                };

                let current_parent_label = match current_parent {
                    None => default_main_txt.to_string(),
                    Some(pid) => candidates
                        .iter()
                        .find(|(id, _)| *id == pid)
                        .map(|(_, l)| l.clone())
                        .unwrap_or_else(|| default_main_txt.to_string()),
                };

                let mut chosen_parent = current_parent;
                let main_combo_label = if is_ats {
                    "Ввід I (Мережа)"
                } else if is_shunt {
                    "Керує автоматом"
                } else {
                    "Живлення від"
                };
                egui::ComboBox::from_label(main_combo_label)
                    .selected_text(current_parent_label)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut chosen_parent, None, default_main_txt);
                        for (cid, label) in &candidates {
                            ui.selectable_value(&mut chosen_parent, Some(*cid), label);
                        }
                    });

                if chosen_parent != current_parent {
                    if let Some(dev) = self.find_device_mut(selected_id) {
                        dev.parent_id = chosen_parent;
                    }
                }
                if is_shunt {
                    ui.small("Прив'язаний розчіплювач малюється ліворуч від автомата через пунктирний зв'язок.");
                }

                if is_ats {
                    ui.add_space(4.0);
                    let default_res_txt = "— Ввід II (Генератор / Резерв) —";
                    let current_res_label = match current_reserve {
                        None => default_res_txt.to_string(),
                        Some(rid) => candidates
                            .iter()
                            .find(|(id, _)| *id == rid)
                            .map(|(_, l)| l.clone())
                            .unwrap_or_else(|| default_res_txt.to_string()),
                    };

                    let mut chosen_reserve = current_reserve;
                    egui::ComboBox::from_label("Ввід II (Резерв)")
                        .selected_text(current_res_label)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut chosen_reserve, None, default_res_txt);
                            for (cid, label) in &candidates {
                                ui.selectable_value(&mut chosen_reserve, Some(*cid), label);
                            }
                        });

                    if chosen_reserve != current_reserve {
                        if let Some(dev) = self.find_device_mut(selected_id) {
                            dev.reserve_parent_id = chosen_reserve;
                        }
                    }
                    ui.small("Вихід LOAD підключається до нижчих апаратів через їхнє поле «Живлення від».");
                }
            });

        // 4. ЦЕНТРАЛЬНАЯ ПАНЕЛЬ — вкладки «Компоновка щита» и «Однолинейная схема»
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(
                        self.view_mode == ViewMode::Layout && !self.wiring_mode,
                        "Компонування щита (DIN-рейки)",
                    )
                    .clicked()
                {
                    self.view_mode = ViewMode::Layout;
                    self.wiring_mode = false;
                    self.wiring_start = None;
                }
                if ui
                    .selectable_label(
                        self.view_mode == ViewMode::Layout && self.wiring_mode,
                        "Проводи (монтаж)",
                    )
                    .clicked()
                {
                    self.view_mode = ViewMode::Layout;
                    self.wiring_mode = true;
                    self.show_wires = true;
                    self.dragging_device_id = None;
                    self.drop_target = None;
                }
                if ui
                    .selectable_label(self.view_mode == ViewMode::Schematic, "Однолінійна схема")
                    .clicked()
                {
                    self.view_mode = ViewMode::Schematic;
                    self.wiring_start = None;
                }
                if self.view_mode == ViewMode::Layout {
                    ui.separator();
                    ui.checkbox(
                        &mut self.show_wires,
                        format!("Показати проводи ({})", self.project.wires.len()),
                    );
                }
            });
            ui.separator();

            if self.view_mode == ViewMode::Schematic {
                ui.horizontal(|ui| {
                    ui.heading("Однолінійна схема");
                    ui.separator();
                    ui.label("Клікни по апарату, щоб обрати його «Живлення від» і кабель у правій панелі.");
                });
                ui.add_space(6.0);
                let enc_for_sch = self.current_enclosure().clone();
                draw_schematic_view(ui, &self.project, &enc_for_sch, &mut self.selected_device_id);
                return;
            }

            let enc = self.current_enclosure().clone();
            let sections = enc.sections.max(1);
            let total_capacity_mods = enc.total_modules() as f32;
            let total_used_mods: f32 = self
                .project
                .rows
                .iter()
                .map(|r| r.used_width_mm() / 18.0)
                .sum();

            ui.horizontal_wrapped(|ui| {
                ui.heading(&enc.name);
                ui.separator();
                ui.label(format!(
                    "Зайнято: {:.1} / {:.0} М (вільно {:.1} М)",
                    total_used_mods,
                    total_capacity_mods,
                    (total_capacity_mods - total_used_mods).max(0.0)
                ));
                ui.separator();
                ui.add(
                    egui::Slider::new(&mut self.px_per_mm, 1.3_f32..=2.6_f32)
                        .fixed_decimals(2)
                        .text("Масштаб"),
                );

            });

            if self.wiring_mode {
                ui.add_space(4.0);
                egui::Frame::group(ui.style())
                    .fill(egui::Color32::from_rgb(248, 250, 252))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.strong("Жила:");
                            for &c in WireColor::all() {
                                let is_cur = self.active_busbar_poles.is_none() && self.active_wire_color == c;
                                let col = wire_color32(c);
                                let text = egui::RichText::new(c.short_label()).color(
                                    if is_cur && !c.needs_dark_text() {
                                        egui::Color32::WHITE
                                    } else {
                                        egui::Color32::from_rgb(15, 23, 42)
                                    },
                                );
                                let btn = egui::Button::new(text)
                                    .fill(if is_cur { col } else { egui::Color32::WHITE })
                                    .stroke(egui::Stroke::new(1.5_f32, col));
                                if ui.add(btn).clicked() {
                                    self.active_wire_color = c;
                                    self.active_busbar_poles = None;
                                    self.wiring_start = None;
                                }
                            }
                            ui.separator();
                            ui.strong("Шина:");
                            let copper_accent = egui::Color32::from_rgb(184, 102, 54);
                            for &p in BusbarPoles::all() {
                                let is_cur = self.active_busbar_poles == Some(p);
                                let text = egui::RichText::new(p.short_label()).color(if is_cur {
                                    egui::Color32::WHITE
                                } else {
                                    egui::Color32::from_rgb(15, 23, 42)
                                });
                                let btn = egui::Button::new(text)
                                    .fill(if is_cur { copper_accent } else { egui::Color32::WHITE })
                                    .stroke(egui::Stroke::new(1.5_f32, copper_accent));
                                if ui.add(btn).clicked() {
                                    if is_cur {
                                        self.active_busbar_poles = None;
                                    } else {
                                        self.active_busbar_poles = Some(p);
                                    }
                                    self.wiring_start = None;
                                }
                            }
                            ui.separator();
                            if let Some(p) = self.active_busbar_poles {
                                ui.small(format!("Шина {}: клік по першій та останній клемі на одній рейці • Del — видалити", p.short_label()));
                            } else {
                                ui.small("Клік по 2 клемах — провід • Тягни лінію мишкою — зсув • Del — видалити");
                            }
                            ui.separator();
                            if self.wiring_start.is_some() && ui.button("Скасувати (Esc)").clicked() {
                                self.wiring_start = None;
                            }
                            if (!self.project.wires.is_empty() || !self.project.busbars.is_empty())
                                && ui.button("Очистити всі").clicked()
                            {
                                self.push_undo_snapshot();
                                self.project.wires.clear();
                                self.project.busbars.clear();
                                self.selected_wire_id = None;
                                self.selected_busbar_id = None;
                                self.wiring_start = None;
                                self.status_message = "Усі монтажні проводи та фазні шини видалено.".to_string();
                            }
                        });
                    });
            }
            ui.add_space(8.0);

            let px_per_mm = self.px_per_mm;
            // Ниша под рейку вмещает аппараты до 104 мм высотой в честном масштабе 1:1
            let rail_height_px = (112.0_f32 * px_per_mm).max(145.0);
            let divider_height =
                enc.rows as f32 * (rail_height_px + 34.0) + if sections > 1 { 22.0 } else { 0.0 };

            egui::ScrollArea::both()
                .id_salt("panel_layout_scroll")
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .drag_to_scroll(false)
                .show(ui, |ui| {
                let mut wiring_geom = WiringGeometry::default();
                ui.horizontal_top(|ui| {
                    // Левый боковой кабель-канал для проводов между рядами
                    ui.add_space(34.0);
                    for sec in 0..sections {
                        // Физическая вертикальная перегородка между секциями щита (как в Hager Univers FWB)
                        if sec > 0 {
                            ui.add_space(6.0);
                            let (div_rect, _) = ui.allocate_exact_size(
                                egui::vec2(14.0, divider_height),
                                egui::Sense::hover(),
                            );
                            let painter = ui.painter_at(div_rect);
                            painter.rect_filled(
                                div_rect,
                                3.0,
                                egui::Color32::from_rgb(203, 213, 225),
                            );
                            painter.rect_stroke(
                                div_rect,
                                3.0,
                                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(100, 116, 139)),
                            );
                            // Центральная осевая линия перегородки
                            painter.line_segment(
                                [
                                    egui::pos2(div_rect.center().x, div_rect.top() + 8.0),
                                    egui::pos2(div_rect.center().x, div_rect.bottom() - 8.0),
                                ],
                                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(148, 163, 184)),
                            );
                            ui.add_space(6.0);
                        }

                        ui.vertical(|ui| {
                            if sections > 1 {
                                ui.strong(format!("Секція {} ({}×{}М)", sec + 1, enc.rows, enc.modules_per_row));
                                ui.add_space(4.0);
                            }

                            if sec == 0 {
                                self.draw_terminal_bar(
                                    ui,
                                    &enc,
                                    TerminalBarPos::Top,
                                    px_per_mm,
                                    &mut wiring_geom,
                                );
                                ui.add_space(14.0);
                            }

                            for row in 0..enc.rows {
                                let rail_idx = enc.rail_index(sec, row);
                                if rail_idx < self.project.rows.len() {
                                    self.draw_din_rail(
                                        ui,
                                        &enc,
                                        rail_idx,
                                        px_per_mm,
                                        rail_height_px,
                                        &mut wiring_geom,
                                    );
                                    ui.add_space(24.0);
                                }
                            }

                            if sec == 0 {
                                self.draw_terminal_bar(
                                    ui,
                                    &enc,
                                    TerminalBarPos::Bottom,
                                    px_per_mm,
                                    &mut wiring_geom,
                                );
                                ui.add_space(12.0);
                            }
                        });
                    }
                    // Правый боковой кабель-канал для проводов между рядами
                    ui.add_space(34.0);
                });
                self.draw_wires_overlay(ui, &wiring_geom);
            });

            // Плавающий бейдж перетаскиваемого модуля (с рейки или из каталога) и завершение переноса
            if self.dragging_device_id.is_some() || self.dragging_catalog_item.is_some() {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                if let Some(pos) = ctx.pointer_interact_pos() {
                    let base_label = if let Some(drag_id) = self.dragging_device_id {
                        self.find_device_location(drag_id)
                            .map(|(r_i, d_i)| {
                                let dev = &self.project.rows[r_i].devices[d_i];
                                format!("{} • {}", dev.designation, dev.article)
                            })
                            .or_else(|| {
                                self.find_terminal_location(drag_id).map(|(bar, t_i)| {
                                    let dev = &self.terminal_bar_devices(bar)[t_i];
                                    format!("{} • {} (планка)", dev.designation, dev.article)
                                })
                            })
                    } else {
                        self.dragging_catalog_item.as_ref().map(|t| {
                            if t.is_terminal_bar_device() {
                                format!("+ {} ({:.0}мм • на планку)", t.article, t.physical_width_mm())
                            } else {
                                format!("+ {} ({:.1}М)", t.article, t.width_modules_f32())
                            }
                        })
                    };

                    if let Some(mut label) = base_label {
                        let blocked = (self.drop_target.is_some() && !self.drop_can_fit)
                            || (self.terminal_drop_target.is_some() && !self.terminal_drop_can_fit);
                        if blocked {
                            label.push_str(" • Немає місця");
                        }
                        let ghost_painter = ctx.layer_painter(egui::LayerId::new(
                            egui::Order::Tooltip,
                            egui::Id::new("drag_ghost"),
                        ));
                        let badge = egui::Rect::from_min_size(
                            pos + egui::vec2(12.0, -14.0),
                            egui::vec2((label.chars().count() as f32 * 6.8 + 18.0).clamp(96.0, 260.0), 26.0),
                        );
                        let bg = if blocked {
                            egui::Color32::from_rgba_unmultiplied(185, 28, 28, 235)
                        } else {
                            egui::Color32::from_rgba_unmultiplied(30, 64, 175, 225)
                        };
                        ghost_painter.rect_filled(badge, 5.0_f32, bg);
                        ghost_painter.rect_stroke(
                            badge,
                            5.0_f32,
                            egui::Stroke::new(1.2_f32, egui::Color32::WHITE),
                        );
                        ghost_painter.text(
                            badge.center(),
                            egui::Align2::CENTER_CENTER,
                            label,
                            egui::FontId::proportional(11.0),
                            egui::Color32::WHITE,
                        );
                    }
                }

                if ctx.input(|i| !i.pointer.primary_down()) {
                    if let Some(drag_id) = self.dragging_device_id.take() {
                        if let Some((target_bar, insert_idx)) = self.terminal_drop_target {
                            self.move_terminal_to(drag_id, target_bar, insert_idx);
                        } else if let Some((target_rail, insert_idx)) = self.drop_target {
                            self.move_device_to(drag_id, target_rail, insert_idx);
                        }
                    } else if let Some(tpl) = self.dragging_catalog_item.take() {
                        if tpl.is_terminal_bar_device() {
                            if let Some((target_bar, insert_idx)) = self.terminal_drop_target {
                                self.place_terminal_on_bar(&tpl, target_bar, Some(insert_idx));
                            }
                        } else if let Some((target_rail, insert_idx)) = self.drop_target {
                            self.place_device_at(&tpl, target_rail, Some(insert_idx));
                        }
                    }
                    self.drop_target = None;
                    self.drop_can_fit = true;
                    self.terminal_drop_target = None;
                    self.terminal_drop_can_fit = true;
                }
            }
        });

        // Модальный диалог подтверждения сохранения при выходе
        if self.show_exit_dialog {
            egui::Window::new("Зберегти зміни?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.add_space(4.0);
                    ui.label("У проєкті є незбережені зміни.");
                    ui.label("Зберегти проєкт перед виходом із програми?");
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let save_btn = egui::Button::new(
                            egui::RichText::new("Зберегти і вийти")
                                .color(egui::Color32::WHITE)
                                .strong(),
                        )
                        .fill(egui::Color32::from_rgb(37, 99, 235));
                        if ui.add(save_btn).clicked() {
                            if self.action_save() {
                                self.show_exit_dialog = false;
                                self.allowed_to_close = true;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }

                        let discard_btn = egui::Button::new(
                            egui::RichText::new("Вийти без збереження")
                                .color(egui::Color32::from_rgb(185, 28, 28)),
                        );
                        if ui.add(discard_btn).clicked() {
                            self.show_exit_dialog = false;
                            self.allowed_to_close = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }

                        if ui.button("Скасувати").clicked() {
                            self.show_exit_dialog = false;
                        }
                    });
                    ui.add_space(4.0);
                });
        }
    }
}

fn load_json_or_panic<T: serde::de::DeserializeOwned>(path: &str) -> T {
    let text = fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("Не вдалося прочитати {path} (запускай із папки проєкту): {e}"));
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("Помилка розбору JSON у {path}: {e}"))
}

fn load_json_optional<T: serde::de::DeserializeOwned>(path: &str) -> Option<T> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}
