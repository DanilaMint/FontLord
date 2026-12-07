#!/usr/bin/env bash
#
# Отладочная сборка с тяжёлыми зависимостями в динамической библиотеке.
#
# Обычная отладочная сборка уже быстрая: изменение нашего кода пересобирается
# за несколько секунд. Этот скрипт нужен для другого сценария — когда
# тяжёлые зависимости (gpui со всеми x11rb, ash, naga, zbus, harfbuzz) собраны
# один раз как libgpui.so, а приложение линкуется с ними динамически:
# пересборка .so не затрагивает линковку приложения.
#
# Что делает скрипт:
#   1. копирует исходники gpui из кеша cargo во временный каталог и помечает
#      крейт как динамическую библиотеку (crate-type = ["dylib", "rlib"]);
#   2. подменяет gpui на локальную копию через --config patch.crates-io;
#   3. собирает приложение с -C prefer-dynamic (динамический std) и с rpath,
#      чтобы .so нашлись при запуске.
#
# Замеры на этом проекте (16 ядер, release of rustc 1.100):
#   холодная сборка (753 крейта):      3 мин 32 с — столько же, сколько статикой;
#   пересборка после правки своего кода: 7.2 с динамикой против 5.5 с статикой.
# То есть динамика НЕ ускоряет цикл разработки: время уходит на компиляцию
# самих зависимостей, а не на линковку. Скрипт оставлен как способ собрать
# приложение с разделяемой библиотекой (например, чтобы переиспользовать
# libgpui.so в другом бинаре или профилировщике).
#
# Использование:
#   scripts/build-debug-dyn.sh            # собрать
#   scripts/build-debug-dyn.sh --test     # собрать и прогнать тесты
#   scripts/build-debug-dyn.sh --run      # собрать и запустить
#
set -euo pipefail

root_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root_dir"

# Каталог с исходниками gpui: копия из кеша cargo с правкой манифеста.
dyn_dir="${FONTLORD_DYN_DIR:-$root_dir/target-dyn/gpui-src}"

# Отдельный каталог сборки: статические и динамические артефакты не должны
# лежать рядом, иначе переключение между ними пересобирает всё заново.
target_dir="${FONTLORD_DYN_TARGET:-$root_dir/target-dyn}"

# Кеш cargo с зависимостями: в системном ~/.cargo нет clap, поэтому берём
# локальный .cargo-home проекта, если он есть.
if [[ -d "$root_dir/.cargo-home/registry/src" ]]; then
    export CARGO_HOME="$root_dir/.cargo-home"
fi

prepare_gpui() {
    if [[ -f "$dyn_dir/Cargo.toml" ]]; then
        return
    fi

    local src
    src="$(find "${CARGO_HOME:-$HOME/.cargo}/registry/src" -maxdepth 2 -type d \
        -name 'gpui-*' 2>/dev/null | head -n 1)"
    if [[ -z "$src" ]]; then
        echo "не найден исходник gpui в кеше cargo: сначала выполните cargo fetch" >&2
        exit 1
    fi

    echo "копирую gpui из $src"
    rm -rf "$dyn_dir"
    mkdir -p "$(dirname "$dyn_dir")"
    cp -r "$src" "$dyn_dir"
    rm -f "$dyn_dir/.cargo-ok" "$dyn_dir/Cargo.toml.orig"

    # Крейт должен собираться и как динамическая библиотека.
    python3 - "$dyn_dir/Cargo.toml" <<'PY'
import sys

path = sys.argv[1]
with open(path, encoding="utf-8") as file:
    text = file.read()

if "crate-type" in text:
    raise SystemExit(0)

marker = '[lib]\nname = "gpui"\n'
if marker not in text:
    raise SystemExit("не найден раздел [lib] в манифесте gpui")

text = text.replace(
    marker,
    marker + 'crate-type = ["dylib", "rlib"]\n',
    1,
)
with open(path, "w", encoding="utf-8") as file:
    file.write(text)
PY
}

prepare_gpui

sysroot="$(rustc --print sysroot)"
triple="$(rustc -vV | sed -n 's/^host: //p')"

export RUSTFLAGS="-C prefer-dynamic -C rpath \
-L native=target/native-libs \
-C link-arg=-Wl,-rpath,$sysroot/lib \
-C link-arg=-Wl,-rpath,$sysroot/lib/rustlib/$triple/lib \
-C link-arg=-Wl,-rpath,$target_dir/debug"

export CARGO_TARGET_DIR="$target_dir"

# Офлайн-сборка: все зависимости уже в локальном кеше cargo.
offline=()
if [[ -n "${FONTLORD_OFFLINE:-}" ]]; then
    offline=(--offline)
fi

patch="patch.crates-io.gpui.path='$dyn_dir'"
mode="build"
args=()
for arg in "$@"; do
    case "$arg" in
        --test)
            mode="test"
            ;;
        --run)
            mode="run"
            ;;
        *)
            args+=("$arg")
            ;;
    esac
done

case "$mode" in
    test)
        cargo test --workspace "${offline[@]}" --config "$patch" "${args[@]}"
        ;;
    run)
        cargo build -p fontlord "${offline[@]}" --config "$patch" "${args[@]}"
        "$target_dir/debug/fontlord"
        ;;
    *)
        cargo build -p fontlord "${offline[@]}" --config "$patch" "${args[@]}"
        ;;
esac

echo
echo "Готово. Приложение: $target_dir/debug/fontlord"
echo "Запуск (путь к библиотекам уже записан в rpath):"
echo "  $target_dir/debug/fontlord"
