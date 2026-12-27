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

# ————————————————————————————————————————————————————————
# A imagem do Openfire (ticket #8):
# localhost/e2e-openfire:5.1.2, a rootfs do .deb oficial
# pinado openfire_5.1.2_all.deb (Ignite Realtime) e da
# closure de JRE que o pacote não embute
# (openjdk-21-jre-headless 21.0.13.1+2-1~24.04.1),
# pela mesma receita.
#
# Diferenças medidas em relação às irmãs:
# 1. O .deb do Openfire não vem do apt: é o artefato
#    oficial pinado, com o sha256 registrado no ticket
#    #8 conferido aqui antes de qualquer extração —
#    divergência é fail fast, nunca download novo. A
#    extração foi autorizada nominalmente pela Lumen
#    em 2026-12-26 (docs/openfire.md).
# 2. A closure do JRE vem de quatro .deb nomeados (a
#    medição do spike: o resto da closure entra pelo
#    ldd a partir do host, como nas irmãs). Os .deb são
#    baixados direto pro diretório da bancada — nunca
#    copiados do cache geral do apt.
# 3. A rootfs tem ~320 MB: staging na home, como a do
#    ejabberd. O passwd traz a usuária openfire como
#    uid 0, pelo mesmo raciocínio da irmã (a bancada é
#    descartável e roda como root nesta VM).

VERSAO_OF="5.1.2"
IMAGEM_OF="localhost/e2e-openfire:$VERSAO_OF"
DEBS_OF="${OPENFIRE_DEBS:-$HOME/.cache/openfire-debs}"
SHA_OF="354e14ebf80c03eee05649a43d52338a77797bb41529a4f1486c49e784119f9d"

if [ ! -f "$DEBS_OF/openfire_${VERSAO_OF}_all.deb" ]; then
    echo "artefato pinado ausente: $DEBS_OF/openfire_${VERSAO_OF}_all.deb (sha256 esperado $SHA_OF)" >&2
    exit 1
fi
echo "$SHA_OF  $DEBS_OF/openfire_${VERSAO_OF}_all.deb" | sha256sum -c - >/dev/null

if ! ls "$DEBS_OF"/openjdk-21-jre-headless_*.deb >/dev/null 2>&1; then
    mkdir -p "$DEBS_OF"
    cd "$DEBS_OF"
    # shellcheck disable=SC2086
    apt-get $APT_OPTS download openjdk-21-jre-headless java-common ca-certificates-java libpcsclite1
fi
VERSAO_JRE="$(dpkg-deb -f "$DEBS_OF"/openjdk-21-jre-headless_*.deb Version)"

RAIZ_OF="$(mktemp -d "$HOME/.cache/openfire-build.XXXXXX")"
trap 'rm -rf "$RAIZ" "$RAIZ.tar" "$RAIZ_EJ" "$RAIZ_EJ.tar" "$RAIZ_OF" "$RAIZ_OF.tar"' EXIT
for d in "$DEBS_OF"/*.deb; do
    dpkg-deb -x "$d" "$RAIZ_OF"
done

# O sistema base presumido pelos scripts do pacote e
# pelo preparo da instância (openfire.sh é shell; o
# driver usa bash/openssl/keytool dentro da imagem).
mkdir -p "$RAIZ_OF/usr/bin"
cp /usr/bin/env "$RAIZ_OF/usr/bin/env"
for b in bash sh id cat dirname basename sleep hostname date grep sed awk \
         head tail wc tr cut sort uniq tee touch mkdir rm ls uname readlink \
         realpath expr test echo kill chmod chown ln cp mv mktemp printf \
         false true pwd openssl; do
    src="$(command -v "$b" 2>/dev/null || true)"
    if [ -n "$src" ] && [ -f "$src" ]; then
        cp "$src" "$RAIZ_OF/usr/bin/$b"
    fi
done
mkdir -p "$RAIZ_OF/bin"
ln -sf /usr/bin/bash "$RAIZ_OF/bin/bash"
ln -sf /usr/bin/sh "$RAIZ_OF/bin/sh"

for _ in 1 2; do
    find "$RAIZ_OF" -type f | while read -r f; do
        if head -c 4 "$f" 2>/dev/null | grep -q 'ELF'; then
            ldd "$f" 2>/dev/null | grep -oE '/[^ ]+\.so[^ ]*' || true
        fi
    done
done | sort -u | while read -r lib; do
    if [ ! -e "$RAIZ_OF$lib" ] && [ -e "$lib" ]; then
        mkdir -p "$RAIZ_OF$(dirname "$lib")"
        cp "$lib" "$RAIZ_OF$lib"
    fi
done

dpkg-deb -f "$DEBS_OF/openfire_${VERSAO_OF}_all.deb" Version > "$RAIZ_OF/VERSAO-PACOTE"

mkdir -p "$RAIZ_OF/etc" "$RAIZ_OF/tmp"
printf 'openfire:x:0:0:openfire:/var/lib/openfire:/bin/sh\nroot:x:0:0:root:/root:/bin/sh\n' > "$RAIZ_OF/etc/passwd"
printf 'openfire:x:0:\nroot:x:0:\n' > "$RAIZ_OF/etc/group"

tar -C "$RAIZ_OF" -cf "$RAIZ_OF.tar" .
"$PODMAN" import --change "LABEL org.e2e.versao-pacote=$VERSAO_OF" --change "LABEL org.e2e.versao-jre=$VERSAO_JRE" "$RAIZ_OF.tar" "$IMAGEM_OF" >/dev/null

echo "Imagem $IMAGEM_OF construída (versão pinada $VERSAO_OF, JRE $VERSAO_JRE)"
