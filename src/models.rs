use serde::{Deserialize, Serialize};

fn default_sections() -> usize {
    1
}

fn default_height_mm() -> f32 {
    85.0
}

/// Категория модульного аппарата.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceCategory {
    Breaker,   // Автоматический выключатель
    Rcd,       // УЗО
    Rcbo,      // Дифавтомат
    Switch,    // Рубильник / выключатель нагрузки
    Relay,     // Реле напряжения, контактор, импульсное реле
    Spd,       // УЗИП
    Accessory, // Клеммы, кросс-модули, заглушки
}

impl DeviceCategory {
    pub fn label_ru(&self) -> &'static str {
        match self {
            DeviceCategory::Breaker => "Автомати",
            DeviceCategory::Rcd => "ПЗВ",
            DeviceCategory::Rcbo => "Дифавтомати",
            DeviceCategory::Switch => "Рубильники",
            DeviceCategory::Relay => "Реле / контактори",
            DeviceCategory::Spd => "ПЗІП",
            DeviceCategory::Accessory => "Інше / резерв",
        }
    }

    pub fn all() -> &'static [DeviceCategory] {
        &[
            DeviceCategory::Breaker,
            DeviceCategory::Rcd,
            DeviceCategory::Rcbo,
            DeviceCategory::Switch,
            DeviceCategory::Relay,
            DeviceCategory::Spd,
            DeviceCategory::Accessory,
        ]
    }
}

/// Шаблон аппарата из открытого каталога (`data/catalog.json`).
/// Ширина хранится в полумодулях (1 полумодуль = 9 мм, 1М = 2, 1.5М = 3).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceTemplate {
    pub article: String,
    pub brand: String,
    pub name: String,
    pub category: DeviceCategory,
    pub width_half_modules: u16,
    /// Необязательная точная ширина в мм для немодульных устройств (например, РБД-125 = 29 мм).
    #[serde(default)]
    pub width_mm: Option<f32>,
    /// Реальная высота корпуса в миллиметрах (стандартный модульный автомат = 85 мм).
    #[serde(default = "default_height_mm")]
    pub height_mm: f32,
    pub default_rating: String,
    pub default_prefix: String,
    pub poles: String,
}

impl DeviceTemplate {
    pub fn physical_width_mm(&self) -> f32 {
        self.width_mm.unwrap_or(self.width_half_modules as f32 * 9.0)
    }

    /// Клеммники Hager QuickConnect (KN..N / KN..E / KN..P) устанавливаются на отдельную клеммную планку VZ463.
    pub fn is_terminal_bar_device(&self) -> bool {
        let art = self.article.to_uppercase();
        art.starts_with("KN")
            && art.len() >= 4
            && (art.ends_with('N') || art.ends_with('E') || art.ends_with('P'))
    }

    pub fn width_modules_f32(&self) -> f32 {
        self.physical_width_mm() / 18.0
    }
}

/// Описание корпуса щита (`data/enclosures.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnclosurePreset {
    pub id: String,
    pub name: String,
    pub series: String,
    /// Количество вертикальных секций (например, 1 для Volta, 2 для FWB42S).
    /// Если поле не указано в JSON, serde подставит 1 через `default_sections`.
    #[serde(default = "default_sections")]
    pub sections: usize,
    /// Количество DIN-реек в одной секции.
    pub rows: usize,
    /// Модулей на одной DIN-рейке внутри секции (для FWB42S это 12М).
    pub modules_per_row: u16,
    /// Высота полосы маркировки в миллиметрах (35.0 для Volta, 21.0 для Univers).
    pub strip_height_mm: f32,
    /// Шаг полумодуля в миллиметрах (9.0 мм => 18.0 мм на 1 модуль).
    pub half_module_mm: f32,
}

impl EnclosurePreset {
    pub fn half_modules_per_row(&self) -> u16 {
        self.modules_per_row * 2
    }

    pub fn rail_width_mm(&self) -> f32 {
        self.half_modules_per_row() as f32 * self.half_module_mm
    }

