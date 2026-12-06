#!/usr/bin/env bash
# Создаёт локальные symlink'и системных библиотек, которых не хватает линкеру.
#
# Нужно для сборки gpui с X11-поддержкой: в некоторых дистрибутивах установлен
# только runtime-пакет libxkbcommon (без libxkbcommon-x11.so), и сборка падает
# с ошибкой "unable to find library -lxkbcommon-x11".
#
# Вместо этого можно установить dev-пакет:
#   Debian/Ubuntu: sudo apt install libxkbcommon-x11-dev
#   Fedora:        sudo dnf install libxkbcommon-x11-devel

set -euo pipefail

root_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
target_dir="$root_dir/target/native-libs"
mkdir -p "$target_dir"

link_lib() {
    local name="$1"
    local candidates=(
        "/usr/lib/x86_64-linux-gnu/$name.so.0"
        "/usr/lib64/$name.so.0"
        "/usr/lib/$name.so.0"
    )
    for candidate in "${candidates[@]}"; do
        if [ -e "$candidate" ]; then
            ln -sf "$candidate" "$target_dir/$name.so"
            echo "Создана ссылка: $target_dir/$name.so -> $candidate"
            return 0
        fi
    done
    echo "Не найден $name.so.0 — возможно, нужно установить dev-пакет." >&2
    return 1
}

link_lib "libxkbcommon-x11"
