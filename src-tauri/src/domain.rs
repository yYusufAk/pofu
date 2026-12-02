use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Difficulty {
    Easy = 1,
    Medium = 2,
    Hard = 3,
}

impl Difficulty {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Easy,
            3 => Self::Hard,
            _ => Self::Medium,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TaskStatus {
    Open,
    Done,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Intensity {
    Calm,
    Balanced,
    Insistent,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Chronotype {
    DefinitelyMorning,
    ModeratelyMorning,
    Neither,
    ModeratelyEvening,
    DefinitelyEvening,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub title: String,
    pub difficulty: Difficulty,
    pub due_at: Option<i64>,
    pub first_step: Option<String>,
    pub why: Option<String>,
    pub when_where: Option<String>,
    pub status: TaskStatus,
    pub snooze_count: u32,
    pub snoozed_until: Option<i64>,
    pub started_at: Option<i64>,
    pub parent_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub completed_at: Option<i64>,
    /// "Günün en önemli 3 işi": hangi uyanık gün için seçildi (YYYY-AA-GG) ve kaçıncı sırada.
    #[serde(default)]
    pub picked_day: Option<String>,
    #[serde(default)]
    pub picked_rank: Option<u8>,
    /// Bu işe toplam çalışılan dakika (sayaç + elle girilen); listede doldurulur.
    #[serde(default)]
    pub worked_min: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NewTask {
    pub title: String,
    pub difficulty: Difficulty,
    pub due_at: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct TaskPatch {
    pub title: Option<String>,
    pub difficulty: Option<Difficulty>,
    #[serde(default, with = "::serde_with::rust::double_option")]
    pub due_at: Option<Option<i64>>,
    #[serde(default, with = "::serde_with::rust::double_option")]
    pub first_step: Option<Option<String>>,
    #[serde(default, with = "::serde_with::rust::double_option")]
    pub why: Option<Option<String>>,
    #[serde(default, with = "::serde_with::rust::double_option")]
    pub when_where: Option<Option<String>>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DayProfile {
    pub wake_min: u16,
    pub sleep_min: u16,
    pub rmeq_score: u8,
    pub chronotype: Chronotype,
    /// Cevaplardan öğrenilmiş zirve kayması (dakika, ±120).
    #[serde(default)]
    pub learned_shift_min: i16,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub intensity: Intensity,
    pub sound_enabled: bool,
    pub quiet_until: Option<i64>,
    /// Günde en fazla kaç yeni kart tanıtılır.
    #[serde(default = "default_new_per_day")]
    pub new_per_day: u8,
    /// Pofu maskotu gösterilsin mi.
    #[serde(default = "default_true")]
    pub mascot_enabled: bool,
    #[serde(default)]
    pub theme: Theme,
    /// "Başladım" deyince odak sayacı açılsın mı.
    #[serde(default = "default_true")]
    pub focus_on_start: bool,
    /// Odak süresi (dakika); 0 = serbest.
    #[serde(default = "default_focus_min")]
    pub focus_min: u16,
    #[serde(default = "default_break_min")]
    pub break_min: u16,
    #[serde(default = "default_true")]
    pub morning_plan: bool,
    #[serde(default = "default_true")]
    pub evening_close: bool,
    #[serde(default = "default_true")]
    pub welcome_summary: bool,
    /// Soru-cevap kartlarında cevabı yazarak çalış.
    #[serde(default)]
    pub typed_answers: bool,
    /// Pop-up'lara verilen cevaplardan verimli saatleri öğren.
    #[serde(default = "default_true")]
    pub learn_hours: bool,
    /// Haftalık dolu saatler: bu aralıklarda hiçbir hatırlatma gelmez.
    #[serde(default)]
    pub busy: Vec<crate::engine::busy::BusyRange>,
    /// "Şimdi müsaitim" denmişse dolu saatler bu ana kadar yok sayılır.
    #[serde(default)]
    pub busy_off_until: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

fn default_new_per_day() -> u8 {
    15
}

fn default_focus_min() -> u16 {
    25
}

fn default_break_min() -> u16 {
    5
}

fn default_true() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            intensity: Intensity::Insistent,
            sound_enabled: true,
            quiet_until: None,
            new_per_day: default_new_per_day(),
            mascot_enabled: true,
            theme: Theme::System,
            focus_on_start: true,
            focus_min: default_focus_min(),
            break_min: default_break_min(),
            morning_plan: true,
            evening_close: true,
            welcome_summary: true,
            typed_answers: false,
            learn_hours: true,
            busy: Vec::new(),
            busy_off_until: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: String,
    pub title: String,
    pub rule: crate::engine::recurrence::Rule,
    pub flex_min: Option<u16>,
    pub paused: bool,
    pub next_fire_at: Option<i64>,
    pub snoozed_until: Option<i64>,
    pub skipped_day: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NewReminder {
    pub title: String,
    pub rule: crate::engine::recurrence::Rule,
    pub flex_min: Option<u16>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReminderPatch {
    pub title: Option<String>,
    pub rule: Option<crate::engine::recurrence::Rule>,
    #[serde(default, with = "::serde_with::rust::double_option")]
    pub flex_min: Option<Option<u16>>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CardKind {
    Qa,
    Exposure,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub kind: CardKind,
    pub front: String,
    pub back: Option<String>,
    pub pair_id: Option<String>,
    pub deck: String,
    pub state: crate::engine::fsrs::CardState,
    pub stability: Option<f64>,
    pub difficulty: Option<f64>,
    pub due_at: Option<i64>,
    pub last_review_at: Option<i64>,
    pub reps: u32,
    pub lapses: u32,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NewCard {
    pub kind: CardKind,
    pub front: String,
    pub back: Option<String>,
    #[serde(default)]
    pub reverse: bool,
    /// Kategori adı; boşsa "Genel". Yoksa oluşturulur.
    #[serde(default)]
    pub deck: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Deck {
    pub name: String,
    pub total: u32,
    pub due: u32,
    pub fresh: u32,
    /// Sınav günü (YYYY-AA-GG), geçmiş olabilir.
    pub exam_day: Option<String>,
    /// Sınav yaklaşıyorsa hazırlık durumu (geçmişse None).
    pub exam: Option<ExamInfo>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExamInfo {
    /// Sınava kalan gün (0 = bugün).
    pub days_left: i64,
    /// Şu an sınav olsa hatırlanacak kartların tahmini oranı (0–1; hiç çalışılmamış kart 0 sayılır).
    pub readiness: f64,
    /// Bugün tanıtılması gereken yeni kart (toplam) ve kalanı.
    pub new_goal: u32,
    pub new_left: u32,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DeckCounts {
    pub due: u32,
    pub new_available: u32,
    pub total: u32,
}
