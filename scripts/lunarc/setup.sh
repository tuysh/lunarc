#!/usr/bin/env bash
# Called by ./lunarc setup in the repository root. No system-wide installation.
set -euo pipefail

box=
link=false
check=false
light=false
usage() {
	cat <<'EOF'
Uso: ./lunarc setup [--check] [--luau-only] [--link] [--distrobox NOMBRE]
  --check      Comprueba los requisitos sin instalar ni compilar.
  --luau-only  Prepara Luau, Rojo y Lune sin compilar Sloptor.
  --link       Crea un enlace en ~/.local/bin sin sustituir otros programas.
  --distrobox  Ejecuta Cargo en el contenedor indicado.
EOF
}
while (( $# )); do
	case "$1" in
		--help|-h) usage; exit 0 ;;
		--check) check=true ;;
		--luau-only) light=true ;;
		--link) link=true ;;
		--distrobox)
			if [[ -z "${2:-}" || "$2" == -* ]]; then
				echo "Falta el nombre de Distrobox." >&2
				exit 2
			fi
			box=$2
			shift
			;;
		*) usage >&2; exit 2 ;;
	esac
	shift
done

case "$(uname -sm)" in
	'Linux x86_64')
		arch=x86_64
		lsp_arch=x86_64
		lsp_sha=8da6ed202c577bca5907ba40d43eb8f50c8807f427a866622c8831fdc11418c2
		rojo_sha=4d451aa970f3c5f2bd28382fab7998c4e4e15c2090ba5dbd59b807d6eeacd863
		lune_sha=319d7ffaca3a0c18ce3bea918f05a9c4d92baec66b9dde4b497d528bdead6b7e
		;;
	'Linux aarch64')
		arch=aarch64
		lsp_arch=arm64
		lsp_sha=840f1a91119fccf677bedebc695bc7ec74cb72be130cab890d7dcc733517036b
		rojo_sha=f9fbb80a688108e1e9114276f70bee16fd8722dc2a860766a8ebc97f97caafff
		lune_sha=54cddb21812ef229769036b63ddd69ab1fecdc66f72ee1559f5c7874bf2ec33a
		;;
	*) echo "El instalador admite Linux x86_64 y aarch64." >&2; exit 1 ;;
esac

missing=()
for tool in curl unzip sha256sum mktemp mkdir chmod mv rm; do
	command -v "$tool" >/dev/null || missing+=("$tool")
done
if [[ -n "$box" ]]; then
	command -v distrobox >/dev/null || missing+=(distrobox)
else
	for tool in cargo rustc cc; do
		command -v "$tool" >/dev/null || missing+=("$tool")
	done
	if command -v rustc >/dev/null; then
		rust=$(RUSTUP_AUTO_INSTALL=0 rustc --version 2>/dev/null || true)
		if [[ ! "$rust" =~ ^rustc\ ([0-9]+)\.([0-9]+)\. ]] || (( BASH_REMATCH[1] < 1 || (BASH_REMATCH[1] == 1 && BASH_REMATCH[2] < 100) )); then
			missing+=("Rust 1.100 o posterior")
		fi
	fi
fi
if "$link"; then
	dest="${HOME:?Define HOME para usar --link}/.local/bin/lunarc"
	command -v ln >/dev/null || missing+=(ln)
	if [[ ( -e "$dest" || -L "$dest" ) && ! "$dest" -ef "$PWD/lunarc" ]]; then
		echo "No se sustituyó $dest. Revisa el destino o instala sin --link." >&2
		exit 1
	fi
