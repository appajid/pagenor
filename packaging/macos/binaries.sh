# shellcheck shell=bash
# Side-effect-free helpers: source from package.sh or synthetic package-contract tests.
assemble_binary() {
  local requested="$1" output="$2" want_archs have_archs
  shift 2
  case "$requested" in
    universal) want_archs="arm64 x86_64" ;;
    aarch64) want_archs="arm64" ;;
    x86_64) want_archs="x86_64" ;;
    *) echo "error: unknown macOS architecture $requested" >&2; return 2 ;;
  esac
  if [ "$#" -eq 0 ]; then
    echo "error: no binary inputs for $output" >&2
    return 2
  elif [ "$#" -eq 1 ]; then
    cp "$1" "$output"
  else
    lipo -create -output "$output" "$@"
  fi
  lipo -info "$output"
  have_archs="$(lipo -archs "$output" | tr ' ' '\n' | awk 'NF' | sort | paste -sd ' ' -)"
  if [[ "$have_archs" != "$want_archs" ]]; then
    echo "error: $(basename "$output") architectures mismatch (want: $want_archs, has: $have_archs)" >&2
    return 1
  fi
}

smoke_version() {
  local requested="$1" bin="$2" host_arch
  host_arch="$(uname -m)"
  case "$requested" in
    universal|aarch64|x86_64) ;;
    *) echo "error: unknown macOS architecture $requested" >&2; return 2 ;;
  esac
  if [[ "$requested" = universal || ( "$requested" = aarch64 && "$host_arch" = arm64 ) || ( "$requested" = x86_64 && "$host_arch" = x86_64 ) ]]; then
    "$bin" --version
  elif [[ "$requested" = x86_64 ]] && arch -x86_64 /usr/bin/true 2>/dev/null; then
    arch -x86_64 "$bin" --version
  elif [[ "$requested" = x86_64 ]]; then
    warn "macOS: skipped $(basename "$bin") --version (cannot execute $requested binary on $host_arch host without Rosetta)"
  else
    warn "macOS: skipped $(basename "$bin") --version (cannot execute $requested binary on $host_arch host)"
  fi
}
