//! Экспорт в формат EOT (`.eot`) — Embedded OpenType.
//!
//! Формат описан в спецификации [Embedded OpenType (EOT) File Format][spec]
//! (W3C Submission). Файл состоит из заголовка и вложенного шрифта.
//!
//! Все целые числа в заголовке записываются в **little-endian** порядке.
//!
//! # Структура заголовка (версия `0x00020002`)
//!
//! | Поле | Тип | Назначение |
//! |------|-----|------------|
//! | `EOTSize` | u32 | размер всего файла |
//! | `FontDataSize` | u32 | размер вложенного шрифта |
//! | `Version` | u32 | `0x00020002` |
//! | `Flags` | u32 | флаги обработки (у нас `0`) |
//! | `FontPANOSE` | 10 байт | PANOSE-описание шрифта |
//! | `Charset` | u8 | кодировка (`1` — по умолчанию) |
//! | `Italic` | u8 | `1`, если шрифт курсивный |
//! | `Weight` | u32 | вес шрифта (`400` — обычный) |
//! | `fsType` | u16 | права внедрения (из `OS/2`) |
//! | `MagicNumber` | u16 | `0x504C` |
//! | `UnicodeRange1..4` | 4 × u32 | диапазоны Unicode из `OS/2` |
//! | `CodePageRange1..2` | 2 × u32 | диапазоны кодовых страниц |
//! | `CheckSumAdjustment` | u32 | значение из таблицы `head` |
//! | `Reserved1..4` | 4 × u32 | зарезервировано, равно нулю |
//! | `Padding1` | u16 | выравнивание, равно нулю |
//! | `FamilyNameSize` + `FamilyName` | u16 + байты | имя семейства (UTF-16LE) |
//! | `Padding2`, `StyleNameSize` + `StyleName` | | начертание |
//! | `Padding3`, `VersionNameSize` + `VersionName` | | версия |
//! | `Padding4`, `FullNameSize` + `FullName` | | полное имя |
//! | `Padding5`, `RootStringSize` + `RootString` | | список корневых строк |
//! | `RootStringCheckSum` | u32 | контрольная сумма `RootString` |
//! | `EUDCCodePage` | u32 | кодовая страница EUDC |
//! | `Padding6`, `SignatureSize` + `Signature` | | зарезервировано |
//! | `EUDCFlags`, `EUDCFontSize` + `EUDCFontData` | | данные EUDC |
//! | `FontData` | байты | вложенный шрифт |
//!
//! Флаги `Flags` в нашем файле равны нулю: шрифт не подмножество, не
//! сжат (в отличие от `TTEMBED_TTCOMPRESSED`) и не зашифрован
//! (`TTEMBED_XORENCRYPTDATA`), поэтому `FontData` — это готовый файл
//! TrueType без преобразований.
//!
//! [spec]: https://www.w3.org/Submission/EOT/

use super::ExportError;
use super::plan::FontPlan;
use super::sfnt;
use super::ttf;

/// Версия формата EOT.
const EOT_VERSION: u32 = 0x0002_0002;

/// Магическое число EOT.
const MAGIC_NUMBER: u16 = 0x504C;

/// Константа XOR для контрольной суммы `RootString`.
const ROOT_STRING_XOR_KEY: u32 = 0x5047_5342;

/// Собирает файл шрифта EOT.
pub fn build_eot(plan: &FontPlan) -> Result<Vec<u8>, ExportError> {
    let font_bytes = ttf::build_ttf(plan)?;
    let font = sfnt::parse_sfnt(&font_bytes)?;
    let check_sum_adjustment = head_check_sum_adjustment(&font.tables)?;

    let family = utf16(&plan.family);
    let style = utf16(super::plan::font_style());
    let version = utf16(&plan.version);
    let full_name = utf16(&format!("{} {}", plan.family, super::plan::font_style()));

    let mut header: Vec<u8> = Vec::new();
    push_u32(&mut header, 0); // EOTSize — заполняется в конце
    push_u32(&mut header, font_bytes.len() as u32);
    push_u32(&mut header, EOT_VERSION);
    push_u32(&mut header, 0); // Flags
    header.extend_from_slice(&[2, 0, 5, 0, 0, 0, 0, 0, 0, 0]); // FontPANOSE
    header.push(1); // Charset: DEFAULT_CHARSET
    header.push(0); // Italic
    push_u32(&mut header, 400); // Weight
    push_u16(&mut header, 0); // fsType
    push_u16(&mut header, MAGIC_NUMBER);
    push_u32(&mut header, unicode_range(plan, 0));
    push_u32(&mut header, unicode_range(plan, 1));
    push_u32(&mut header, unicode_range(plan, 2));
    push_u32(&mut header, unicode_range(plan, 3));
    push_u32(&mut header, 0); // CodePageRange1
    push_u32(&mut header, 0); // CodePageRange2
    push_u32(&mut header, check_sum_adjustment);
    for _ in 0..4 {
        push_u32(&mut header, 0); // Reserved1..4
    }

    push_u16(&mut header, 0); // Padding1
    push_utf16_field(&mut header, &family);
    push_u16(&mut header, 0); // Padding2
    push_utf16_field(&mut header, &style);
    push_u16(&mut header, 0); // Padding3
    push_utf16_field(&mut header, &version);
    push_u16(&mut header, 0); // Padding4
    push_utf16_field(&mut header, &full_name);
    push_u16(&mut header, 0); // Padding5
    push_utf16_field(&mut header, &[]); // RootString: пусто
    push_u32(&mut header, ROOT_STRING_XOR_KEY); // RootStringCheckSum
    push_u32(&mut header, 0); // EUDCCodePage
    push_u16(&mut header, 0); // Padding6
    push_u16(&mut header, 0); // SignatureSize
    push_u32(&mut header, 0); // EUDCFlags
    push_u32(&mut header, 0); // EUDCFontSize

    let mut bytes = header;
    bytes.extend_from_slice(&font_bytes);
    let total_size = bytes.len() as u32;
    bytes[0..4].copy_from_slice(&total_size.to_le_bytes());

    Ok(bytes)
}

/// Значение `checkSumAdjustment` из таблицы `head` вложенного шрифта.
fn head_check_sum_adjustment(tables: &[sfnt::SfntTable]) -> Result<u32, ExportError> {
    let Some(head) = tables.iter().find(|table| table.tag == *b"head") else {
        return Err(ExportError::Font("в шрифте нет таблицы head".to_string()));
    };
    if head.data.len() < 12 {
        return Err(ExportError::Font("таблица head повреждена".to_string()));
    }
    Ok(u32::from_be_bytes([
        head.data[8],
        head.data[9],
        head.data[10],
        head.data[11],
    ]))
}

/// Бит диапазона Unicode для базовой латиницы.
fn unicode_range(plan: &FontPlan, index: usize) -> u32 {
    let has_ascii = plan.cmap.iter().any(|(ch, _)| (*ch as u32) < 0x80);
    match (index, has_ascii) {
        (0, true) => 1,
        _ => 0,
    }
}

/// Строка в кодировке UTF-16LE без завершающего нуля.
fn utf16(value: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(value.len() * 2);
    for unit in value.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}

/// Записывает строковое поле EOT: размер в байтах и сами байты.
fn push_utf16_field(out: &mut Vec<u8>, value: &[u8]) {
    push_u16(out, value.len() as u16);
    out.extend_from_slice(value);
}

/// Записывает `u16` в little-endian порядке.
fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Записывает `u32` в little-endian порядке.
fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}
