//! Обратное преобразование таблиц `glyf` и `loca` формата WOFF2.
//!
//! В WOFF2 контуры TrueType хранятся в компактном виде (спецификация
//! W3C «WOFF File Format 2.0», пункты 5.1–5.3). Здесь этот формат
//! разворачивается обратно в обычные таблицы `glyf` и `loca`.

use super::glyf_points::{Point, compute_bbox, decode_triplets, encode_points};
use super::{DecompileError, DecompileFormat};

/// Результат восстановления таблиц контуров.
pub(crate) struct GlyfTables {
    /// Содержимое таблицы `glyf`.
    pub glyf: Vec<u8>,
    /// Содержимое таблицы `loca`.
    pub loca: Vec<u8>,
    /// Минимальная координата X каждого глифа (нужна для `hmtx`).
    pub x_mins: Vec<i16>,
    /// Число глифов в шрифте.
    pub num_glyphs: u16,
}

/// Восстанавливает таблицы `glyf` и `loca` из компактного формата WOFF2.
pub(crate) fn reconstruct(data: &[u8]) -> Result<GlyfTables, DecompileError> {
    let mut reader = Reader::new(data);
    let version = reader.u16()?;
    if version != 0 {
        return Err(parse("неподдерживаемая версия преобразованной таблицы glyf"));
    }
    let flags = reader.u16()?;
    let num_glyphs = reader.u16()?;
    let index_format = reader.u16()?;
    let sizes = [
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
        reader.u32()? as usize,
    ];

    let mut streams = Vec::with_capacity(sizes.len());
    for size in sizes {
        streams.push(reader.take(size)?);
    }
    let has_overlap_bitmap = flags & 1 != 0;
    let overlap_bitmap = if has_overlap_bitmap {
        let size = (num_glyphs as usize + 7) >> 3;
        Some(reader.take(size)?.to_vec())
    } else {
        None
    };

    let mut builder = GlyfBuilder::new(num_glyphs, index_format);
    let mut decoder = Streams::new(streams, overlap_bitmap, num_glyphs as usize)?;
    for index in 0..num_glyphs as usize {
        decoder.build_glyph(index, &mut builder)?;
    }
    Ok(builder.finish())
}

/// Потоки данных преобразованной таблицы `glyf`.
struct Streams<'a> {
    contours: Reader<'a>,
    points: Reader<'a>,
    flags: Reader<'a>,
    glyph: Reader<'a>,
    composite: Reader<'a>,
    bbox: Reader<'a>,
    instructions: Reader<'a>,
    bbox_bitmap: Vec<u8>,
    overlap_bitmap: Option<Vec<u8>>,
}

impl<'a> Streams<'a> {
    /// Разбирает потоки и отделяет карту границ глифов.
    fn new(
        streams: Vec<&'a [u8]>,
        overlap_bitmap: Option<Vec<u8>>,
        num_glyphs: usize,
    ) -> Result<Self, DecompileError> {
        if streams.len() < 7 {
            return Err(parse("неполный набор потоков таблицы glyf"));
        }
        let mut iter = streams.into_iter();
        let contours = Reader::new(iter.next().unwrap_or_default());
        let points = Reader::new(iter.next().unwrap_or_default());
        let flags = Reader::new(iter.next().unwrap_or_default());
        let glyph = Reader::new(iter.next().unwrap_or_default());
        let composite = Reader::new(iter.next().unwrap_or_default());
        let bbox_data = iter.next().unwrap_or_default();
        let instructions = Reader::new(iter.next().unwrap_or_default());

        let bitmap_size = ((num_glyphs + 31) >> 5) << 2;
        if bbox_data.len() < bitmap_size {
            return Err(parse("неверная карта границ глифов"));
        }
        let (bbox_bitmap, bbox_rest) = bbox_data.split_at(bitmap_size);
        Ok(Self {
            contours,
            points,
            flags,
            glyph,
            composite,
            bbox: Reader::new(bbox_rest),
            instructions,
            bbox_bitmap: bbox_bitmap.to_vec(),
            overlap_bitmap,
        })
    }

    /// Признак явного задания границ глифа.
    fn has_bbox(&self, index: usize) -> bool {
        let byte = self.bbox_bitmap.get(index >> 3).copied().unwrap_or(0);
        byte & (0x80 >> (index & 7)) != 0
    }