fi
if (( ${#missing[@]} )); then
	printf 'Falta %s\n' "${missing[@]}" >&2
	echo "Revisa los requisitos de docs/lunarc.md. Para usar Rust en Distrobox añade --distrobox NOMBRE." >&2
	exit 1
fi
if "$check"; then
	echo "Linux $arch · requisitos locales disponibles"
	if [[ -n "$box" ]]; then
		echo "Comprueba Rust 1.100, Cargo y cc dentro de $box antes de instalar."
	else
		echo "$rust"
	fi
	if ! "$light" && ! (command -v node >/dev/null && command -v npm >/dev/null); then
		echo "Para instalar paquetes de TypeScript necesitarás Node.js y npm."
	fi
	exit 0
fi

bin=target/lunarc/bin
mkdir -p "$bin"
tmp=$(mktemp -d target/lunarc/setup.XXXXXXXX)
trap 'rm -rf -- "$tmp"' EXIT

install_tool() {
	local repo=$1 name=$2 version=$3 digest=$4 current
	if [[ -x "$bin/$name" ]]; then
		current=$("$bin/$name" --version 2>/dev/null || true)
		if [[ "$current" == *" $version" || "$current" == "$version" ]]; then return; fi
	fi
	local asset=${5:-"v$version/$name-$version-linux-$arch.zip"}
	local url="https://github.com/$repo/releases/download/$asset"
	curl --fail --location --show-error --silent --retry 2 "$url" -o "$tmp/$name.zip"
	echo "$digest  $tmp/$name.zip" | sha256sum --check
	unzip -p "$tmp/$name.zip" "$name" > "$tmp/$name"
	chmod +x "$tmp/$name"
	mv -T "$tmp/$name" "$bin/$name"
}

build=(cargo build --locked -p lunarc --profile fastrel --target-dir target --jobs "${CARGO_BUILD_JOBS:-3}")
if ! "$light"; then
	build+=(-p rotor_cli)
elif [[ ! -x target/fastrel/sloptor ]]; then
	build+=(--no-default-features)
fi
if [[ -n "$box" ]]; then
	distrobox enter --no-tty -n "$box" -- bash -lc "$(printf '%q ' "${build[@]}")"
else
	"${build[@]}"
fi
install_tool rojo-rbx/rojo rojo 7.8.1 "$rojo_sha"
install_tool lune-org/lune lune 0.11.2 "$lune_sha"
install_tool JohnnyMorganz/luau-lsp luau-lsp 1.71.0 "$lsp_sha" "1.71.0/luau-lsp-linux-$lsp_arch.zip"
plugin=target/lunarc/Rojo.rbxm
plugin_sha=$(<crates/lunarc/src/studio/rojo.sha256)
if [[ ! -f "$plugin" ]] || ! echo "$plugin_sha  $plugin" | sha256sum --check --status; then
	curl --fail --location --show-error --silent --retry 2 \
		https://github.com/rojo-rbx/rojo/releases/download/v7.8.1/Rojo.rbxm -o "$tmp/Rojo.rbxm"
	echo "$plugin_sha  $tmp/Rojo.rbxm" | sha256sum --check
	mv -T "$tmp/Rojo.rbxm" "$plugin"
fi
defs=target/lunarc/globalTypes.None.d.luau
defs_sha=cbc2c2694857635f518d4e187e4345d5832c65a9a4bfc9e91c8d67b28e556984
if [[ ! -f "$defs" ]] || ! echo "$defs_sha  $defs" | sha256sum --check --status; then
	curl --fail --location --show-error --silent --retry 2 \
		https://raw.githubusercontent.com/JohnnyMorganz/luau-lsp/af698a2473a0c79217164dc9608a607538aa0d62/scripts/globalTypes.None.d.luau -o "$tmp/types"
	echo "$defs_sha  $tmp/types" | sha256sum --check
	mv -T "$tmp/types" "$defs"
fi
if "$light"; then
	compiler="Luau"
	: >target/lunarc/luau-only
else
	compiler="Sloptor $(target/fastrel/sloptor --version)"
	rm -f target/lunarc/luau-only
fi
printf '%s (%s) · %s · %s · Luau LSP %s\n' "$(target/fastrel/lunarc --version)" "$compiler" "$("$bin/rojo" --version)" "$("$bin/lune" --version)" "$("$bin/luau-lsp" --version)"
if "$link"; then
	mkdir -p -- "$(dirname -- "$dest")"
	if [[ ! "$dest" -ef "$PWD/lunarc" ]]; then
		ln -sT -- "$PWD/lunarc" "$dest" || { echo "No se sustituyó $dest. Revisa el destino." >&2; exit 1; }
	fi
	echo "Lanzador disponible en $dest"
	if [[ ":${PATH}:" != *":$HOME/.local/bin:"* ]]; then
		echo "Añade a tu perfil de Bash la línea export PATH=\"\$HOME/.local/bin:\$PATH\""
	fi
fi
