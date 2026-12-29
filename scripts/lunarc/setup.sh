#!/usr/bin/env bash
# Called by ./lunarc setup in the repository or in a verified portable build.
set -euo pipefail

box=
link=false
check=false
light=false
verify=false
offline=false
from=
# The portable packager fills this constant. Never source a local manifest.
portable=
usage() {
	if [[ -n "$portable" ]]; then
		cat <<'EOF'
Lunarc portátil para Luau
Uso: ./lunarc setup [--check] [--link] [--offline] [--tools-from CARPETA]
     ./lunarc setup --verify [--tools-from CARPETA]
  --check      Comprueba el gestor y los requisitos sin descargar ni instalar.
  --verify     Verifica el gestor y las cinco descargas por SHA-256 sin ejecutarlos.
  --offline    Usa solo las descargas locales.
  --tools-from Reutiliza las descargas de otra carpeta target/lunarc para esta arquitectura.
  --link       Crea un enlace en ~/.local/bin sin sustituir otros programas.
EOF
		return
	fi
	cat <<'EOF'
Uso: ./lunarc setup [--check] [--luau-only] [--link] [--distrobox NOMBRE] [--offline] [--tools-from CARPETA]
     ./lunarc setup --verify [--tools-from CARPETA]
  --check      Comprueba los requisitos sin instalar ni compilar.
  --verify     Verifica las cinco descargas por SHA-256 sin ejecutarlas.
  --offline    Usa las descargas locales y la caché de Cargo sin acceder a la red.
  --tools-from Reutiliza las descargas de otra carpeta target/lunarc para esta arquitectura.
  --luau-only  Prepara Luau, Rojo y Lune sin compilar Sloptor.
  --link       Crea un enlace en ~/.local/bin sin sustituir otros programas.
  --distrobox  Ejecuta Cargo en el contenedor indicado.
EOF
}
while (( $# )); do
	case "$1" in
		--help|-h) usage; exit 0 ;;
		--check) check=true ;;
		--verify) verify=true ;;
		--offline) offline=true ;;
		--tools-from)
			if [[ -n "$from" || -z "${2:-}" || "$2" == -* ]]; then
				echo "Indica una carpeta con --tools-from." >&2
				exit 2
			fi
			from=$2
			if [[ "$from" != /* ]]; then from="${LUNARC_SETUP_CWD:-$PWD}/$from"; fi
			shift
			;;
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
if "$verify" && { "$check" || "$link" || "$light" || [[ -n "$box" ]]; }; then
	echo "Usa --verify por separado, con --tools-from si hace falta." >&2
	exit 2
fi

case "$(uname -sm)" in
	'Linux x86_64')
		arch=x86_64
		lsp_arch=x86_64
		lsp_sha=8da6ed202c577bca5907ba40d43eb8f50c8807f427a866622c8831fdc11418c2
		rojo_sha=4d451aa970f3c5f2bd28382fab7998c4e4e15c2090ba5dbd59b807d6eeacd863
		lune_sha=319d7ffaca3a0c18ce3bea918f05a9c4d92baec66b9dde4b497d528bdead6b7e
		rojo_bin=a8b7d86abd6d4fded83975acb6849562f693f875eb0c37c14e728ef25cbb79f7
		lune_bin=98751224493bd3ada0fe1d7ca621fab1a88e7f50cdb698ab13f19ad0e79e1840
		lsp_bin=e330286c638c05057e360e7e18c10087138f9a60e240639652a1b593e9a009c1
		;;
	'Linux aarch64')
		arch=aarch64
		lsp_arch=arm64
		lsp_sha=840f1a91119fccf677bedebc695bc7ec74cb72be130cab890d7dcc733517036b
		rojo_sha=f9fbb80a688108e1e9114276f70bee16fd8722dc2a860766a8ebc97f97caafff
		lune_sha=54cddb21812ef229769036b63ddd69ab1fecdc66f72ee1559f5c7874bf2ec33a
		rojo_bin=9289b183ee8df0823aeb698dc4253dde4407b695a5af8de4ab6d0dbc8af03aff
		lune_bin=08eae7e11906782a24e1e891b130954f82c4a9c64f748dbaa050620c2a3ed730
		lsp_bin=281e39f46315ab6481759af64911025f743d5e844c57a567cb084debcb2c58fe
		;;
	*) echo "El instalador admite Linux x86_64 y aarch64." >&2; exit 1 ;;
esac

base=target/lunarc
bin=$base/bin
assets=(bin/rojo bin/lune bin/luau-lsp Rojo.rbxm globalTypes.None.d.luau)
declare -A digests=(
	[bin/rojo]=$rojo_bin [bin/lune]=$lune_bin [bin/luau-lsp]=$lsp_bin
	[Rojo.rbxm]=$(<crates/lunarc/src/studio/rojo.sha256)
	[globalTypes.None.d.luau]=cbc2c2694857635f518d4e187e4345d5832c65a9a4bfc9e91c8d67b28e556984
)

matches_digest() {
	local path=$1 digest=$2 hash
	[[ -f "$path" && ! -L "$path" ]] || return 1
	hash=$(sha256sum < "$path") || return 1
	[[ "${hash%% *}" == "$digest" ]]
}

if [[ -n "$portable" ]]; then
	IFS=: read -r machine version expected <<<"$portable"
	if [[ "$arch" != "$machine" ]]; then
		echo "Este paquete es para Linux $machine. Descarga la variante para Linux $arch." >&2
		exit 1
	fi
	if [[ -n "$box" ]]; then
		echo "El paquete portátil de Luau ya está compilado. Omite --distrobox." >&2
		exit 2
	fi
	if [[ -L target || -L target/fastrel || ! -x target/fastrel/lunarc ]] ||
		! matches_digest target/fastrel/lunarc "$expected"; then
		echo "Revisa la huella del paquete de Lunarc y extráelo en una carpeta nueva." >&2
		exit 1
	fi
	light=true
fi

verify_assets() {
	local dir=$1 failed=0 asset
	if [[ -L "$dir" || -L "$dir/bin" ]]; then
		echo "Se omitió una carpeta de herramientas enlazada en $dir." >&2
		return 1
	fi
	for asset in "${assets[@]}"; do
		if matches_digest "$dir/$asset" "${digests[$asset]}"; then
			echo "OK · $asset"
		else
			echo "Falta $asset o su SHA-256 no coincide para Linux $arch." >&2
			failed=1
		fi
	done
	if (( failed )); then
		echo "Repite ./lunarc setup con conexión o elige otra carpeta con --tools-from." >&2
		return 1
	fi
}

if "$offline" || "$verify" || [[ -n "$from" ]]; then
	command -v sha256sum >/dev/null || { echo "Falta sha256sum." >&2; exit 1; }
	verify_assets "${from:-$base}"
	if "$verify"; then
		echo "Linux $arch · cinco descargas verificadas. No se ejecutó ninguna."
		exit 0
	fi
fi

if [[ -L "$base" || -L "$bin" || -L "$base/luau-only" ]]; then
	echo "Revisa los enlaces simbólicos en target/lunarc antes de instalar." >&2
	exit 1
fi
missing=()
required=(sha256sum mktemp mkdir chmod mv rm)
if [[ -n "$from" ]]; then
	required+=(cp)
elif ! "$offline"; then
	required+=(curl unzip)
fi
for tool in "${required[@]}"; do
	command -v "$tool" >/dev/null || missing+=("$tool")
done

# Only rotor_cli builds mimalloc. Check the native CMake toolchain before
# starting Cargo, and keep the Luau and portable installs independent of it.
check_sloptor_tools() {
	local cmake=${HOST_CMAKE:-${CMAKE:-cmake}} generator=${HOST_CMAKE_GENERATOR:-${CMAKE_GENERATOR:-Unix Makefiles}}
	local version
	# cmake-rs prefers native target overrides to HOST_CMAKE and CMAKE.
	if [[ "$rust" =~ $'\nhost: '([a-zA-Z0-9_-]+) ]]; then
		local target=${BASH_REMATCH[1]//-/_}
		local program_key=CMAKE_$target generator_key=CMAKE_GENERATOR_$target
		cmake=${!program_key:-$cmake}
		generator=${!generator_key:-$generator}
	fi
	if ! version=$(LC_ALL=C "$cmake" --version 2>/dev/null) ||
		[[ ! "$version" =~ ^cmake\ version\ ([0-9]+)\.([0-9]+) ]] ||
		(( BASH_REMATCH[1] < 3 || (BASH_REMATCH[1] == 3 && BASH_REMATCH[2] < 18) )); then
		missing+=("cmake 3.18 o posterior para compilar Sloptor")
	fi
	case "$generator" in
		"Unix Makefiles")
			command -v gmake >/dev/null || command -v make >/dev/null || command -v smake >/dev/null ||
				missing+=("make para el generador de CMake")
			;;
		Ninja|"Ninja Multi-Config")
			command -v ninja-build >/dev/null || command -v ninja >/dev/null || command -v samu >/dev/null ||
				missing+=("ninja para el generador de CMake")
			;;
	esac
}

if [[ -n "$portable" ]]; then
	rust="Lunarc $version · Luau portátil"
elif [[ -n "$box" ]]; then
	command -v distrobox >/dev/null || missing+=(distrobox)
else
	for tool in cargo rustc cc; do
		command -v "$tool" >/dev/null || missing+=("$tool")
	done
	rust=
	if command -v rustc >/dev/null; then
		rust=$(RUSTUP_AUTO_INSTALL=0 rustc --version --verbose 2>/dev/null || true)
		if [[ ! "$rust" =~ ^rustc\ ([0-9]+)\.([0-9]+)\. ]] || (( BASH_REMATCH[1] < 1 || (BASH_REMATCH[1] == 1 && BASH_REMATCH[2] < 100) )); then
			missing+=("Rust 1.100 o posterior")
		fi
	fi
	if ! "$light"; then check_sloptor_tools; fi
	rust=${rust%%$'\n'*}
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
	if [[ -n "$portable" ]]; then
		echo "Consulta los requisitos del paquete de Luau en LEEME.md." >&2
	else
		echo "Revisa los requisitos de docs/lunarc.md. Para usar Rust en Distrobox añade --distrobox NOMBRE." >&2
		if ! "$light"; then echo "Para trabajar solo con Luau, usa ./lunarc setup --luau-only." >&2; fi
	fi
	exit 1
fi
if "$check"; then
	echo "Linux $arch · requisitos locales disponibles"
	if [[ -n "$box" ]]; then
		echo "Comprueba Rust 1.100, Cargo y cc dentro de $box antes de instalar."
		if ! "$light"; then echo "Para Sloptor comprueba también CMake 3.18 o posterior y su generador dentro del contenedor."; fi
	else
		echo "$rust"
	fi
	if ! "$light" && ! (command -v node >/dev/null && command -v npm >/dev/null); then
		echo "Para instalar paquetes de TypeScript necesitarás Node.js y npm."
	fi
	exit 0
fi

mkdir -p "$bin"
tmp=$(mktemp -d target/lunarc/setup.XXXXXXXX)
trap 'rm -rf -- "$tmp"' EXIT

# Never execute an installed tool to decide whether to trust it. Prepare all
# replacements before changing any of the five downloaded files.
stage_asset() {
	local asset=$1 url=$2 archive=${3:-} dest="$tmp/${1##*/}"
	if matches_digest "$base/$asset" "${digests[$asset]}"; then return; fi
	if [[ -n "$from" ]]; then
		cp -- "$from/$asset" "$dest"
	elif "$offline"; then
		echo "Cambió $asset durante la instalación sin conexión." >&2
		exit 1
	elif [[ -n "$archive" ]]; then
		curl --fail --location --show-error --silent --retry 2 "$url" -o "$dest.zip"
		matches_digest "$dest.zip" "$archive" || { echo "SHA-256 del archivo de $asset incorrecto." >&2; exit 1; }
		unzip -p "$dest.zip" "${asset##*/}" >"$dest"
	else
		curl --fail --location --show-error --silent --retry 2 "$url" -o "$dest"
	fi
	matches_digest "$dest" "${digests[$asset]}" || { echo "SHA-256 de $asset incorrecto." >&2; exit 1; }
}

