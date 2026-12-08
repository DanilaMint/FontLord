# Third-Party Licenses / Сторонние лицензии

FontLord использует следующие сторонние компоненты. Условия лицензии
FontLord (см. `LICENSE`) распространяются только на сам код проекта
FontLord и не влияют на условия использования перечисленных ниже
компонентов.

Полные тексты лицензий MIT и Apache License 2.0 приведены рядом с этим
файлом:

- `licenses/LICENSE-APACHE-2.0.txt`
- `licenses/LICENSE-MIT.txt`

Для вендоренного копирования `xattr` оригинальные тексты лицензий сохранены
в `vendor/xattr/LICENSE-APACHE` и `vendor/xattr/LICENSE-MIT`.

Версии указаны по фактическим записям в `Cargo.lock`; список не является
исчерпывающим для транзитивных зависимостей — их точные версии всегда можно
уточнить в `Cargo.lock`.

## Runtime Dependencies / Прямые зависимости

| Компонент | Версия | Лицензия | Роль в проекте |
| --- | --- | --- | --- |
| gpui | 0.2.2 | Apache-2.0 | UI-фреймворк, окно, меню, холст |
| gpui-macros | 0.2.2 | Apache-2.0 | Процедурные макросы gpui |
| write-fonts | 0.56.0 | MIT OR Apache-2.0 | Запись шрифтов (TrueType/OpenType) |
| read-fonts | 0.47.0 | MIT OR Apache-2.0 | Чтение и разбор шрифтов |
| font-types | 0.12.7 | MIT OR Apache-2.0 | Общие типы данных шрифтов (fontations) |
| skrifa | 0.44.0 | MIT OR Apache-2.0 | Растровая растеризация глифов (fontations) |
| zip | 9.9.0 | MIT | Чтение и запись ZIP-архивов (проекты шрифтов) |
| fluent-bundle | 0.16.0 | Apache-2.0 OR MIT | Интерфейсная локализация (Fluent) |
| fluent-langneg | 0.14.2 | Apache-2.0 OR MIT | Согласование языков локализации |
| unic-langid | 0.9.6 | MIT OR Apache-2.0 | Идентификаторы языков UNICODE |
| rfd | 0.15.4 | MIT | Системные диалоги открытия и сохранения файлов |
| serde | 1.0.229 | MIT OR Apache-2.0 | Сериализация данных проекта |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | Формат файла проекта (JSON) |
| rayon | 1.12.0 | MIT OR Apache-2.0 | Параллельные расчёты при сборке шрифтов |
| anyhow | 1.0.105 | MIT OR Apache-2.0 | Обработка ошибок в прикладном коде |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | Производные типы ошибок |
| xattr | 0.2.3 (вендоренный) | MIT/Apache-2.0 | Расширенные атрибуты файлов; локальная копия с патчем |

## Dev Dependencies / Зависимости для разработки и тестов

| Компонент | Версия | Лицензия | Роль в проекте |
| --- | --- | --- | --- |
| tempfile | 3.20.0 | MIT OR Apache-2.0 | Временные файлы в тестах |
| criterion | 0.5.1 | Apache-2.0 OR MIT | Микробенчмарки (`cargo bench`) |

## Assets / Графические ресурсы

| Компонент | Версия | Лицензия | Роль в проекте |
| --- | --- | --- | --- |
| Lucide Icons | 1.89.0 | ISC (MIT для иконок, производных от Feather) | Пиктограммы инструментов в `assets/icons/` |

### Lucide Icons

Набор пиктограмм взят из проекта [Lucide Icons](https://github.com/lucide-icons/lucide)
(версия 1.89.0). Основная лицензия набора — ISC (Copyright (c) 2026 Lucide
Icons and Contributors). Иконки `circle`, `minus`, `monitor`, `moon`, `square`,
`triangle` и `zoom-in` производны от проекта Feather и распространяются на
условиях MIT (Copyright (c) 2013-present Cole Bemis).

Использованные файлы: `assets/icons/brush.svg`, `eraser.svg`, `minus.svg`,
`circle.svg`, `square.svg`, `triangle.svg`, `pen-tool.svg`, `zoom-in.svg`,
`scan.svg`, `globe.svg`, `sun.svg`, `moon.svg`, `monitor.svg`, `layers.svg`,
`mouse-pointer-2.svg`. Полные тексты лицензий набора сохранены рядом с
иконками в `assets/icons/LICENSE-ISC.txt`. Файлы — обычные SVG размером
24×24 с `viewBox="0 0 24 24"`, без внешних ссылок; окраска наследуется
через `currentColor`.

## Notes on Individual Components / Примечания к отдельным компонентам

### fontations (write-fonts, read-fonts, font-types, skrifa)

Крейты `write-fonts`, `read-fonts`, `font-types` и `skrifa` разрабатываются
в рамках проекта fontations и распространяются на условиях
`MIT OR Apache-2.0` — это указано в поле `license` каждого из их манифестов
`Cargo.toml`.

### gpui

`gpui` и `gpui-macros` распространяются на условиях `Apache-2.0` (поле
`license` в манифестах). При использовании GPUI необходимо соблюдать
требования Apache License 2.0, включая сохранение уведомлений об авторских
правах при распространении сборок.

### zip

Крейт `zip` распространяется на условиях `MIT`. Обратите внимание: лицензия
`MIT OR Apache-2.0` для него не применяется — в манифесте указана только
`MIT`.

### rfd

Крейт `rfd` версии 0.15.4 распространяется на условиях `MIT`: в его
манифесте и в поставляемом файле `LICENSE` указана только лицензия MIT.
Формулировка `MIT OR Apache-2.0` к этой версии неприменима.

### xattr (вендоренный)

В `Cargo.toml` рабочей области объявлен `[patch.crates-io]`, подменяющий
`xattr` локальной копией из `vendor/xattr`. Причина: опубликованная версия
0.2.3 не объявляет константу `ENOATTR` для Linux, что вызывает несовместимость
с актуальными версиями `libc`. Копия в `vendor/xattr` содержит локальный
патч; лицензия оригинала (`MIT/Apache-2.0`) сохранена без изменений.

### criterion

`criterion` объявлен в `[workspace.dependencies]`, но на текущий момент не
подключён ни к одному крейту рабочей области и отсутствует в `Cargo.lock`.
Лицензия указана по метаданным crates.io для версии 0.5.1: `Apache-2.0 OR MIT`.

## Attribution of Third-Party Works / Атрибуция сторонних работ

FontLord распространяет сторонние компоненты в неизменном виде, за
исключением локального патча `vendor/xattr`, о котором сказано выше.
Уведомления об авторских правах и атрибуция сохраняются в исходных файлах
сторонних компонентов.

При подготовке дистрибутива FontLord в него должны быть включены:

1. этот файл (`THIRD_PARTY_LICENSES.md`);
2. полные тексты лицензий из каталога `licenses/`;
3. файл `NOTICE`;
4. уведомления об авторских правах сторонних компонентов, если они
   требуются их лицензиями;
5. `assets/icons/LICENSE-ISC.txt` — тексты лицензий набора пиктограмм Lucide.

## Disclaimer / Дисклеймер

Настоящий перечень подготовлен для проекта FontLord по фактическим данным
`Cargo.toml` и `Cargo.lock` и не является юридической консультацией.