    pub fn total_rails(&self) -> usize {
        self.sections.max(1) * self.rows
    }

    pub fn total_modules(&self) -> usize {
        self.total_rails() * self.modules_per_row as usize
    }

    /// Индекс рейки в плоском массиве `project.rows`: сначала вся Секция 1 (сверху вниз), потом Секция 2.
    pub fn rail_index(&self, section: usize, row: usize) -> usize {
        section * self.rows + row
    }

    /// Короткое название рейки для кнопок и заголовков.
    pub fn rail_label(&self, rail_idx: usize) -> String {
        if self.sections <= 1 {
            format!("Ряд {}", rail_idx + 1)
        } else {
            let sec = rail_idx / self.rows + 1;
            let row = rail_idx % self.rows + 1;
            format!("Секція {} • Ряд {}", sec, row)
        }
    }

    /// Компактная метка для кнопок переноса в инспекторе (например, `С1-Р2`).
    pub fn rail_short_label(&self, rail_idx: usize) -> String {
        if self.sections <= 1 {
            format!("{}", rail_idx + 1)
        } else {
            let sec = rail_idx / self.rows + 1;
            let row = rail_idx % self.rows + 1;
            format!("С{}-Р{}", sec, row)
        }
    }
}

/// Словарь помещений и потребителей (`data/presets.json`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LabelPresets {
    pub rooms: Vec<String>,
    pub loads: Vec<String>,
}

fn default_cos_phi() -> f32 {
    0.95
}

fn default_phase() -> String {
    "L1".to_string()
}

/// Конкретный аппарат, установленный на DIN-рейку в проекте.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedDevice {
    pub id: u64,
    pub article: String,
    pub brand: String,
    pub name: String,
    pub category: DeviceCategory,
    pub width_half_modules: u16,
    #[serde(default)]
    pub width_mm: Option<f32>,
    #[serde(default = "default_height_mm")]
    pub height_mm: f32,
    pub poles: String,
    pub designation: String,
    pub rating: String,
    pub room: String,
    pub load_label: String,
    pub note: String,
    /// ID вышестоящего аппарата основного ввода / Ввод I (`None` = внешний ввод / сеть).
    #[serde(default)]
    pub parent_id: Option<u64>,
    /// ID вышестоящего аппарата резервного ввода / Ввод II для АВР (`None` = внешний ввод / генератор).
    #[serde(default)]
    pub reserve_parent_id: Option<u64>,
    /// Марка и сечение отходящего кабеля (например, `ВВГнг 3x2.5`).
    #[serde(default)]
    pub cable: String,
    /// Номер группы для таблицы ГОСТ (например, `гр.1`).
    #[serde(default)]
    pub group_no: String,
    /// Установленная мощность линии Pуст, кВт.
    #[serde(default)]
    pub power_kw: f32,
    /// Коэффициент мощности cos φ (по умолчанию 0.95).
    #[serde(default = "default_cos_phi")]
    pub cos_phi: f32,
    /// Фаза подключения (`L1`, `L2`, `L3` или `L1,L2,L3`).
    #[serde(default = "default_phase")]
    pub phase: String,
    /// Длина отходящего кабеля, м.
    #[serde(default)]
    pub cable_len_m: f32,
}

impl PlacedDevice {
    pub fn physical_width_mm(&self) -> f32 {
        self.width_mm.unwrap_or(self.width_half_modules as f32 * 9.0)
    }

    /// Является ли аппарат автоматическим переключателем ввода резерва (АВР: 2 ввода + 1 выход).
    pub fn is_ats(&self) -> bool {
        let art = self.article.to_uppercase();
        art.starts_with("APRV")
            || art.starts_with("TOQ5")
            || self.designation.to_uppercase().starts_with("ATS")
    }

