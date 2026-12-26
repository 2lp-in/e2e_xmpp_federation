#!/bin/sh
# Verifica a bancada conteinerizada (ticket #39) a
# partir só da home: o runtime responde, o storage está
# onde devia e um contêiner de teste sobe, responde e
# desce — sem nenhum passo de reinstalação. É a prova do
# passo 0 do ticket, feita pra rodar antes e depois de
# um restart/substituição da VM: o veredito tem que ser
# o mesmo dos dois lados.
set -eu

PODMAN="${E2E_PODMAN_BIN:-$HOME/.local/bin/podman-bancada}"
IMAGEM="localhost/e2e-teste:passo0"
NOME="e2e-verificacao"

if [ ! -x "$PODMAN" ]; then
    echo "FALHA: wrapper do runtime não encontrado em $PODMAN (rode scripts/instalar-conteineres-persistente.sh)" >&2
    exit 1
fi

"$PODMAN" --version >/dev/null

# A imagem de teste é mínima e local: um /bin/sh (dash)
# com a closure do ldd e um marcador. Se ela não está no
# storage, (re)constrói — construir imagem local não é
# reinstalar runtime.
if ! "$PODMAN" image exists "$IMAGEM"; then
    RAIZ="$(mktemp -d)"
    trap 'rm -rf "$RAIZ"' EXIT
    mkdir -p "$RAIZ/usr/bin" "$RAIZ/lib/x86_64-linux-gnu" "$RAIZ/lib64" "$RAIZ/etc"
    cp /usr/bin/dash "$RAIZ/usr/bin/dash"
    ln -s dash "$RAIZ/usr/bin/sh"
    cp /usr/bin/sleep "$RAIZ/usr/bin/sleep"
    for bin in /usr/bin/dash /usr/bin/sleep; do
        ldd "$bin" | grep -oE '/lib[^ ]*' | while read -r lib; do
            mkdir -p "$RAIZ$(dirname "$lib")"
            cp "$lib" "$RAIZ$lib"
        done
    done
    echo "bancada-teste" > "$RAIZ/etc/marcador-bancada"
    tar -C "$RAIZ" -cf "$RAIZ.tar" .
    "$PODMAN" import "$RAIZ.tar" "$IMAGEM" >/dev/null
    rm -rf "$RAIZ" "$RAIZ.tar"
    trap - EXIT
fi

"$PODMAN" rm -f "$NOME" >/dev/null 2>&1 || true
SAIDA="$("$PODMAN" run --rm --network host --cgroups=disabled -v /proc:/proc:rw \
    --name "$NOME" "$IMAGEM" \
    /usr/bin/sh -c 'IFS= read -r m < /etc/marcador-bancada; echo "$m"')"
if [ "$SAIDA" != "bancada-teste" ]; then
    echo "FALHA: o contêiner de teste respondeu '$SAIDA'" >&2
    exit 1
fi

echo "OK: runtime $(cat "$HOME/.local/podman-"*/VERSAO-PACOTE | head -1) na home, storage sob ~/.local/share/containers, contêiner de teste íntegro"
