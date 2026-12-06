//! Разбор контейнера EOT (Embedded OpenType).
//!
//! Формат описан в спецификации W3C «Embedded OpenType (EOT) File Format»:
//! заголовок с описанием шрифта и в конце — вложенный sfnt-шрифт.
//! Все поля заголовка, кроме данных шрифта, записаны в little-endian.
//!
//! Поддерживаются версии `0x00010000`, `0x00020001` и `0x00020002`.
//! Данные шрифта могут быть зашифрованы XOR-ключом `0x50`
//! (флаг `TTEMBED_XORENCRYPTDATA`). Сжатие MicroType Express
//! (флаг `TTEMBED_TTCOMPRESSED`) не поддерживается.

use super::{DecompileError, DecompileFormat};

/// Флаг сжатия MicroType Express.
const TTEMBED_TTCOMPRESSED: u32 = 0x0000_0004;
/// Флаг XOR-шифрования данных шрифта.
const TTEMBED_XORENCRYPTDATA: u32 = 0x1000_0000;
/// Магическое число EOT: `0x504C`.
const MAGIC_NUMBER: u16 = 0x504C;
/// Ключ XOR-шифрования.
const XOR_KEY: u8 = 0x50;

/// Извлекает вложенный sfnt-шрифт из контейнера EOT.
pub(crate) fn decode(bytes: &[u8]) -> Result<Vec<u8>, DecompileError> {
    let header = parse_header(bytes)?;
    if header.flags & TTEMBED_TTCOMPRESSED != 0 {
        return Err(DecompileError::UnsupportedFormat(
            "EOT со сжатием MicroType Express не поддерживается",
        ));
    }
    let start = header.font_data_offset;
    let end = start
        .checked_add(header.font_data_size)
        .ok_or_else(|| parse("неверный размер данных шрифта"))?;
    if end > bytes.len() {
        return Err(parse("данные шрифта выходят за пределы файла"));
    }
    let mut font_data = bytes[start..end].to_vec();
    if header.flags & TTEMBED_XORENCRYPTDATA != 0 {
        for byte in &mut font_data {
            *byte ^= XOR_KEY;
        }
    }
    if font_data.len() < 12 {
        return Err(DecompileError::invalid_font(
            "вложенный шрифт слишком короткий",
        ));
    }
    Ok(font_data)
}

/// Поля заголовка EOT, нужные для извлечения шрифта.
struct Header {
    flags: u32,
    font_data_size: usize,
    font_data_offset: usize,
}

/// Разбирает заголовок EOT и находит смещение вложенного шрифта.
fn parse_header(bytes: &[u8]) -> Result<Header, DecompileError> {
    if bytes.len() < 82 {
        return Err(parse("файл короче заголовка EOT"));
    }
    let eot_size = read_u32(bytes, 0) as usize;
    let font_data_size = read_u32(bytes, 4) as usize;
    let version = read_u32(bytes, 8);
    let flags = read_u32(bytes, 12);
    if read_u16(bytes, 34) != MAGIC_NUMBER {
        return Err(DecompileError::invalid_font(
            "неверное магическое число EOT",
        ));
    }
    if !matches!(version, 0x0001_0000 | 0x0002_0001 | 0x0002_0002) {
        return Err(parse(format!("неизвестная версия EOT {version:#010x}")));
    }
    if eot_size != bytes.len() {
        return Err(parse("размер EOT не совпадает с размером файла"));
    }

    // Смещение начала строк имён зависит от версии: в версии 1.0 блок
    // диапазонов Unicode и кодовых страниц на 8 байт короче.
    let mut cursor = if version == 0x0001_0000 { 72 } else { 80 };
    // Имена шрифта: семейство, стиль, версия, полное имя.
    for _ in 0..4 {
        cursor = skip_padded_string(bytes, cursor)?;
    }
    if version >= 0x0002_0001 {
        cursor = skip_padded_string(bytes, cursor)?;
    }
    if version == 0x0002_0002 {
        cursor = skip_eudc(bytes, cursor)?;
    }
    Ok(Header {
        flags,
        font_data_size,
        font_data_offset: cursor,
    })
}

/// Пропускает пару «длина + данные» (с выравниванием по два байта).
fn skip_padded_string(bytes: &[u8], cursor: usize) -> Result<usize, DecompileError> {
    let size = read_u16(bytes, cursor + 2) as usize;
    let end = cursor
        .checked_add(4)
        .and_then(|value| value.checked_add(size))
        .ok_or_else(|| parse("неверная длина строки EOT"))?;
    if end > bytes.len() {
        return Err(parse("строка EOT выходит за пределы файла"));
    }
    Ok(end)
}

/// Пропускает поля EUDC версии `0x00020002`.
fn skip_eudc(bytes: &[u8], cursor: usize) -> Result<usize, DecompileError> {
    // RootStringCheckSum, EUDCCodePage, Padding6, SignatureSize, Signature.
    let mut position = cursor
        .checked_add(8)
        .ok_or_else(|| parse("неверный заголовок EUDC"))?;
    let signature_size = read_u16(bytes, position + 2) as usize;
    position = position
        .checked_add(4)
        .and_then(|value| value.checked_add(signature_size))
        .ok_or_else(|| parse("неверный размер подписи EUDC"))?;
    // EUDCFlags, EUDCFontSize, EUDCFontData.
    let eudc_font_size = read_u32(bytes, position + 4) as usize;
    let end = position
        .checked_add(8)
        .and_then(|value| value.checked_add(eudc_font_size))
        .ok_or_else(|| parse("неверный размер данных EUDC"))?;
    if end > bytes.len() {
        return Err(parse("данные EUDC выходят за пределы файла"));
    }
    Ok(end)
}

/// Читает `u16` в формате little-endian.
fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

/// Читает `u32` в формате little-endian.
fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

/// Ошибка разбора формата EOT.
fn parse(message: impl Into<String>) -> DecompileError {
    DecompileError::parse(DecompileFormat::Eot.name(), message)
}
