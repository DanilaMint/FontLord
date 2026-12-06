//! Таблица `GSUB` с лигатурными подстановками (тип 4).
//!
//! Структура таблицы соответствует спецификации OpenType Layout:
//! `ScriptList` → `FeatureList` → `LookupList`. Для шрифта создаётся одна
//! фича `liga` и один lookup подстановки ligature (тип 4), который
//! подставляет глиф лигатуры вместо последовательности глифов-компонентов.

use write_fonts::tables::gsub::builders::LigatureSubBuilder;
use write_fonts::tables::gsub::{
    Gsub, LigatureSubstFormat1, SubstitutionLookup, SubstitutionLookupList,
};
use write_fonts::tables::layout::builders::Builder;
use write_fonts::tables::layout::{
    Feature, FeatureList, FeatureRecord, LangSys, Lookup, LookupFlag, Script, ScriptList,
    ScriptRecord,
};
use write_fonts::tables::variations::ivs_builder::VariationStoreBuilder;
use write_fonts::types::{GlyphId16, Tag};

use super::ExportError;
use super::plan::FontPlan;

/// Тег фичи лигатур.
const LIGA_FEATURE_TAG: &[u8; 4] = b"liga";

/// Тег скрипта по умолчанию.
const DEFAULT_SCRIPT_TAG: &[u8; 4] = b"DFLT";

/// Строит таблицу `GSUB` с лигатурами проекта.
pub fn build_gsub(plan: &FontPlan) -> Result<Gsub, ExportError> {
    if plan.ligatures.is_empty() {
        return Err(ExportError::InvalidProject(
            "лигатуры не заданы, таблица GSUB не нужна".to_string(),
        ));
    }

    let mut builder = LigatureSubBuilder::default();
    for ligature in &plan.ligatures {
        let components: Vec<GlyphId16> = ligature
            .components
            .iter()
            .map(|gid| GlyphId16::new(*gid))
            .collect();
        builder.insert(components, GlyphId16::new(ligature.ligature));
    }

    let mut var_store = VariationStoreBuilder::new(0);
    let subtables: Vec<LigatureSubstFormat1> = builder.build(&mut var_store);
    if subtables.is_empty() {
        return Err(ExportError::Font(
            "не удалось построить подстановку лигатур".to_string(),
        ));
    }

    // Единственный lookup: подстановка типа 4 (ligature substitution).
    let lookup: Lookup<LigatureSubstFormat1> = Lookup::new(LookupFlag::empty(), subtables);
    let lookup_list = SubstitutionLookupList::new(vec![SubstitutionLookup::from(lookup)]);

    // Фича `liga` ссылается на lookup с индексом 0.
    let feature = Feature::new(None, vec![0]);
    let feature_list = FeatureList::new(vec![FeatureRecord::new(
        Tag::new(LIGA_FEATURE_TAG),
        feature,
    )]);

    // Скрипт по умолчанию использует фичу с индексом 0.
    let lang_sys = LangSys::new(vec![0]);
    let script = Script::new(Some(lang_sys), Vec::new());
    let script_list = ScriptList::new(vec![ScriptRecord::new(
        Tag::new(DEFAULT_SCRIPT_TAG),
        script,
    )]);

    Ok(Gsub::new(script_list, feature_list, lookup_list))
}
