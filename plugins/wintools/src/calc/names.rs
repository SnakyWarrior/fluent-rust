//! What the calculator's modes and keys are called.
use super::ui::Mode;
use winrust_common::t;

/// The mode's name and its shortcut, as the menu shows them.
pub(super) fn mode_label(mode: Mode) -> &'static str {
    match mode {
        Mode::Standard => t!("Обычный\tCtrl+1", "Standard\tCtrl+1", ja: "標準\tCtrl+1", pt: "Padrão\tCtrl+1", zh: "标准\tCtrl+1", cs: "Standardní\tCtrl+1", ko: "표준\tCtrl+1", tw: "標準\tCtrl+1", uk: "Звичайний\tCtrl+1", ar: "القياسي\tCtrl+1", es: "Estándar\tCtrl+1", fr: "Standard\tCtrl+1", de: "Standard\tStrg+1", tr: "Standart\tCtrl+1", pl: "Standardowy\tCtrl+1"),
        Mode::Scientific => t!("Инженерный\tCtrl+2", "Scientific\tCtrl+2", ja: "関数電卓\tCtrl+2", pt: "Científica\tCtrl+2", zh: "科学\tCtrl+2", cs: "Vědecká\tCtrl+2", ko: "공학용\tCtrl+2", tw: "工程\tCtrl+2", uk: "Інженерний\tCtrl+2", ar: "العلمي\tCtrl+2", es: "Científica\tCtrl+2", fr: "Scientifique\tCtrl+2", de: "Wissenschaftlich\tStrg+2", tr: "Bilimsel\tCtrl+2", pl: "Naukowy\tCtrl+2"),
        Mode::Programmer => t!("Программист\tCtrl+3", "Programmer\tCtrl+3", ja: "プログラマー\tCtrl+3", pt: "Programador\tCtrl+3", zh: "程序员\tCtrl+3", cs: "Programátorská\tCtrl+3", ko: "프로그래머\tCtrl+3", tw: "程式設計師\tCtrl+3", uk: "Програміст\tCtrl+3", ar: "المبرمج\tCtrl+3", es: "Programador\tCtrl+3", fr: "Programmeur\tCtrl+3", de: "Programmierer\tStrg+3", tr: "Programcı\tCtrl+3", pl: "Programisty\tCtrl+3"),
        Mode::Converter => t!("Конвертер\tCtrl+4", "Converter\tCtrl+4", ja: "単位変換\tCtrl+4", pt: "Conversor\tCtrl+4", zh: "单位换算\tCtrl+4", cs: "Převodník\tCtrl+4", ko: "변환기\tCtrl+4", tw: "單位轉換器\tCtrl+4", uk: "Конвертер\tCtrl+4", ar: "المحوّل\tCtrl+4", es: "Conversor\tCtrl+4", fr: "Convertisseur\tCtrl+4", de: "Umrechner\tStrg+4", tr: "Dönüştürücü\tCtrl+4", pl: "Konwerter\tCtrl+4"),
    }
}

/// What a key says; its name stays what it types.
pub(super) fn face(key: &str) -> &str {
    match key {
        "/" => "÷",
        "*" => "×",
        "-" => "−",
        "sqrt" => "√x",
        "^" => "xʸ",
        k => k,
    }
}
