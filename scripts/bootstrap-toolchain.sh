#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib.sh
source "$script_dir/lib.sh"
repo_root="$(akari_repo_root)"

require_runtime=0
yes_args=()
cli_mode='prompt'

for arg in "$@"; do
  case "$arg" in
    --runtime)
      require_runtime=1
      ;;
    --yes|-y)
      yes_args=(--yes)
      ;;
    --install-cli)
      cli_mode='install'
      ;;
    --no-cli)
      cli_mode='skip'
      ;;
    --help|-h)
      printf 'Usage: %s [--runtime] [--yes|-y] [--install-cli|--no-cli]\n' "${BASH_SOURCE[0]}"
      exit 0
      ;;
    *)
      printf 'Unknown option: %s\n' "$arg" >&2
      exit 2
      ;;
  esac
done

dep_scope='build'
if [[ "$require_runtime" -eq 1 ]]; then
  dep_scope='all'
fi

if ! command -v python3 >/dev/null 2>&1; then
  printf '%s\n' 'Missing required command: python3. Install python3 first and rerun this script.' >&2
  exit 1
fi

python3 "$script_dir/install-deps.py" --scope "$dep_scope" ${yes_args[@]+"${yes_args[@]}"}

if ! command -v cargo >/dev/null 2>&1; then
  printf '%s\n' 'Missing required command: cargo. Install Rust via your package manager or https://rustup.rs.' >&2
  exit 1
fi
akari_require_file "$repo_root/crates/akari-backend/Cargo.toml" 'backend Cargo manifest'

cd -- "$repo_root"

akari_resolve_sdk_binaries "$repo_root"
if [[ -z "${AKARI_RESOLVED_FLUTTER_BIN:-}" || ! -x "$AKARI_RESOLVED_FLUTTER_BIN" ]]; then
  if ! command -v fvm >/dev/null 2>&1; then
    printf '%s\n' 'Missing required command: fvm. Install FVM (https://fvm.app/documentation/getting-started/installation) or set AKARI_FLUTTER_BIN.' >&2
    exit 1
  fi
  fvm install
  fvm use --skip-pub-get
  akari_resolve_sdk_binaries "$repo_root"
fi

flutter_bin="${AKARI_RESOLVED_FLUTTER_BIN:-}"
dart_bin="${AKARI_RESOLVED_DART_BIN:-}"
flutter_cmd=(fvm flutter)
dart_cmd=(fvm dart)
if [[ -n "$flutter_bin" && -x "$flutter_bin" ]]; then
  flutter_cmd=("$flutter_bin")
fi
if [[ -n "$dart_bin" && -x "$dart_bin" ]]; then
  dart_cmd=("$dart_bin")
fi

"${flutter_cmd[@]}" config --enable-linux-desktop
"${flutter_cmd[@]}" pub get
"${dart_cmd[@]}" run packages/akari_cli/bin/akari.dart generate-scenes
cargo fetch --manifest-path "$repo_root/crates/Cargo.toml" --locked

check_args=()
if [[ "$require_runtime" -eq 1 ]]; then
  check_args+=(--runtime)
fi
bash "$script_dir/check-toolchain.sh" ${check_args[@]+"${check_args[@]}"}
printf '%s\n' 'Akari toolchain ready.'

if [[ "$cli_mode" == 'install' ]]; then
  "${dart_cmd[@]}" run packages/akari_cli/bin/akari.dart install cli
elif [[ "$cli_mode" == 'prompt' && -t 0 ]]; then
  read -r -p "Install the 'akari' CLI command and shell completion now? [Y/n] " install_cli_reply
  case "${install_cli_reply,,}" in
    ''|y|yes)
      "${dart_cmd[@]}" run packages/akari_cli/bin/akari.dart install cli
      ;;
  esac
else
  printf '%s\n' "Install the 'akari' CLI launcher with: fvm dart run packages/akari_cli/bin/akari.dart install cli"
fi
