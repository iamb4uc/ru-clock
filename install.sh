#!/usr/bin/env bash

set -euo pipefail

project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bin_dir="${HOME}/.local/bin"
config_dir="${XDG_CONFIG_HOME:-${HOME}/.config}/ru-clock"
config_file="${config_dir}/ru-clock.conf"

echo "[1/3] Building release binary..."
cargo build --release --quiet --manifest-path "${project_root}/Cargo.toml"

echo "[2/3] Installing binary to ${bin_dir}"
mkdir -p "${bin_dir}"
install -m755 "${project_root}/target/release/ru-clock" "${bin_dir}/ru-clock"

echo "[3/3] Setting up config at ${config_file}"
mkdir -p "${config_dir}"
if [ -f "${config_file}" ]; then
    echo "Existing config found; leaving it as-is."
else
    install -m644 "${project_root}/ru-clock.conf.example" "${config_file}"
    echo "Sample config copied. Tweak it to taste."
fi

echo
echo "Done. Make sure ~/.local/bin is on your PATH. Then run ru-clock"