if [[ -z "$portable" ]]; then
	build=(cargo build --locked -p lunarc --profile fastrel --target-dir target --jobs "${CARGO_BUILD_JOBS:-3}")
	if "$offline"; then
		export RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true
		build+=(--offline)
	fi
	if ! "$light"; then
		build+=(-p rotor_cli)
	elif [[ ! -x target/fastrel/sloptor ]]; then
		build+=(--no-default-features)
	fi
	if [[ -n "$box" ]]; then
		if "$offline"; then build=(env RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true "${build[@]}"); fi
		distrobox enter --no-tty -n "$box" -- bash -lc "$(printf '%q ' "${build[@]}")"
	else
		"${build[@]}"
	fi
fi
stage_asset bin/rojo "https://github.com/rojo-rbx/rojo/releases/download/v7.8.1/rojo-7.8.1-linux-$arch.zip" "$rojo_sha"
stage_asset bin/lune "https://github.com/lune-org/lune/releases/download/v0.11.2/lune-0.11.2-linux-$arch.zip" "$lune_sha"
stage_asset bin/luau-lsp "https://github.com/JohnnyMorganz/luau-lsp/releases/download/1.71.0/luau-lsp-linux-$lsp_arch.zip" "$lsp_sha"
stage_asset Rojo.rbxm https://github.com/rojo-rbx/rojo/releases/download/v7.8.1/Rojo.rbxm
stage_asset globalTypes.None.d.luau https://raw.githubusercontent.com/JohnnyMorganz/luau-lsp/af698a2473a0c79217164dc9608a607538aa0d62/scripts/globalTypes.None.d.luau
for asset in "${assets[@]}"; do
	if [[ -f "$tmp/${asset##*/}" ]]; then
		mv -T "$tmp/${asset##*/}" "$base/$asset"
	fi
	if [[ "$asset" == bin/* && ! -x "$base/$asset" ]]; then
		chmod +x "$base/$asset"
	fi
done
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