    /// Является ли аппарат независимым расцепителем (DA ETIMAT 10 / MX).
    pub fn is_shunt_trip(&self) -> bool {
        let art = self.article.to_uppercase();
        art.starts_with("DA-ETIMAT")
            || art.starts_with("DA ")
            || self.designation.to_uppercase().starts_with("MX")
    }

    /// Количество силовых полюсов для косых засечек на однолинейной схеме ГОСТ (1..=4).
    pub fn pole_count(&self) -> usize {
        let p = self.poles.to_uppercase();
        if p.contains("3P+N") || p.contains("4P") {
            4
        } else if p.contains("3P") {
            3
        } else if p.contains("1P+N") || p.contains("2P") {
            2
        } else {
            1
        }
    }

    /// Является ли линия трехфазной (по полюсности или выбранной фазе).
    pub fn is_three_phase(&self) -> bool {
        self.phase.contains("3") && self.phase.contains("1")
            || self.poles.contains('3')
            || self.poles.contains('4')
    }

    /// Расчетный ток линии Iрасч, А (230 В для 1Ф и 400 В для 3Ф).
    pub fn calc_current_a(&self) -> f32 {
        if self.power_kw <= 0.0 {
            return 0.0;
        }
        let cosphi = self.cos_phi.clamp(0.5, 1.0);
        if self.is_three_phase() {
            (self.power_kw * 1000.0) / (1.73205_f32 * 400.0 * cosphi)
        } else {
            (self.power_kw * 1000.0) / (230.0 * cosphi)
        }
    }
}

/// Одна DIN-рейка (внутри своей секции).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DinRow {
    pub devices: Vec<PlacedDevice>,
}

impl DinRow {
    pub fn used_width_mm(&self) -> f32 {
        let sum: f32 = self.devices.iter().map(|d| d.physical_width_mm()).sum();
        if sum <= 0.0 { 0.0 } else { sum }
    }
}


/// Стандартные цвета монтажных проводов (ПУЭ / ДСТУ / IEC 60446).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WireColor {
    L1,      // Коричневый
    L2,      // Черный
    L3,      // Серый
    N,       // Синий
    PE,      // Желто-зеленый
    Control, // Красный (управление / пожар)
    Orange,  // Оранжевый (резерв / автоматика)
}

impl WireColor {
    pub fn all() -> &'static [WireColor] {
        &[
            WireColor::L1,
            WireColor::L2,
            WireColor::L3,
            WireColor::N,
            WireColor::PE,
            WireColor::Control,
            WireColor::Orange,
        ]
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            WireColor::L1 => "L1",
            WireColor::L2 => "L2",
            WireColor::L3 => "L3",
            WireColor::N => "N",
            WireColor::PE => "PE",
            WireColor::Control => "Кер.",
            WireColor::Orange => "Рез.",
        }
    }

    pub fn full_label_ru(&self) -> &'static str {
        match self {
            WireColor::L1 => "L1 (жовтий)",
            WireColor::L2 => "L2 (зелений)",
            WireColor::L3 => "L3 (червоний)",
            WireColor::N => "N (синій)",
            WireColor::PE => "PE (жовто-зелений)",
            WireColor::Control => "Керування / пожежа (фіолетовий)",
            WireColor::Orange => "Резерв / автоматика (помаранчевий)",
        }
    }

    pub fn rgb(&self) -> (u8, u8, u8) {
        match self {
            WireColor::L1 => (234, 179, 8),   // Желтый (A / L1)
            WireColor::L2 => (22, 163, 74),   // Зеленый (B / L2)
            WireColor::L3 => (220, 38, 38),   // Красный (C / L3)
            WireColor::N => (37, 99, 235),    // Синий (N)
            WireColor::PE => (21, 128, 61),   // Желто-зеленый (PE)
            WireColor::Control => (147, 51, 234), // Фиолетовый (управление / ППКП)
            WireColor::Orange => (234, 88, 12),   // Оранжевый (резерв)
        }
    }

    pub fn needs_dark_text(&self) -> bool {
        matches!(self, WireColor::L1)
    }
}

