//! Проверка полноты локализации: набор ключей в английском и русском файлах
//! должен совпадать, а русские значения — не повторять английские.

use std::collections::BTreeMap;

/// Английский файл перевода.
const EN_FTL: &str = include_str!("../../../l10n/en/main.ftl");

/// Русский файл перевода.
const RU_FTL: &str = include_str!("../../../l10n/ru/main.ftl");

/// Ключи, которые одинаковы в обоих языках по смыслу.
const SHARED_VALUES: &[&str] = &[
    "app-name",
    "settings-language-english",
    "export-opentype",
    "export-truetype",
    "export-woff",
    "export-woff2",
    "export-eot",
    "decompile-opentype",
    "decompile-truetype",
    "decompile-woff",
    "decompile-woff2",
    "decompile-eot",
    "about-version",
];

/// Разбор FTL-файла в пары ключ-значение.
fn parse(ftl: &str) -> BTreeMap<String, String> {
    let mut result = BTreeMap::new();
    for line in ftl.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_string();
        let value = value.trim().to_string();
        assert!(!key.is_empty(), "пустой ключ в переводе");
        assert!(!value.is_empty(), "пустое значение для ключа {key}");
        result.insert(key, value);
    }
    result
}

#[test]
fn both_languages_have_the_same_keys() {
    let en = parse(EN_FTL);
    let ru = parse(RU_FTL);

    let missing_in_ru: Vec<&String> = en.keys().filter(|key| !ru.contains_key(*key)).collect();
    let missing_in_en: Vec<&String> = ru.keys().filter(|key| !en.contains_key(*key)).collect();

    assert!(
        missing_in_ru.is_empty(),
        "в русском переводе нет ключей: {missing_in_ru:?}"
    );
    assert!(
        missing_in_en.is_empty(),
        "в английском переводе нет ключей: {missing_in_en:?}"
    );
}

#[test]
fn russian_values_are_translated() {
    let en = parse(EN_FTL);
    let ru = parse(RU_FTL);

    let untranslated: Vec<&String> = ru
        .iter()
        .filter(|(key, value)| {
            !SHARED_VALUES.contains(&key.as_str()) && en.get(*key) == Some(*value)
        })
        .map(|(key, _)| key)
        .collect();

    assert!(
        untranslated.is_empty(),
        "ключи без русского перевода: {untranslated:?}"
    );
}

#[test]
fn russian_translation_is_used_by_localizer() {
    use fontlord_core::document::Language;
    use fontlord_ui::l10n::Localizer;

    let ru = parse(RU_FTL);
    let localizer = Localizer::new(Language::Russian).expect("русский перевод загружается");

    for (key, value) in &ru {
        // У значений с подстановками составной текст меняется, сравниваем
        // только те, где подстановок нет.
        if value.contains('{') {
            continue;
        }
        assert_eq!(&localizer.t(key), value, "неверный перевод ключа {key}");
    }
}
