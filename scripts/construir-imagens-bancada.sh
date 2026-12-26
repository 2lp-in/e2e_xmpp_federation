#!/bin/sh
# Constrói a imagem do Prosody da bancada (ticket #39):
# localhost/e2e-prosody:0.12.4-1build3, a rootfs do
# pacote pinado prosody=0.12.4-1build3 (Ubuntu 24.04) e
# da closure dele — a mesma origem da antiga extração
# pra home, agora como imagem no storage local do
# runtime (scripts/instalar-conteineres-persistente.sh).
# Nada é puxado de registro: a rootfs nasce dos .deb
# baixados sem instalar e das bibliotecas do host que os
# binários da árvore carregam (closure pelo ldd).
# Idempotente: rodar de novo reconstrói a imagem.
#
# A imagem do Burburinho não nasce aqui: ela é montada
# pelo driver a partir do artefato do commit pinado
# (src/burburinho.rs), como o binário já era.
set -eu

VERSAO="0.12.4-1build3"
IMAGEM="localhost/e2e-prosody:$VERSAO"
PODMAN="${E2E_PODMAN_BIN:-$HOME/.local/bin/podman-bancada}"
DEBS="${PROSODY_DEBS:-$HOME/.cache/prosody-debs}"

export DEBIAN_FRONTEND=noninteractive
APT_OPTS="-o Acquire::http::Proxy=${http_proxy:-} -o Acquire::https::Proxy=${https_proxy:-} -o Acquire::http::Timeout=30 -o Acquire::https::Timeout=30"

if [ ! -f "$DEBS/prosody_${VERSAO}_amd64.deb" ]; then
    mkdir -p "$DEBS"
    # shellcheck disable=SC2086
    apt-get $APT_OPTS update
    cd "$DEBS"
    # shellcheck disable=SC2086
    apt-get $APT_OPTS install -y --download-only "prosody=$VERSAO"
    cp /var/cache/apt/archives/*.deb "$DEBS/"
fi

RAIZ="$(mktemp -d)"
trap 'rm -rf "$RAIZ" "$RAIZ.tar"' EXIT
for d in "$DEBS"/*.deb; do
    dpkg-deb -x "$d" "$RAIZ"
done

# Os lançadores do pacote começam com #!/usr/bin/env
# lua5.4: o env é parte do sistema base que a árvore
# presume e nenhum binário da closure puxa — entra
# explicitamente, antes da passada do ldd.
mkdir -p "$RAIZ/usr/bin"
cp /usr/bin/env "$RAIZ/usr/bin/env"

# A closure de bibliotecas: tudo que os binários e
# módulos da árvore resolvem pelo ldd e que a árvore já
# não traz, copiado do host pro mesmo caminho — é o que
# separa "roda porque o host tem" de "a imagem é o
# artefato". Duas passadas: biblioteca de biblioteca
# também entra.
for _ in 1 2; do
    find "$RAIZ" -type f | while read -r f; do
        if head -c 4 "$f" 2>/dev/null | grep -q 'ELF'; then
            ldd "$f" 2>/dev/null | grep -oE '/[^ ]+\.so[^ ]*' || true
        fi
    done
done | sort -u | while read -r lib; do
    if [ ! -e "$RAIZ$lib" ] && [ -e "$lib" ]; then
        mkdir -p "$RAIZ$(dirname "$lib")"
        cp "$lib" "$RAIZ$lib"
    fi
done

# O marcador de versão dentro da imagem, dos metadados
# do próprio .deb: é ele que o driver confere no
# provisionar (fail fast, como o marcador da árvore).
dpkg-deb -f "$DEBS/prosody_${VERSAO}_amd64.deb" Version > "$RAIZ/VERSAO-PACOTE"

# O mínimo de /etc pra árvore se reconhecer: o daemon
# roda como root (run_as_root na config da bancada) e
# não desce pra usuária de serviço.
mkdir -p "$RAIZ/etc" "$RAIZ/tmp"
printf 'root:x:0:0:root:/root:/bin/sh\n' > "$RAIZ/etc/passwd"
printf 'root:x:0:\n' > "$RAIZ/etc/group"

tar -C "$RAIZ" -cf "$RAIZ.tar" .
"$PODMAN" import --change "LABEL org.e2e.versao-pacote=$VERSAO" "$RAIZ.tar" "$IMAGEM" >/dev/null

echo "Imagem $IMAGEM construída (versão pinada $VERSAO)"