/// Сторона подключения клеммы на модульном аппарате.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TerminalSide {
    Top,
    Bottom,
}

impl TerminalSide {
    pub fn label_ru(&self) -> &'static str {
        match self {
            TerminalSide::Top => "верх",
            TerminalSide::Bottom => "низ",
        }
    }
}

/// Адрес конкретной клеммы (аппарат + верх/низ + номер клеммы слева направо с 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TerminalRef {
    pub device_id: u64,
    pub side: TerminalSide,
    pub index: usize,
}

fn default_wire_section() -> String {
    "6 мм²".to_string()
}

fn default_next_wire_id() -> u64 {
    1
}

/// Графическое соединение проводом между двумя клеммами на монтажной схеме щита.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireConnection {
    pub id: u64,
    pub from: TerminalRef,
    pub to: TerminalRef,
    pub color: WireColor,
    #[allow(dead_code)]
    #[serde(default = "default_wire_section")]
    pub section: String,
    /// Номер дорожки в кабель-канале (-4..=4), чтобы параллельные провода не сливались.
    #[serde(default)]
    pub lane: i8,
    #[serde(default)]
    pub label: String,
    /// Ручной сдвиг 1-го горизонтального участка провода мышкой (в мм).
    #[serde(default)]
    pub offset_y1_mm: f32,
    /// Ручной сдвиг вертикального участка провода мышкой (в мм).
    #[serde(default)]
    pub offset_x_mm: f32,
    /// Ручной сдвиг 2-го горизонтального участка провода мышкой (в мм).
    #[serde(default)]
    pub offset_y2_mm: f32,
}


/// Полюсність фазної з'єднувальної шини-гребінки Hager KDN (вилка).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BusbarPoles {
    P1,
    P2,
    P3,
}

impl BusbarPoles {
    pub fn all() -> &'static [BusbarPoles] {
        &[BusbarPoles::P1, BusbarPoles::P2, BusbarPoles::P3]
    }

    pub fn article(self) -> &'static str {
        match self {
            BusbarPoles::P1 => "KDN163B",
            BusbarPoles::P2 => "KDN263A",
            BusbarPoles::P3 => "KDN380A",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            BusbarPoles::P1 => "1P (KDN163B)",
            BusbarPoles::P2 => "2P (KDN263A)",
            BusbarPoles::P3 => "3P (KDN380A)",
        }
    }

    pub fn name_uk(self) -> &'static str {
        match self {
            BusbarPoles::P1 => "Шина фазна 1P 10мм² 63А 57M (вилка)",
            BusbarPoles::P2 => "Шина фазна 2P 10мм² 63А 12M (вилка)",
            BusbarPoles::P3 => "Шина фазна 3P 16мм² 80А 12M (вилка)",
        }
    }

    pub fn marking(self) -> &'static str {
        match self {
            BusbarPoles::P1 => ":hager  KDN163B  AC 230/400V  10mm²  CE",
            BusbarPoles::P2 => ":hager  KDN263A  AC 230/400V  10mm²  CE",
            BusbarPoles::P3 => ":hager  KDN380A  AC 230/400V  16mm²  CE",
        }
    }

    pub fn pole_count(self) -> u8 {
        match self {
            BusbarPoles::P1 => 1,
            BusbarPoles::P2 => 2,
            BusbarPoles::P3 => 3,
        }
    }

    pub fn nominal_length_mm(self) -> f32 {
        match self {
            BusbarPoles::P1 => 1000.0,
            BusbarPoles::P2 => 210.0,
            BusbarPoles::P3 => 210.0,
        }
    }

    pub fn nominal_modules(self) -> f32 {
        match self {
            BusbarPoles::P1 => 57.0,
            BusbarPoles::P2 => 12.0,
            BusbarPoles::P3 => 12.0,
        }
    }
}

fn default_next_busbar_id() -> u64 {
    1
}

fn default_label_print_scale_pct() -> f32 {
    100.0
}

