#!/bin/sh
# Instala o Prosody pinado (0.12.4-1build3, pacote Ubuntu 24.04)
# de forma persistente na home: extrai o .deb e as dependências
# pra ~/.local/prosody-<versão>/ e expõe wrappers em ~/.local/bin.
# Nada é instalado no sistema (dpkg não é tocado), então a
# restauração de pacotes da VM não remove a bancada.
# Idempotente: rodar de novo refaz a árvore do zero.
set -eu

VERSAO="0.12.4-1build3"
BASE="$HOME/.local/prosody-$VERSAO"
DEBS="${PROSODY_DEBS:-$HOME/.cache/prosody-debs}"

export DEBIAN_FRONTEND=noninteractive
APT_OPTS="-o Acquire::http::Proxy=${http_proxy:-} -o Acquire::https::Proxy=${https_proxy:-} -o Acquire::http::Timeout=30 -o Acquire::https::Timeout=30"

if [ ! -f "$DEBS/prosody_${VERSAO}_amd64.deb" ]; then
    mkdir -p "$DEBS"
    # shellcheck disable=SC2086
    apt-get $APT_OPTS update
    cd "$DEBS"
    # Baixa o pacote pinado e as dependências que faltam no
    # sistema, sem instalar nada.
    # shellcheck disable=SC2086
    apt-get $APT_OPTS install -y --download-only "prosody=$VERSAO"
    cp /var/cache/apt/archives/*.deb "$DEBS/"
fi

rm -rf "$BASE"
mkdir -p "$BASE"
for d in "$DEBS"/*.deb; do
    dpkg-deb -x "$d" "$BASE"
done

# Os lançadores do pacote trazem os caminhos do sistema
# gravados; na cópia da home eles apontam pra árvore da home.
for f in "$BASE/usr/bin/prosody" "$BASE/usr/bin/prosodyctl" "$BASE/usr/bin/prosody-migrator"; do
    [ -f "$f" ] || continue
    sed -i \
        -e "s|^CFG_SOURCEDIR=.*|CFG_SOURCEDIR='$BASE/usr/lib/prosody';|" \
        -e "s|^CFG_CONFIGDIR=.*|CFG_CONFIGDIR='$BASE/etc/prosody';|" \
        -e "s|^CFG_PLUGINDIR=.*|CFG_PLUGINDIR='$BASE/usr/lib/prosody/modules/';|" \
        -e "s|^CFG_DATADIR=.*|CFG_DATADIR='$BASE/var/lib/prosody';|" \
        "$f"
done

# O prosodyctl, ao subir como root, desce pra usuária
# prosody ANTES de carregar os módulos (startup dele) —
# a árvore precisa ser alcançável e legível por ela:
# travessia (só o+x, sem listagem) na home e em ~/.local,
# leitura na árvore inteira.
chmod o+x "$HOME" "$HOME/.local"
chmod -R a+rX "$BASE"

# A versão exata do pacote, lida dos metadados do próprio
# .deb: é o marcador que o driver da bancada confere.
dpkg-deb -f "$DEBS/prosody_${VERSAO}_amd64.deb" Version > "$BASE/VERSAO-PACOTE"
mkdir -p "$BASE/var/lib/prosody" "$BASE/etc/prosody/conf.d"

# Wrappers: o lua da árvore, com os módulos Lua da árvore
# na frente dos caminhos de busca.
for nome in prosody prosodyctl; do
    cat > "$HOME/.local/bin/$nome" <<WRAP
#!/bin/sh
BASE="$BASE"
export LUA_PATH="\$BASE/usr/share/lua/5.4/?.lua;\$BASE/usr/share/lua/5.4/?/init.lua;;"
export LUA_CPATH="\$BASE/usr/lib/x86_64-linux-gnu/lua/5.4/?.so;;"
export LD_LIBRARY_PATH="\$BASE/usr/lib/x86_64-linux-gnu\${LD_LIBRARY_PATH:+:\$LD_LIBRARY_PATH}"
exec "\$BASE/usr/bin/lua5.4" "\$BASE/usr/bin/$nome" "\$@"
WRAP
    chmod +x "$HOME/.local/bin/$nome"
done

# O daemon, ao subir como root, desce pra usuária prosody
# (opção prosody_user, padrão do pacote). Sem a usuária ele
# não sobe; a conta é de sistema, sem login.
if ! id prosody >/dev/null 2>&1; then
    useradd --system --home-dir "$BASE/var/lib/prosody" --shell /usr/sbin/nologin prosody
fi

echo "Prosody $(cat "$BASE/VERSAO-PACOTE") instalado em $BASE"
