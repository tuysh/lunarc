#!/usr/bin/env bash
# Called by ./lunarc setup in the repository root. No system-wide installation.
set -euo pipefail

box=
link=false
while (( $# )); do
	case "$1" in
		--link) link=true ;;
		--distrobox)
			if [[ -z "${2:-}" || "$2" == -* ]]; then
				echo "Falta el nombre de Distrobox." >&2
				exit 2
			fi
			box=$2
			shift
			;;
		*) echo "Uso: ./lunarc setup [--link] [--distrobox NOMBRE]" >&2; exit 2 ;;
	esac
	shift
done

case "$(uname -sm)" in
	'Linux x86_64')
		arch=x86_64
		rojo_sha=4d451aa970f3c5f2bd28382fab7998c4e4e15c2090ba5dbd59b807d6eeacd863
		lune_sha=319d7ffaca3a0c18ce3bea918f05a9c4d92baec66b9dde4b497d528bdead6b7e
		;;
	'Linux aarch64')
		arch=aarch64
		rojo_sha=f9fbb80a688108e1e9114276f70bee16fd8722dc2a860766a8ebc97f97caafff
		lune_sha=54cddb21812ef229769036b63ddd69ab1fecdc66f72ee1559f5c7874bf2ec33a
		;;
	*) echo "El instalador admite Linux x86_64 y aarch64." >&2; exit 1 ;;
esac

bin=target/lunarc/bin
mkdir -p "$bin"
tmp=$(mktemp -d target/lunarc/setup.XXXXXXXX)
trap 'rm -rf -- "$tmp"' EXIT

install_tool() {
	local repo=$1 name=$2 version=$3 digest=$4
	if [[ -x "$bin/$name" && $("$bin/$name" --version) == *" $version" ]]; then return; fi
	local url="https://github.com/$repo/releases/download/v$version/$name-$version-linux-$arch.zip"
	curl --fail --location --show-error --silent --retry 2 "$url" -o "$tmp/$name.zip"
	echo "$digest  $tmp/$name.zip" | sha256sum --check
	unzip -p "$tmp/$name.zip" "$name" > "$tmp/$name"
	chmod +x "$tmp/$name"
	mv -T "$tmp/$name" "$bin/$name"
}

build=(cargo build --locked -p rotor_cli -p lunarc --profile fastrel --jobs "${CARGO_BUILD_JOBS:-3}")
if [[ -n "$box" ]]; then
	distrobox enter --no-tty -n "$box" -- bash -lc "$(printf '%q ' "${build[@]}")"
else
	"${build[@]}"
fi
install_tool rojo-rbx/rojo rojo 7.8.1 "$rojo_sha"
install_tool lune-org/lune lune 0.11.2 "$lune_sha"
printf '%s (Sloptor %s) · %s · %s\n' "$(target/fastrel/lunarc --version)" "$(target/fastrel/sloptor --version)" "$("$bin/rojo" --version)" "$("$bin/lune" --version)"
if "$link"; then
	dest="$HOME/.local/bin/lunarc"
	mkdir -p -- "$(dirname -- "$dest")"
	if [[ ! "$dest" -ef "$PWD/lunarc" ]]; then
		ln -sT -- "$PWD/lunarc" "$dest" || { echo "No se sustituyó $dest. Revisa el destino." >&2; exit 1; }
	fi
	echo "Lanzador disponible en $dest"
	if [[ ":${PATH}:" != *":$HOME/.local/bin:"* ]]; then
		echo "Añade a tu perfil de Bash la línea export PATH=\"\$HOME/.local/bin:\$PATH\""
	fi
fi
