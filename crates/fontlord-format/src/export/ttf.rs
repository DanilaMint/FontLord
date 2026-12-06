//! Сборка шрифта TrueType (`.ttf`) из промежуточной модели экспорта.
//!
//! Таблицы строятся крейтом `write-fonts`: `head`, `hhea`, `hmtx`, `maxp`,
//! `cmap`, `name`, `OS/2`, `post`, `glyf`/`loca` и (при наличии лигатур)
//! `GSUB`.

use write_fonts::FontBuilder;

use super::gsub;
use super::plan::FontPlan;
use super::tables;
use super::ExportError;

/// Собирает файл шрифта TrueType.
pub fn build_ttf(plan: &FontPlan) -> Result<Vec<u8>, ExportError> {
    let glyf = tables::build_glyf(plan)?;

    let mut builder = FontBuilder::new();
    add_table(&mut builder, &tables::build_head(plan, glyf.loca_format))?;
    add_table(&mut builder, &tables::build_hhea(plan))?;
    add_table(&mut builder, &tables::build_maxp(plan))?;
    add_table(&mut builder, &tables::build_os2(plan))?;
    add_table(&mut builder, &tables::build_hmtx(plan))?;
    add_table(&mut builder, &tables::build_cmap(plan)?)?;
    add_table(&mut builder, &tables::build_name(plan))?;
    add_table(&mut builder, &tables::build_post(plan))?;
    add_table(&mut builder, &glyf.glyf)?;
    add_table(&mut builder, &glyf.loca)?;

    if !plan.ligatures.is_empty() {
        add_table(&mut builder, &gsub::build_gsub(plan)?)?;
    }

    Ok(builder.build())
}

/// Добавляет таблицу в сборщик шрифта, переводя ошибки сборщика в ошибки
/// экспорта.
fn add_table<T>(builder: &mut FontBuilder<'_>, table: &T) -> Result<(), ExportError>
where
    T: write_fonts::FontWrite + write_fonts::validate::Validate + read_fonts::TopLevelTable,
{
    builder
        .add_table(table)
        .map(|_| ())
        .map_err(|error| ExportError::Font(format!("таблица не собрана: {}", error)))
}
