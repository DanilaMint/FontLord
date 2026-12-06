//! Читатель байтов с проверкой границ для разбора бинарных данных.
//!
//! Используется при обратном преобразовании таблиц `glyf` и `loca`:
//! все чтения проверяют, что запрошенные байты действительно есть в
//! данных, поэтому разбор битого файла всегда заканчивается ошибкой,
//! а не паникой.

use super::{DecompileError, DecompileFormat};

/// Читатель данных с проверкой границ.
pub(crate) struct Reader<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    /// Остаток данных.
    pub(crate) fn data(&self) -> &'a [u8] {
        &self.data[self.position..]
    }

    /// Читает `u16`.
    pub(crate) fn u16(&mut self) -> Result<u16, DecompileError> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    /// Читает `i16`.
    pub(crate) fn i16(&mut self) -> Result<i16, DecompileError> {
        Ok(self.u16()? as i16)
    }

    /// Читает `u32`.
    pub(crate) fn u32(&mut self) -> Result<u32, DecompileError> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Читает значение в кодировке 255UInt16.
    pub(crate) fn u255(&mut self) -> Result<u16, DecompileError> {
        let code = self.take(1)?[0];
        match code {
            253 => self.u16(),
            254 => Ok(u16::from(self.take(1)?[0]) + 506),
            255 => Ok(u16::from(self.take(1)?[0]) + 253),
            value => Ok(u16::from(value)),
        }
    }

    /// Пропускает `count` байт.
    pub(crate) fn skip(&mut self, count: usize) -> Result<(), DecompileError> {
        self.take(count).map(|_| ())
    }

    /// Читает `count` байт.
    pub(crate) fn take(&mut self, count: usize) -> Result<&'a [u8], DecompileError> {
        let end = self
            .position
            .checked_add(count)
            .ok_or_else(|| parse("неверный размер данных"))?;
        if end > self.data.len() {
            return Err(parse("неожиданный конец данных"));
        }
        let slice = &self.data[self.position..end];
        self.position = end;
        Ok(slice)
    }
}

/// Ошибка разбора формата WOFF2.
pub(crate) fn parse(message: impl Into<String>) -> DecompileError {
    DecompileError::parse(DecompileFormat::Woff2.name(), message)
}
