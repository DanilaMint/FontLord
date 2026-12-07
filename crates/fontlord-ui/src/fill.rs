//! Правило заливки путей интерфейса.
//!
//! GPUI по умолчанию заливает пути по правилу even-odd: перекрывающиеся
//! области контуров при этом вычитаются друг из друга, и там, где штрих
//! накладывается сам на себя, появляется дыра. Правило nonzero соответствует
//! правилу заливки шрифтов TrueType и даёт объединение контуров.

use gpui::{FillOptions, FillRule, PathBuilder, PathStyle};

/// Построитель пути с правилом заливки nonzero.
pub fn path_builder() -> PathBuilder {
    let mut options = FillOptions::default();
    options.fill_rule = FillRule::NonZero;
    PathBuilder::default().with_style(PathStyle::Fill(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_uses_non_zero_fill_rule() {
        let builder = path_builder();
        let PathStyle::Fill(options) = builder.style else {
            panic!("путь должен заливаться, а не обводиться");
        };
        assert_eq!(options.fill_rule, FillRule::NonZero);
    }
}
