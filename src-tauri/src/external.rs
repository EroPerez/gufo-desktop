//! Stops a `gufo serve` the app did not start, or no longer knows it did.

use crate::process::Invocation;

/// Stops whatever `gufo` serves on port `$1`: its container, or else the
/// process. Nothing else is touched, and neither is strix-serve, whose units
/// would be started again.
const SCRIPT: &str = r#"port=$1
strix() { echo "Lo sirve strix-serve: detenlo desde la pestaña strix-serve" >&2; exit 1; }
for rt in podman docker; do
  command -v "$rt" >/dev/null 2>&1 || continue
  name=$("$rt" ps --format '{{.Names}} {{.Ports}}' 2>/dev/null | awk -v p=":$port->" 'index($0, p) { print $1; exit }')
  [ -n "$name" ] || continue
  case "$name" in stack-*) strix ;; esac
  "$rt" stop "$name" >/dev/null
  exit
done
command -v ss >/dev/null 2>&1 || { echo "Falta «ss» (paquete iproute2) para saber qué usa el puerto" >&2; exit 1; }
pids=$(ss -Hltnp "sport = :$port" | grep -o 'pid=[0-9]*' | cut -d= -f2 | sort -u)
[ -n "$pids" ] || { echo "No veo qué proceso usa el puerto $port: quizá sea de otro usuario" >&2; exit 1; }
for pid in $pids; do
  case "$(tr '\0' ' ' </proc/"$pid"/cmdline)" in
    *gufo*" serve "*) ;;
    *) echo "El puerto $port no lo usa «gufo serve»" >&2; exit 1 ;;
  esac
  grep -q '/stack-' /proc/"$pid"/cgroup 2>/dev/null && strix
done
kill $pids || exit 1
for _ in $(seq 20); do
  kill -0 $pids 2>/dev/null || exit 0
  sleep 0.5
done
kill -KILL $pids 2>/dev/null
exit 0"#;

pub fn stop(port: u16) -> Invocation {
    Invocation {
        argv: ["sh", "-c", SCRIPT, "gufo-desktop", &port.to_string()]
            .map(String::from)
            .into(),
        env: Vec::new(),
    }
}
