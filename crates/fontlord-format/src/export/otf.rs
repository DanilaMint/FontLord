//! Экспорт в формат OpenType (`.otf`).
//!
//! **Отклонение от плана.** Крейт `write-fonts` 0.56 не умеет собирать
//! таблицу `CFF ` (в нём есть только разбор CFF2), поэтому полноценный
//! OpenType-шрифт с кубическими контурами построить нечем. Согласно
//! плану Б `.otf` собирается как OpenType-контейнер (`sfnt` с сигнатурой
//! `OTTO`), в котором контуры записаны в таблицах `glyf`/`loca`, то есть
//! используется квадратичное представление контуров, как в TrueType.
//!
//! Такой файл читается как OpenType-шрифт, но не содержит таблицы `CFF `,
//! поэтому некоторые редакторы (например, Adobe) не смогут его открыть.
//! Для полноценного CFF-экспорта потребуется отдельный writer таблицы `CFF `.

use super::ExportError;
use super::plan::FontPlan;
use super::sfnt;
use super::ttf;

/// Сигнатура OpenType-контейнера.
const OTTO_FLAVOR: [u8; 4] = *b"OTTO";

/// Константа корректировки контрольной суммы шрифта.
const CHECKSUM_ADJUSTMENT_CONSTANT: u32 = 0xB1B0_AFBA;

/// Смещение поля `checkSumAdjustment` внутри таблицы `head`.
const HEAD_CHECKSUM_OFFSET: usize = 8;

/// Собирает файл шрифта OpenType (`.otf`).
pub fn build_otf(plan: &FontPlan) -> Result<Vec<u8>, ExportError> {
    let mut bytes = ttf::build_ttf(plan)?;
    bytes[0..4].copy_from_slice(&OTTO_FLAVOR);
    recompute_checksum(&mut bytes)?;
    Ok(bytes)
}

/// Пересчитывает поле `checkSumAdjustment` таблицы `head` после смены
/// сигнатуры файла.
fn recompute_checksum(bytes: &mut [u8]) -> Result<(), ExportError> {
    let head_offset = head_table_offset(bytes)?;
    let adjustment_position = head_offset + HEAD_CHECKSUM_OFFSET;
    if adjustment_position + 4 > bytes.len() {
        return Err(ExportError::Font(
            "таблица head повреждена: не хватает места для контрольной суммы".to_string(),
        ));
    }
    bytes[adjustment_position..adjustment_position + 4].copy_from_slice(&[0, 0, 0, 0]);
    let sum = sfnt::table_checksum(bytes);
    let adjustment = CHECKSUM_ADJUSTMENT_CONSTANT.wrapping_sub(sum);
    bytes[adjustment_position..adjustment_position + 4].copy_from_slice(&adjustment.to_be_bytes());
    Ok(())
}

/// Смещение таблицы `head` в файле шрифта.
fn head_table_offset(bytes: &[u8]) -> Result<usize, ExportError> {
    if bytes.len() < 12 {
        return Err(ExportError::Font(
            "файл шрифта слишком короткий".to_string(),
        ));
    }
    let num_tables = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    for index in 0..num_tables {
        let record = 12 + index * 16;
        if record + 16 > bytes.len() {
            break;
        }
        if &bytes[record..record + 4] == b"head" {
            let offset = u32::from_be_bytes([
                bytes[record + 8],
                bytes[record + 9],
                bytes[record + 10],
                bytes[record + 11],
            ]) as usize;
            if offset + 12 <= bytes.len() {
                return Ok(offset);
            }
        }
    }
    Err(ExportError::Font("в шрифте нет таблицы head".to_string()))
}
