use super::codec::{decode, mostly_lf};
use super::state::{CUR, DOCS, Doc, invalidate_place, main_h, name, titles};
use crate::gui::*;
use winrust_common::{ask, kit::form::{self, Event, Field, Form, What}, t, tf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Choice {
    Reload,
    Compare,
    SaveAs,
    Cancel,
}

/// The file changed on disk: ask what to do with the open tab. Esc = cancel, Enter = reload.
pub(super) fn external_choice(owner: HWND, name: &str) -> Choice {
    const COMPARE: i32 = 100;
    const SAVE_AS: i32 = 101;
    let text = tf!(
        "«{name}» изменён на диске. Загрузить его, сравнить или сохранить в другой файл?",
        "'{name}' changed on disk. Reload it, compare, or save to another file?", ar: "تغيّر '{name}' على القرص. إعادة تحميله أو مقارنته أو حفظه في ملف آخر؟",
        ja: "「{name}」がディスク上で変更されました。再読み込み、比較、または別のファイルに保存しますか?", pt: "'{name}' foi alterado no disco. Recarregar, comparar ou salvar em outro arquivo?", zh: "「{name}」已在磁盘上被修改。要重新加载、比较，还是另存为其他文件？", cs: "Soubor „{name}“ byl na disku změněn. Znovu jej načíst, porovnat, nebo uložit do jiného souboru?", ko: "'{name}' 파일이 디스크에서 변경되었습니다. 다시 불러오거나 비교하거나 다른 파일로 저장할까요?",
        tw: "「{name}」已在磁碟上變更。要重新載入、比較，或另存到其他檔案嗎？", uk: "«{name}» змінено на диску. Перезавантажити його, порівняти чи зберегти в інший файл?", es: "«{name}» cambió en el disco. ¿Recargarlo, compararlo o guardar en otro archivo?", fr: "« {name} » a changé sur le disque. Le recharger, comparer ou enregistrer dans un autre fichier ?", de: "„{name}“ wurde auf dem Datenträger geändert. Neu laden, vergleichen oder in einer anderen Datei speichern?", tr: "\"{name}\" diskte değişti. Yeniden yüklensin mi, karşılaştırılsın mı, başka bir dosyaya mı kaydedilsin?", pl: "„{name}” zmienił się na dysku. Wczytać go ponownie, porównać czy zapisać do innego pliku?"
    );
    let page = ask::Page {
        heading: t!("Файл изменён вне Блокнота", "The file changed outside Notepad", ar: "تغيّر الملف خارج Notepad", ja: "ファイルがメモ帳の外で変更されました", pt: "O arquivo foi alterado fora do Bloco de Notas", zh: "文件已在记事本外被修改", cs: "Soubor byl změněn mimo Poznámkový blok", ko: "메모장 외부에서 파일이 변경되었습니다", tw: "檔案已在記事本外變更", uk: "Файл змінено поза межами Блокнота", es: "El archivo cambió fuera del Bloc de notas", fr: "Le fichier a été modifié hors du Bloc-notes", de: "Die Datei wurde außerhalb des Editors geändert", tr: "Dosya Not Defteri dışında değişti", pl: "Plik zmienił się poza Notatnikiem").into(),
        text,
        links: vec![(COMPARE, t!("Сравнить", "Compare", ar: "مقارنة", ja: "比較", pt: "Comparar", zh: "比较", cs: "Porovnat", ko: "비교", tw: "比較", uk: "Порівняти", es: "Comparar", fr: "Comparer", de: "Vergleichen", tr: "Karşılaştır", pl: "Porównaj").into()), (SAVE_AS, t!("Сохранить как…", "Save as…", ar: "حفظ باسم…", ja: "名前を付けて保存…", pt: "Salvar como…", zh: "另存为…", cs: "Uložit jako…", ko: "다른 이름으로 저장…", tw: "另存新檔…", uk: "Зберегти як…", es: "Guardar como…", fr: "Enregistrer sous…", de: "Speichern unter…", tr: "Farklı kaydet…", pl: "Zapisz jako…").into())],
        buttons: vec![(IDOK, t!("Загрузить с диска", "Reload from disk", ar: "إعادة التحميل من القرص", ja: "ディスクから再読み込み", pt: "Recarregar do disco", zh: "从磁盘重新加载", cs: "Znovu načíst z disku", ko: "디스크에서 다시 불러오기", tw: "從磁碟重新載入", uk: "Перезавантажити з диска", es: "Recargar del disco", fr: "Recharger", de: "Neu laden", tr: "Diskten yükle", pl: "Wczytaj z dysku").into()), (IDCANCEL, t!("Отмена", "Cancel", ar: "إلغاء الأمر", ja: "キャンセル", pt: "Cancelar", zh: "取消", cs: "Zrušit", ko: "취소", tw: "取消", uk: "Скасувати", es: "Cancelar", fr: "Annuler", de: "Abbrechen", tr: "İptal", pl: "Anuluj").into())],
        default: IDOK, cancel: Some(IDCANCEL), ..ask::Page::default()
    };
    let title = super::state::app_title_for(winrust_common::lang!()).to_string();
    match ask::show(ask::Ask { owner: ask::HWND0(owner), title, page, foreground: true, ..ask::Ask::default() }) {
        Some((IDOK, _)) => Choice::Reload,
        Some((COMPARE, _)) => Choice::Compare,
        Some((SAVE_AS, _)) => Choice::SaveAs,
        _ => Choice::Cancel,
    }
}

/// Puts the file's current bytes into the tab and clears the edited state. true = the tab matches the disk again.
pub(super) fn reload(d: &mut Doc, bytes: Vec<u8>) -> bool {
    let Some((s, enc)) = decode(&bytes) else {
        info(main_h(), &tf!("{}: это не текстовый файл", "{}: not a text file", ar: "{}: ليس ملفًا نصيًا", ja: "{}: テキスト ファイルではありません", pt: "{}: não é um arquivo de texto", zh: "{}：不是文本文件", cs: "{}: není textový soubor", ko: "{}: 텍스트 파일이 아닙니다", tw: "{}: 這不是文字檔案", uk: "{}: це не текстовий файл", es: "{}: no es un archivo de texto", fr: "{} : n’est pas un fichier texte", de: "{}: keine Textdatei", tr: "{}: metin dosyası değil", pl: "{}: to nie jest plik tekstowy", name(d)));
        return false;
    };
    let e = d.edit as HWND;
    let lf = mostly_lf(&s);
    set_text(e, &s);
    invalidate_place();
    send(e, EM_EMPTYUNDOBUFFER, 0, 0);
    send(e, EM_SETMODIFY, 0, 0);
    (d.enc, d.lf, d.disk, d.text_id, d.base_id) = (enc, lf, Some(bytes.into()), 0, 0);
    let updated = d.clone();
    DOCS.with_borrow_mut(|all| all[CUR.get()] = updated);
    titles();
    true
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Change {
    Same,
    Disk,
    Editor,
}

/// Line diff for the compare view: disk lines that differ come before the editor's replacement lines.
/// None when the two sides are too large for a line-by-line table.
pub(super) fn diff(disk: &str, editor: &str) -> Option<Vec<(Change, String)>> {
    let a: Vec<&str> = disk.split('\n').collect();
    let b: Vec<&str> = editor.split('\n').collect();
    let (mut start, mut end_a, mut end_b) = (0, a.len(), b.len());
    while start < end_a && start < end_b && a[start] == b[start] {
        start += 1;
    }
    while end_a > start && end_b > start && a[end_a - 1] == b[end_b - 1] {
        end_a -= 1;
        end_b -= 1;
    }
    let (mid_a, mid_b) = (&a[start..end_a], &b[start..end_b]);
    let (n, m) = (mid_a.len(), mid_b.len());
    if n.saturating_mul(m) > 4_000_000 {
        return None;
    }
    let mut out: Vec<(Change, String)> = a[..start].iter().map(|l| (Change::Same, (*l).to_string())).collect();
    let mut dp = vec![0u32; (n + 1) * (m + 1)];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i * (m + 1) + j] = if mid_a[i] == mid_b[j] {
                dp[(i + 1) * (m + 1) + j + 1] + 1
            } else {
                dp[(i + 1) * (m + 1) + j].max(dp[i * (m + 1) + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if mid_a[i] == mid_b[j] {
            out.push((Change::Same, mid_a[i].to_string()));
            i += 1;
            j += 1;
        } else if dp[(i + 1) * (m + 1) + j] >= dp[i * (m + 1) + j + 1] {
            out.push((Change::Disk, mid_a[i].to_string()));
            i += 1;
        } else {
            out.push((Change::Editor, mid_b[j].to_string()));
            j += 1;
        }
    }
    out.extend(mid_a[i..].iter().map(|l| (Change::Disk, (*l).to_string())));
    out.extend(mid_b[j..].iter().map(|l| (Change::Editor, (*l).to_string())));
    out.extend(a[end_a..].iter().map(|l| (Change::Same, (*l).to_string())));
    Some(out)
}

/// Side window with the line diff: `-` lines are only on disk, `+` lines only in Notepad.
pub(super) fn compare_view(owner: HWND, file: &str, disk: &str, editor: &str) {
    let Some(lines) = diff(disk, editor) else {
        info(owner, t!("Файл слишком велик для построчного сравнения.", "The file is too large to compare line by line.", ar: "الملف كبير جدًا للمقارنة سطرًا بسطر.", ja: "ファイルが大きすぎて行単位で比較できません。", pt: "O arquivo é grande demais para comparar linha por linha.", zh: "文件太大，无法逐行比较。", cs: "Soubor je příliš velký pro porovnání po řádcích.", ko: "파일이 너무 커서 줄 단위로 비교할 수 없습니다.", tw: "檔案太大，無法逐行比較。", uk: "Файл завеликий для порядкового порівняння.", es: "El archivo es demasiado grande para compararlo línea por línea.", fr: "Le fichier est trop grand pour être comparé ligne par ligne.", de: "Die Datei ist zu groß für einen zeilenweisen Vergleich.", tr: "Dosya satır satır karşılaştırmak için çok büyük.", pl: "Plik jest zbyt duży, aby porównać go wiersz po wierszu."));
        return;
    };
    let mut body = format!("{}\r\n", t!("- только на диске, + только в Блокноте", "- only on disk, + only in Notepad", ar: "- على القرص فقط، + في Notepad فقط", ja: "- ディスクのみ、+ メモ帳のみ", pt: "- apenas no disco, + apenas no Bloco de Notas", zh: "- 仅在磁盘上，+ 仅在记事本中", cs: "- pouze na disku, + pouze v Poznámkovém bloku", ko: "- 디스크에만 있음, + 메모장에만 있음", tw: "- 僅在磁碟上，+ 僅在記事本中", uk: "- лише на диску, + лише в Блокноті", es: "- solo en el disco, + solo en el Bloc de notas", fr: "- : seulement sur le disque, + : seulement dans le Bloc-notes", de: "- nur auf dem Datenträger, + nur im Editor", tr: "- yalnızca diskte, + yalnızca Not Defteri'nde", pl: "- tylko na dysku, + tylko w Notatniku"));
    for (kind, line) in &lines {
        let sign = match kind {
            Change::Same => ' ',
            Change::Disk => '-',
            Change::Editor => '+',
        };
        body.push_str(&format!("{sign} {line}\r\n"));
    }
    let title = tf!("Сравнение — {file}", "Compare — {file}", ar: "مقارنة — {file}", ja: "比較 — {file}", pt: "Comparar — {file}", zh: "比较 — {file}", cs: "Porovnat — {file}", ko: "비교 — {file}", tw: "比較 — {file}", uk: "Порівняння — {file}", es: "Comparar — {file}", fr: "Comparer — {file}", de: "Vergleichen — {file}", tr: "Karşılaştır — {file}", pl: "Porównanie — {file}");
    read_only_view(owner, &title, &body);
}

/// A scrollable view, deliberately outside DOCS and with no save or edit commands.
pub(super) fn read_only_view(owner: HWND, title: &str, body: &str) {
    let text = body.replace("\r\n", "\n").replace('\n', "\r\n");
    let form = Form { title: title.into(), wide: 760, read: true, fields: vec![Field { text, what: What::Read, ..Field::default() }], ..Form::default() };
    form::run(owner, form, &mut |_, event| matches!(event, Event::Ok));
}

