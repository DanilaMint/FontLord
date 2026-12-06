//! Локализация интерфейса на Fluent.

use fluent_bundle::{FluentArgs, FluentBundle, FluentError, FluentResource};
use fontlord_core::document::Language;
use unic_langid::LanguageIdentifier;

/// Тексты интерфейса для выбранного языка.
pub struct Localizer {
    bundle: FluentBundle<FluentResource>,
}

impl Localizer {
    /// Создаёт локализатор для языка; при ошибке разбора FTL возвращается текст ошибки.
    pub fn new(language: Language) -> Result<Self, String> {
        let langid: LanguageIdentifier = language
            .code()
            .parse()
            .map_err(|error| format!("некорректный код языка: {error}"))?;

        let mut bundle = FluentBundle::new(vec![langid]);
        // Без изоляции: текст вставляется в элементы интерфейса как есть.
        bundle.set_use_isolating(false);

        let resource = FluentResource::try_new(resource_for(language).to_string())
            .map_err(|(_, errors)| format!("ошибка разбора перевода: {errors:?}"))?;
        bundle
            .add_resource(resource)
            .map_err(|errors: Vec<FluentError>| {
                format!("ошибка добавления перевода: {errors:?}")
            })?;

        Ok(Self { bundle })
    }

    /// Перевод строки по ключу; при отсутствии ключа возвращается сам ключ.
    pub fn t(&self, id: &str) -> String {
        self.t_with_args(id, &FluentArgs::new())
    }

    /// Перевод строки с подстановками вида `$name`.
    pub fn t_with_args(&self, id: &str, args: &FluentArgs) -> String {
        let Some(message) = self.bundle.get_message(id) else {
            return id.to_string();
        };
        let Some(pattern) = message.value() else {
            return id.to_string();
        };
        let mut errors = Vec::new();
        self.bundle
            .format_pattern(pattern, Some(args), &mut errors)
            .into_owned()
    }
}

/// Исходный текст перевода для языка.
fn resource_for(language: Language) -> &'static str {
    match language {
        Language::English => include_str!("../../../l10n/en/main.ftl"),
        Language::Russian => include_str!("../../../l10n/ru/main.ftl"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn russian_translation_is_loaded() {
        let localizer = Localizer::new(Language::Russian).expect("перевод загружается");
        assert_eq!(localizer.t("menu-file"), "Файл");
    }

    #[test]
    fn unknown_key_returns_key() {
        let localizer = Localizer::new(Language::English).expect("перевод загружается");
        assert_eq!(localizer.t("no-such-key"), "no-such-key");
    }
}
