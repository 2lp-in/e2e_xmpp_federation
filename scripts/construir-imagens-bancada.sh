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
#
# A segunda metade do script constrói a imagem do
# ejabberd (ticket #7), pela mesma receita.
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

# ————————————————————————————————————————————————————————
# A imagem do ejabberd (ticket #7):
# localhost/e2e-ejabberd:23.10-1, a rootfs do pacote
# pinado ejabberd=23.10-1 (Ubuntu 24.04) e da closure
# dele (o runtime Erlang inteiro), pela mesma receita.
#
# Três diferenças medidas em relação à do Prosody:
# 1. A rootfs tem ~150 MB: o staging mora na home
#    (~/.cache), não no tmpfs de /tmp, que não comporta
#    a árvore e o tar dela ao mesmo tempo.
# 2. Os scripts do pacote presumem o sistema base que
#    nenhum .deb da closure declara (bash e o núcleo do
#    coreutils: o ejabberdctl é um script bash e chama
#    id/cat/dirname/...). Eles entram explicitamente do
#    host, antes da passada do ldd — o mesmo estatuto do
#    /usr/bin/env na imagem do Prosody.
# 3. O ejabberdctl, rodando como root, desceria pra
#    usuária ejabberd via su — que a rootfs mínima não
#    tem. No passwd da imagem, a usuária ejabberd É o
#    uid 0: o `id -un` do processo responde "ejabberd"
#    e o script roda como a própria usuária, sem su.
#    A bancada é descartável e roda como root nesta VM;
#    a descida de privilégio não é propriedade sob
#    teste (o mesmo raciocínio do run_as_root do
#    Prosody, ticket #21).

VERSAO_EJ="23.10-1"
IMAGEM_EJ="localhost/e2e-ejabberd:$VERSAO_EJ"
DEBS_EJ="${EJABBERD_DEBS:-$HOME/.cache/ejabberd-debs}"

if [ ! -f "$DEBS_EJ/ejabberd_${VERSAO_EJ}_amd64.deb" ]; then
    mkdir -p "$DEBS_EJ"
    # shellcheck disable=SC2086
    apt-get $APT_OPTS update
    cd "$DEBS_EJ"
    # shellcheck disable=SC2086
    apt-get $APT_OPTS install -y --download-only "ejabberd=$VERSAO_EJ"
    cp /var/cache/apt/archives/*.deb "$DEBS_EJ/"
fi

RAIZ_EJ="$(mktemp -d "$HOME/.cache/ejabberd-build.XXXXXX")"
trap 'rm -rf "$RAIZ" "$RAIZ.tar" "$RAIZ_EJ" "$RAIZ_EJ.tar"' EXIT
for d in "$DEBS_EJ"/*.deb; do
    dpkg-deb -x "$d" "$RAIZ_EJ"
done

# O sistema base presumido pelos scripts do pacote
# (diferença 2 acima), antes da passada do ldd.
mkdir -p "$RAIZ_EJ/usr/bin"
cp /usr/bin/env "$RAIZ_EJ/usr/bin/env"
for b in bash sh id cat dirname basename sleep hostname date grep sed awk \
         head tail wc tr cut sort uniq tee touch mkdir rm ls uname readlink \
         realpath expr test echo kill chmod chown ln cp mv mktemp printf \
         false true pwd pgrep pkill; do
    src="$(command -v "$b" 2>/dev/null || true)"
    if [ -n "$src" ] && [ -f "$src" ]; then
        cp "$src" "$RAIZ_EJ/usr/bin/$b"
    fi
done
ln -sf /usr/bin/bash "$RAIZ_EJ/bin/bash"
ln -sf /usr/bin/sh "$RAIZ_EJ/bin/sh"

for _ in 1 2; do
    find "$RAIZ_EJ" -type f | while read -r f; do
        if head -c 4 "$f" 2>/dev/null | grep -q 'ELF'; then
            ldd "$f" 2>/dev/null | grep -oE '/[^ ]+\.so[^ ]*' || true
        fi
    done
done | sort -u | while read -r lib; do
    if [ ! -e "$RAIZ_EJ$lib" ] && [ -e "$lib" ]; then
        mkdir -p "$RAIZ_EJ$(dirname "$lib")"
        cp "$lib" "$RAIZ_EJ$lib"
    fi
done

dpkg-deb -f "$DEBS_EJ/ejabberd_${VERSAO_EJ}_amd64.deb" Version > "$RAIZ_EJ/VERSAO-PACOTE"

# O mínimo de /etc: a usuária ejabberd como uid 0
# (diferença 3 acima) e a root ao lado.
mkdir -p "$RAIZ_EJ/etc" "$RAIZ_EJ/tmp"
printf 'ejabberd:x:0:0:ejabberd:/var/lib/ejabberd:/bin/sh\nroot:x:0:0:root:/root:/bin/sh\n' > "$RAIZ_EJ/etc/passwd"
printf 'ejabberd:x:0:\nroot:x:0:\n' > "$RAIZ_EJ/etc/group"

tar -C "$RAIZ_EJ" -cf "$RAIZ_EJ.tar" .
"$PODMAN" import --change "LABEL org.e2e.versao-pacote=$VERSAO_EJ" "$RAIZ_EJ.tar" "$IMAGEM_EJ" >/dev/null

echo "Imagem $IMAGEM_EJ construída (versão pinada $VERSAO_EJ)"
