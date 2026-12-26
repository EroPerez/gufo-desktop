//! Stops a `gufo serve` the app did not start, or no longer knows it did.

use crate::process::Invocation;

/// Stops whatever `gufo` serves on port `$1`: its container, or else the
/// process. Nothing else is touched, and neither is strix-serve, whose units
/// would be started again.
const SCRIPT: &str = r#"port=$1
fail() { echo "$1" >&2; exit 1; }
strix() { fail "Lo sirve strix-serve: detenlo desde la pestaña strix-serve"; }
# Whether the command, one argument per line, is `gufo serve`. A newline
# inside an argument must not make it look like two.
gufo_serve() {
  { IFS= read -r program; IFS= read -r command; } || return 1
  program=${program#\"} command=${command#\"}
  case "${program##*/}" in gufo|gufo\"|.gufo-wrapped|.gufo-wrapped\") [ "${command%\"}" = serve ] ;; *) return 1 ;; esac
}
# Only what answers on 127.0.0.1, which is where the server was found: `[::]`
# is IPv6 alone, while `*` takes both.
for rt in podman docker; do
  command -v "$rt" >/dev/null 2>&1 || continue
  name=$("$rt" ps --format '{{.Names}} {{.Ports}}' 2>/dev/null | awk -v port="$port" '
    $0 ~ "(^| )(127[.]0[.]0[.]1|0[.]0[.]0[.]0):" port "->" { print $1; exit }')
  [ -n "$name" ] || continue
  case "$name" in stack-*) strix ;; esac
  "$rt" inspect --format '{{println (json .Path)}}{{range .Args}}{{println (json .)}}{{end}}' "$name" | gufo_serve ||
    fail "El contenedor $name, que usa el puerto $port, no ejecuta «gufo serve»"
  "$rt" stop "$name" >/dev/null
  exit
done
command -v ss >/dev/null 2>&1 || fail "Falta «ss» (paquete iproute2) para saber qué usa el puerto"
pids=$(ss -Hltnp "sport = :$port" |
  awk -v p="$port" '$4 == "127.0.0.1:" p || $4 == "0.0.0.0:" p || $4 == "*:" p' |
  grep -o 'pid=[0-9]*' | cut -d= -f2 | sort -u)
[ -n "$pids" ] || fail "No veo qué proceso usa el puerto $port: quizá sea de otro usuario"
for pid in $pids; do
  tr '\n\0' ' \n' </proc/"$pid"/cmdline | gufo_serve || fail "El puerto $port no lo usa «gufo serve»"
  grep -q '/stack-' /proc/"$pid"/cgroup 2>/dev/null && strix
done
alive() {
  for pid in $pids; do kill -0 "$pid" 2>/dev/null && return 0; done
  return 1
}
kill $pids || exit 1
for _ in $(seq 20); do
  alive || exit 0
  sleep 0.5
done
kill -KILL $pids 2>/dev/null
sleep 1
alive && fail "No se pudo detener lo que usa el puerto $port"
exit 0"#;

pub fn stop(port: u16) -> Invocation {
    Invocation {
        argv: ["sh", "-c", SCRIPT, "gufo-desktop", &port.to_string()]
            .map(String::from)
            .into(),
        env: Vec::new(),
    }
}