    /// Признак пересечения контуров простого глифа.
    fn has_overlap(&self, index: usize) -> bool {
        match &self.overlap_bitmap {
            Some(bitmap) => {
                let byte = bitmap.get(index >> 3).copied().unwrap_or(0);
                byte & (0x80 >> (index & 7)) != 0
            }
            None => false,
        }
    }

    /// Восстанавливает один глиф и добавляет его в таблицу.
    fn build_glyph(&mut self, index: usize, builder: &mut GlyfBuilder) -> Result<(), DecompileError> {
        let contour_count = self.contours.i16()?;
        match contour_count {
            0 => {
                builder.add_empty(index);
                Ok(())
            }
            -1 => self.build_composite(index, builder),
            count => self.build_simple(index, count as usize, builder),
        }
    }

    /// Восстанавливает простой глиф (с контурами).
    fn build_simple(
        &mut self,
        index: usize,
        contour_count: usize,
        builder: &mut GlyfBuilder,
    ) -> Result<(), DecompileError> {
        let mut end_points = Vec::with_capacity(contour_count);
        let mut total_points = 0usize;
        for _ in 0..contour_count {
            let count = self.points.u255()? as usize;
            total_points += count;
            end_points.push(total_points - 1);
        }
        let flags = self.flags.take(total_points)?.to_vec();
        let (points, consumed) = decode_triplets(&flags, self.glyph.data())?;
        self.glyph.skip(consumed)?;
        let instruction_length = self.glyph.u255()? as usize;
        let instructions = self.instructions.take(instruction_length)?.to_vec();

        let bbox = if self.has_bbox(index) {
            self.read_bbox()?
        } else {
            compute_bbox(&points)
        };
        builder.add_simple(index, &end_points, &points, &bbox, &instructions, self.has_overlap(index));
        Ok(())
    }

    /// Восстанавливает составной глиф (из компонентов).
    fn build_composite(
        &mut self,
        index: usize,
        builder: &mut GlyfBuilder,
    ) -> Result<(), DecompileError> {
        if !self.has_bbox(index) {
            return Err(parse("у составного глифа нет явных границ"));
        }
        let bbox = self.read_bbox()?;
        let components = self.read_components()?;
        let instructions = if components.have_instructions {
            let length = self.glyph.u255()? as usize;
            Some(self.instructions.take(length)?.to_vec())
        } else {
            None
        };
        builder.add_composite(index, &components.data, &bbox, instructions.as_deref());
        Ok(())
    }

    /// Читает четыре значения границ глифа.
    fn read_bbox(&mut self) -> Result<[i16; 4], DecompileError> {
        Ok([
            self.bbox.i16()?,
            self.bbox.i16()?,
            self.bbox.i16()?,
            self.bbox.i16()?,
        ])
    }

    /// Читает список компонентов составного глифа.
    fn read_components(&mut self) -> Result<Components, DecompileError> {
        let mut data = Vec::new();
        let mut have_instructions = false;
        loop {
            let flags = self.composite.u16()?;
            have_instructions |= flags & (1 << 8) != 0;
            let mut size = 2;
            if flags & 1 != 0 {
                size += 4;
            } else {
                size += 2;
            }
            if flags & (1 << 3) != 0 {
                size += 2;
            } else if flags & (1 << 6) != 0 {
                size += 4;
            } else if flags & (1 << 7) != 0 {
                size += 8;
            }
            let bytes = self.composite.take(size)?;
            data.extend_from_slice(bytes);
            if flags & (1 << 5) == 0 {
                break;
            }
        }
        Ok(Components {
            data,
            have_instructions,
        })
    }
}

/// Компоненты составного глифа.
struct Components {
    data: Vec<u8>,
    have_instructions: bool,
}

/// Собирает таблицы `glyf` и `loca` из восстановленных глифов.
struct GlyfBuilder {
    glyf: Vec<u8>,
    offsets: Vec<u32>,
    x_mins: Vec<i16>,
    index_format: u16,
}

impl GlyfBuilder {
    fn new(num_glyphs: u16, index_format: u16) -> Self {
        Self {
            glyf: Vec::new(),
            offsets: Vec::with_capacity(num_glyphs as usize + 1),
            x_mins: Vec::with_capacity(num_glyphs as usize),
            index_format,
        }
    }

