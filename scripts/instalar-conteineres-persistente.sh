#!/bin/sh
# Instala o runtime de contêineres da bancada (podman
# 4.9.3+ds1-1ubuntu0.2, pacote Ubuntu 24.04) de forma
# persistente na home: extrai os .deb pra
# ~/.local/podman-<versão>/, grava a configuração do
# runtime sob ~/.config/containers/ com o storage sob
# ~/.local/share/containers/, expõe o wrapper
# ~/.local/bin/podman-bancada e registra o intervalo de
# subuid/subgid que o namespace da bancada pede. Nada é
# instalado no sistema (o dpkg não é tocado), então a
# restauração de pacotes da VM não remove a bancada.
# Idempotente: rodar de novo refaz a árvore do zero.
#
# As adaptações ao ambiente desta VM estão medidas e
# nomeadas aqui e em docs/conteineres.md:
# - o driver de storage é vfs: a vista da home é ela
#   mesma um overlay (o upper dela não aceita ser upper
#   de outro overlay) e /dev/fuse não pode ser criado
#   (mknod recusado) — overlay e fuse-overlayfs estão
#   fora, e o vfs é só arquivo comum sob a home;
# - o crun é chamado pelo adaptador crun-bancada, que
#   insere --no-new-keyring depois de create/run: a
#   syscall keyctl é recusada pelo ambiente (EPERM
#   medido) e a opção é do subcomando, sem passagem pelo
#   podman;
# - o wrapper entra num namespace de usuário novo a cada
#   chamada (mapa identidade sobre o intervalo da
#   sessão): a syscall setns é recusada pelo ambiente,
#   então nada entra em namespace alheio — cada chamada
#   cria o seu e o estado em arquivos sob a home amarra
#   as chamadas.
set -eu

VERSAO="4.9.3+ds1-1ubuntu0.2"
BASE="$HOME/.local/podman-$VERSAO"
DEBS="${PODMAN_DEBS:-$HOME/.cache/podman-debs}"
CONF="$HOME/.config/containers"
STORAGE="$HOME/.local/share/containers"

export DEBIAN_FRONTEND=noninteractive
APT_OPTS="-o Acquire::http::Proxy=${http_proxy:-} -o Acquire::https::Proxy=${https_proxy:-} -o Acquire::http::Timeout=30 -o Acquire::https::Timeout=30"

if [ ! -f "$DEBS/podman_${VERSAO}_amd64.deb" ]; then
    mkdir -p "$DEBS/partial"
    # Baixa o pacote pinado e a closure que falta no
    # sistema, sem instalar nada.
    # shellcheck disable=SC2086
    apt-get $APT_OPTS update
    # shellcheck disable=SC2086
    apt-get $APT_OPTS -o Dir::Cache::Archives="$DEBS" install -y --download-only "podman=$VERSAO"
fi

rm -rf "$BASE"
mkdir -p "$BASE"
for d in "$DEBS"/*.deb; do
    case "$d" in */partial/*) continue ;; esac
    dpkg-deb -x "$d" "$BASE"
done
dpkg-deb -f "$DEBS/podman_${VERSAO}_amd64.deb" Version > "$BASE/VERSAO-PACOTE"

# O adaptador do crun (ver o cabeçalho): insere
# --no-new-keyring depois do primeiro create/run e
# executa o crun da árvore com os demais argumentos
# intactos.
cat > "$BASE/usr/bin/crun-bancada" <<EOF
#!/bin/sh
CRUN="$BASE/usr/bin/crun"
inserido=0
novo_args=""
for arg in "\$@"; do
    novo_args="\$novo_args
\$arg"
    if [ "\$inserido" = 0 ]; then
        case "\$arg" in
            create|run)
                novo_args="\$novo_args
--no-new-keyring"
                inserido=1
                ;;
        esac
    fi
done
set --
while IFS= read -r linha; do
    [ -n "\$linha" ] && set -- "\$@" "\$linha"
done <<LISTA
\$novo_args
LISTA
exec "\$CRUN" "\$@"
EOF
chmod +x "$BASE/usr/bin/crun-bancada"

# O intervalo de subuid/subgid do usuário da sessão: o
# mapa identidade do namespace da bancada
# (0,0,65536) só é autorizado se o intervalo estiver
# registrado. É a única configuração fora da home; este
# script a recria se faltar.
USUARIO="$(id -un)"
for arquivo in /etc/subuid /etc/subgid; do
    if ! grep -q "^${USUARIO}:" "$arquivo" 2>/dev/null; then
        echo "${USUARIO}:0:65536" >> "$arquivo"
    fi
done

mkdir -p "$CONF" "$STORAGE/xdg-runtime"
chmod 700 "$STORAGE/xdg-runtime"

cat > "$CONF/containers.conf" <<EOF
[engine]
conmon_path = ["$BASE/usr/bin/conmon"]
helper_binaries_dir = ["$BASE/usr/lib/podman", "$BASE/usr/bin"]
runtime = "crun"

[engine.runtimes]
crun = ["$BASE/usr/bin/crun-bancada"]
EOF

cat > "$CONF/storage.conf" <<EOF
[storage]
driver = "vfs"
graphroot = "$STORAGE/storage"
runroot = "$STORAGE/run"
EOF

cat > "$CONF/policy.json" <<'EOF'
{"default": [{"type": "insecureAcceptAnything"}]}
EOF

cat > "$HOME/.local/bin/podman-bancada" <<EOF
#!/bin/sh
# Wrapper da bancada conteinerizada (ticket #39): fixa o
# ambiente do runtime que mora na home e entra no
# namespace de usuário + montagem da bancada (mapa de
# uids identidade sobre o intervalo da sessão) antes de
# executar o podman da árvore.
BASE="$BASE"
export CONTAINERS_CONF="\$HOME/.config/containers/containers.conf"
export CONTAINERS_STORAGE_CONF="\$HOME/.config/containers/storage.conf"
export XDG_RUNTIME_DIR="\$HOME/.local/share/containers/xdg-runtime"
export LD_LIBRARY_PATH="\$BASE/usr/lib/x86_64-linux-gnu\${LD_LIBRARY_PATH:+:\$LD_LIBRARY_PATH}"
exec unshare --user --map-users=0,0,65536 --map-groups=0,0,65536 --mount "\$BASE/usr/bin/podman" "\$@"
EOF
chmod +x "$HOME/.local/bin/podman-bancada"

echo "Podman $(cat "$BASE/VERSAO-PACOTE") instalado em $BASE (wrapper: ~/.local/bin/podman-bancada)"