/// Фазна з'єднувальна шина-гребінка (вилка Hager KDN), встановлена на клеми ряду DIN-рейки.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombBusbar {
    pub id: u64,
    pub rail_idx: usize,
    pub side: TerminalSide,
    pub poles: BusbarPoles,
    pub start_mm: f32,
    pub length_mm: f32,
    #[serde(default)]
    pub note: String,
}

/// Весь проект электрощита, который сохраняется в JSON-файл.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub title: String,
    pub enclosure_id: String,
    pub rows: Vec<DinRow>,
    pub next_device_id: u64,
    /// Графические соединения проводов на монтажной схеме щита.
    #[serde(default)]
    pub wires: Vec<WireConnection>,
    #[serde(default = "default_next_wire_id")]
    pub next_wire_id: u64,
    /// Верхня клемна планка N/PE/L (типу Hager VZ463).
    #[serde(default)]
    pub top_terminals: Vec<PlacedDevice>,
    /// Нижня клемна планка N/PE/L (типу Hager VZ463).
    #[serde(default)]
    pub bottom_terminals: Vec<PlacedDevice>,
    /// Фазні з'єднувальні шини-гребінки (Hager KDN163B / KDN263A / KDN380A).
    #[serde(default)]
    pub busbars: Vec<CombBusbar>,
    #[serde(default = "default_next_busbar_id")]
    pub next_busbar_id: u64,
    /// Корекція масштабу друку наліпок 1:1 у відсотках (100.0 = без корекції).
    #[serde(default = "default_label_print_scale_pct")]
    pub label_print_scale_pct: f32,
    /// Чи друкувати контрольну шкалу 100 мм внизу аркуша наліпок.
    #[serde(default)]
    pub show_label_ruler: bool,
}

impl Project {
    pub fn new(enclosure: &EnclosurePreset) -> Self {
        Self {
            title: "Щит розподільний ЩР-1".to_string(),
            enclosure_id: enclosure.id.clone(),
            rows: vec![DinRow::default(); enclosure.total_rails()],
            next_device_id: 1,
            wires: Vec::new(),
            next_wire_id: 1,
            top_terminals: Vec::new(),
            bottom_terminals: Vec::new(),
            busbars: Vec::new(),
            next_busbar_id: 1,
            label_print_scale_pct: 100.0,
            show_label_ruler: false,
        }
    }

    pub fn resize_rows(&mut self, new_total_rails: usize) {
        self.rows.resize_with(new_total_rails, DinRow::default);
    }

    pub fn next_designation(&self, prefix: &str) -> String {
        let count = self
            .rows
            .iter()
            .flat_map(|r| r.devices.iter())
            .chain(self.top_terminals.iter())
            .chain(self.bottom_terminals.iter())
            .filter(|d| d.designation.starts_with(prefix))
            .count();
        format!("{}{}", prefix, count + 1)
    }

    /// Все установленные аппараты щита в одном списке (для выбора питания и построения схемы).
    pub fn all_devices(&self) -> Vec<&PlacedDevice> {
        self.rows.iter().flat_map(|r| r.devices.iter()).collect()
    }

    /// Проверяет, не создаст ли привязка `device_id -> candidate_parent` цикл в графе питания
    /// (учитывает оба входа АВР: основной `parent_id` и резервный `reserve_parent_id`).
    pub fn would_create_cycle(&self, device_id: u64, candidate_parent: u64) -> bool {
        if device_id == candidate_parent {
            return true;
        }
        let all = self.all_devices();
        let mut stack = vec![candidate_parent];
        let mut seen = std::collections::HashSet::new();
        while let Some(cid) = stack.pop() {
            if cid == device_id {
                return true;
            }
            if !seen.insert(cid) {
                continue;
            }
            if let Some(dev) = all.iter().find(|d| d.id == cid) {
                if let Some(p) = dev.parent_id {
                    stack.push(p);
                }
                if let Some(rp) = dev.reserve_parent_id {
                    stack.push(rp);
                }
            }
        }
        false
    }
}