    /// Добавляет пустой глиф (без контуров).
    fn add_empty(&mut self, index: usize) {
        self.offsets.push(self.glyf.len() as u32);
        self.x_mins.push(0);
        debug_assert_eq!(self.offsets.len(), index + 1);
    }

    /// Записывает смещение начала очередного глифа.
    fn start_glyph(&mut self) {
        self.offsets.push(self.glyf.len() as u32);
    }

    /// Добавляет простой глиф.
    fn add_simple(
        &mut self,
        index: usize,
        end_points: &[usize],
        points: &[Point],
        bbox: &[i16; 4],
        instructions: &[u8],
        overlap: bool,
    ) {
        self.start_glyph();
        let mut record = Vec::new();
        record.extend_from_slice(&(end_points.len() as i16).to_be_bytes());
        for value in bbox {
            record.extend_from_slice(&value.to_be_bytes());
        }
        for end in end_points {
            record.extend_from_slice(&(*end as u16).to_be_bytes());
        }
        record.extend_from_slice(&(instructions.len() as u16).to_be_bytes());
        record.extend_from_slice(instructions);
        let (flags, coordinates) = encode_points(points, overlap);
        record.extend_from_slice(&flags);
        record.extend_from_slice(&coordinates.0);
        record.extend_from_slice(&coordinates.1);

        self.glyf.extend_from_slice(&record);
        self.pad();
        self.x_mins.push(bbox[0]);
        debug_assert_eq!(self.offsets.len(), index + 1);
    }

    /// Добавляет составной глиф.
    fn add_composite(
        &mut self,
        index: usize,
        components: &[u8],
        bbox: &[i16; 4],
        instructions: Option<&[u8]>,
    ) {
        self.start_glyph();
        let mut record = Vec::new();
        record.extend_from_slice(&(-1i16).to_be_bytes());
        for value in bbox {
            record.extend_from_slice(&value.to_be_bytes());
        }
        record.extend_from_slice(components);
        if let Some(instructions) = instructions {
            record.extend_from_slice(&(instructions.len() as u16).to_be_bytes());
            record.extend_from_slice(instructions);
        }
        self.glyf.extend_from_slice(&record);
        self.pad();
        self.x_mins.push(bbox[0]);
        debug_assert_eq!(self.offsets.len(), index + 1);
    }

    /// Выравнивает данные глифа по границе в четыре байта.
    fn pad(&mut self) {
        while self.glyf.len() % 4 != 0 {
            self.glyf.push(0);
        }
    }

    /// Формирует итоговые таблицы.
    fn finish(mut self) -> GlyfTables {
        let total = self.glyf.len() as u32;
        self.offsets.push(total);
        let mut loca = Vec::with_capacity(self.offsets.len() * 2);
        for offset in &self.offsets {
            if self.index_format == 0 {
                loca.extend_from_slice(&((offset / 2) as u16).to_be_bytes());
            } else {
                loca.extend_from_slice(&offset.to_be_bytes());
            }
        }
        GlyfTables {
            glyf: self.glyf,
            loca,
            x_mins: self.x_mins,
            num_glyphs: (self.offsets.len() - 1) as u16,
        }
    }
}

/// Читатель данных с проверкой границ.
struct Reader<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    /// Остаток данных.
    fn data(&self) -> &'a [u8] {
        &self.data[self.position..]
    }

    /// Читает `u16`.
    fn u16(&mut self) -> Result<u16, DecompileError> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    /// Читает `i16`.
    fn i16(&mut self) -> Result<i16, DecompileError> {
        Ok(self.u16()? as i16)
    }

    /// Читает `u32`.
    fn u32(&mut self) -> Result<u32, DecompileError> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Читает значение в кодировке 255UInt16.
    fn u255(&mut self) -> Result<u16, DecompileError> {
        let code = self.take(1)?[0];
        match code {
            253 => self.u16(),
            254 => Ok(u16::from(self.take(1)?[0]) + 506),
            255 => Ok(u16::from(self.take(1)?[0]) + 253),
            value => Ok(u16::from(value)),
        }
    }

    /// Пропускает `count` байт.
    fn skip(&mut self, count: usize) -> Result<(), DecompileError> {
        self.take(count).map(|_| ())
    }

    /// Читает `count` байт.
    fn take(&mut self, count: usize) -> Result<&'a [u8], DecompileError> {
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
fn parse(message: impl Into<String>) -> DecompileError {
    DecompileError::parse(DecompileFormat::Woff2.name(), message)
}
