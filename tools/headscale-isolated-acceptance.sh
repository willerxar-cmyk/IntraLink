#!/usr/bin/env bash
# Disposable Headscale/Tailscale lab. Must run in an unprivileged user + net ns.
set -euo pipefail
umask 077
if [[ "${1:-}" != --isolated ]]; then
  [[ $# == 4 && "$(id -u)" != 0 ]] || { echo "Usage (unprivileged): $0 LAB FIXTURE REPO direct|derp"; exit 2; }
  exec unshare --user --map-root-user --net --fork bash "$0" --isolated "$@"
fi
shift
lab="$1"
fixture="$2"
repo="$3"
mode="$4"
[[ "$mode" == direct || "$mode" == derp ]]
# Require a single non-root host UID mapped to root in this user namespace.
read -r inside outside count </proc/self/uid_map
if [[ "$(id -u)" != 0 || "$inside" != 0 || "$outside" == 0 || "$count" != 1 || -n "$(ip route show default)" || -n "$(ip -6 route show default)" || "$(ip -o link show | wc -l)" != 1 ]]; then
  echo "Refusing: expected isolated user/network namespace with no default route"
  exit 1
fi
run=$(mktemp -d "$lab/run.XXXXXX")
hs="$lab/bin/headscale"
ts="$lab/bin/tailscale"
td="$lab/bin/tailscaled"
pids=()
cleanup() {
  set +e
  for p in $(jobs -pr); do
    kill "$p" 2>/dev/null || true
  done
  wait 2>/dev/null || true
  # The directory contains temporary private keys, database and auth logs.
  # Remove the exact mktemp directory; stdout is the sanitized evidence.
  if [[ "$run" == "$lab"/run.* && -d "$run" ]]; then
    python3 - "$run" <<'PY'
import shutil,sys
shutil.rmtree(sys.argv[1])
PY
  fi
}
trap cleanup EXIT
echo "LAB_ISOLATED no default route; no host installation"
ip link set lo up
if [[ "$mode" == direct ]]; then
  ip link add br-lab type bridge
  ip addr add 10.77.0.1/24 dev br-lab
  ip link set br-lab up
else
  # Each peer has a separate point-to-point underlay with a route only
  # to Headscale/DERP. No route between client underlay networks.
  ip addr add 10.77.0.1/32 dev lo
fi
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -keyout "$run/ca.key" -out "$run/ca.crt" -subj '/CN=IntraLink isolated lab CA' >"$run/openssl.log" 2>&1
openssl req -newkey rsa:2048 -nodes -keyout "$run/server.key" -out "$run/server.csr" -subj '/CN=10.77.0.1' >>"$run/openssl.log" 2>&1
printf 'subjectAltName=IP:10.77.0.1\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n' >"$run/extensions.txt"
openssl x509 -req -in "$run/server.csr" -CA "$run/ca.crt" -CAkey "$run/ca.key" -CAcreateserial -out "$run/server.crt" -days 1 -extfile "$run/extensions.txt" >>"$run/openssl.log" 2>&1
export SSL_CERT_FILE="$run/ca.crt"
# No system bus or host DNS management, and no external DERP/log uploads.
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$run/no-system-bus"
export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-session-bus"
export TS_NO_LOGS_NO_SUPPORT=true
export XDG_CONFIG_HOME="$run/config"
export XDG_CACHE_HOME="$run/cache"
export XDG_DATA_HOME="$run/data"
python3 - "$lab/config-example.yaml" "$run" <<'PY'
import json,sys,yaml
from pathlib import Path
p=Path(sys.argv[2])
c=yaml.safe_load(Path(sys.argv[1]).read_text())
c.update(server_url="https://10.77.0.1:8443",listen_addr="10.77.0.1:8443",metrics_listen_addr="",disable_check_updates=True,unix_socket=str(p/"headscale.sock"),tls_cert_path=str(p/"server.crt"),tls_key_path=str(p/"server.key"))
c["noise"]["private_key_path"]=str(p/"noise.key")
c["database"]["sqlite"]["path"]=str(p/"headscale.sqlite")
c["prefixes"]={"v4":"100.64.0.0/24","v6":"fd7a:115c:a1e0::/48","allocation":"sequential"}
c["derp"]["server"].update(enabled=True,verify_clients=True,stun_listen_addr="10.77.0.1:3478",private_key_path=str(p/"derp.key"),ipv4="10.77.0.1",ipv6="")
c["derp"].update(urls=[],paths=[],auto_update_enabled=False)
c["dns"].update(magic_dns=False,base_domain="lab.invalid",override_local_dns=False,nameservers={"global":[],"split":{}},search_domains=[])
c["policy"]={"mode":"file","path":str(p/"policy.json")}
c["log"]["level"]="warn"
(p/"policy.json").write_text(json.dumps({"grants":[]}))
(p/"config.yaml").write_text(yaml.safe_dump(c))
PY
"$hs" --config "$run/config.yaml" serve >"$run/headscale.log" 2>&1 &
head=$!
pids+=("$head")
for n in $(seq 1 50); do
  if [[ -S "$run/headscale.sock" ]] && curl -fsS --cacert "$run/ca.crt" --max-time 1 https://10.77.0.1:8443/health >/dev/null 2>&1; then break; fi
  if ! kill -0 "$head" 2>/dev/null; then echo "Headscale stopped"; tail -8 "$run/headscale.log"; exit 1; fi
  sleep .2
done
curl -fsS --cacert "$run/ca.crt" --max-time 2 https://10.77.0.1:8443/health >/dev/null
"$hs" -c "$run/config.yaml" users create intralink-lab -o json >"$run/user.json" 2>"$run/user.log"
user=$(python3 -c 'import json,sys;x=json.load(open(sys.argv[1]));print(x.get("id",x.get("ID")))' "$run/user.json")
[[ "$user" =~ ^[0-9]+$ ]]
echo "HEADSCALE_HTTPS_READY local-only TLS"
declare -A holder ipaddr
for n in 1 2 3; do
  unshare --net -- sleep 300 &
  h=$!
  pids+=("$h")
  holder[$n]=$h
  for _ in $(seq 1 20); do
    if [[ "$(readlink "/proc/$h/ns/net")" != "$(readlink /proc/self/ns/net)" ]]; then break; fi
    sleep .1
  done
  [[ "$(readlink "/proc/$h/ns/net")" != "$(readlink /proc/self/ns/net)" ]]
  ip link add "veth$n" type veth peer name "peer$n"
  ip link set "peer$n" netns "$h"
  nsenter -t "$h" -n ip link set lo up
  if [[ "$mode" == direct ]]; then
    ip link set "veth$n" master br-lab
    ip link set "veth$n" up
    nsenter -t "$h" -n ip addr add "10.77.0.$((10+n))/24" dev "peer$n"
    nsenter -t "$h" -n ip link set "peer$n" up
  else
    ip addr add "10.77.$n.1/30" dev "veth$n"
    ip link set "veth$n" up
    nsenter -t "$h" -n ip addr add "10.77.$n.2/30" dev "peer$n"
    nsenter -t "$h" -n ip link set "peer$n" up
    nsenter -t "$h" -n ip route add 10.77.0.1/32 via "10.77.$n.1"
  fi
  [[ -z "$(nsenter -t "$h" -n ip route show default)" ]]
  mkdir "$run/node$n"
  "$hs" -c "$run/config.yaml" preauthkeys create --user "$user" --expiration 10m --ephemeral -o json >"$run/key$n.json" 2>"$run/key$n.log"
  python3 - "$run/key$n.json" "$run/node$n.authkey" <<'PY'
import json,sys
from pathlib import Path
p=Path(sys.argv[1]);j=json.loads(p.read_text())
k=j.get("key",j.get("Key"))
assert isinstance(k,str) and len(k)>10
Path(sys.argv[2]).write_text(k)
p.unlink()
PY
  nsenter -t "$h" -n "$td" --tun=tailscale0 --socket="$run/node$n.sock" --state=mem: --statedir="$run/node$n" --no-logs-no-support >"$run/node$n.log" 2>&1 &
  daemon=$!
  pids+=("$daemon")
  for _ in $(seq 1 50); do
    [[ -S "$run/node$n.sock" ]] && break
    kill -0 "$daemon" 2>/dev/null || { echo "Tailscaled node $n failed"; tail -10 "$run/node$n.log"; exit 1; }
    sleep .1
  done
  if ! nsenter -t "$h" -n "$ts" --socket="$run/node$n.sock" up --login-server=https://10.77.0.1:8443 --auth-key="file:$run/node$n.authkey" --hostname="intralink-lab-$n" --accept-dns=false --accept-routes=false --netfilter-mode=off --timeout=25s >"$run/up$n.log" 2>&1; then
    echo "Node $n enrollment failed (private log kept)"
    # Avoid printing auth URLs/keys or detailed status.
    grep -Ei 'certificate|TLS|timeout|permission|error|failed' "$run/up$n.log" | sed -E 's#https?://[^ ]+#<url>#g' | head -5 || true
    exit 1
  fi
  rm -f "$run/node$n.authkey"
  nsenter -t "$h" -n "$ts" --socket="$run/node$n.sock" status --json >"$run/status$n.json"
  ipaddr[$n]=$(python3 - "$run/status$n.json" <<'PY'
import json,sys,ipaddress
j=json.load(open(sys.argv[1]))
assert j["BackendState"]=="Running" and j["TUN"] is True
ips=[ipaddress.ip_address(i) for i in j["TailscaleIPs"] if ":" not in i]
assert len(ips)==1 and ips[0] in ipaddress.ip_network("100.64.0.0/24")
assert str(ips[0]) in j["Self"]["TailscaleIPs"]
print(ips[0])
PY
)
  echo "NODE $n enrolled with native TUN and verified status schema"
done
# Dedicated test policy: only first BASE -> second CLIENT's UDP port.
# Third node remains enrolled but not authorized by this network policy.
python3 -B "$repo/tools/headscale_policy.py" --base "${ipaddr[1]}" --client "${ipaddr[2]}" --port 45100 >"$run/policy.json"
kill -HUP "$head"
sleep 2
for _ in $(seq 1 30); do
  nsenter -t "${holder[1]}" -n "$ts" --socket="$run/node1.sock" status --json >"$run/status1.json"
  if python3 - "$run/status1.json" "${ipaddr[2]}" "${ipaddr[3]}" <<'PY'
import json,sys
j=json.load(open(sys.argv[1]))
ips={ip for peer in (j.get("Peer") or {}).values() for ip in (peer.get("TailscaleIPs") or [])}
assert sys.argv[2] in ips and sys.argv[3] not in ips
PY
  then break; fi
  sleep .3
done
python3 - "$run/status1.json" "${ipaddr[2]}" "${ipaddr[3]}" <<'PY'
import json,sys
j=json.load(open(sys.argv[1]))
ips={ip for peer in (j.get("Peer") or {}).values() for ip in (peer.get("TailscaleIPs") or [])}
assert sys.argv[2] in ips and sys.argv[3] not in ips
print("HEADSCALE_POLICY_PASS selected peer visible; unapproved peer not visible")
PY
nsenter -t "${holder[1]}" -n "$ts" --socket="$run/node1.sock" ping --c 3 --timeout=2s --until-direct=false "${ipaddr[2]}" >"$run/warm-path.log" 2>&1
# Confirm actual application UDP denial from excluded node, not only
# visibility. Positive control uses the same socket/port and distinct payload.
nsenter -t "${holder[2]}" -n python3 - "${ipaddr[2]}" "${ipaddr[1]}" >"$run/acl-receiver.log" 2>&1 <<'PY' &
import socket,sys,time
with socket.socket(socket.AF_INET,socket.SOCK_DGRAM) as s:
    s.bind((sys.argv[1],45100))
    s.settimeout(5)
    print("ACL_READY",flush=True)
    data,addr=s.recvfrom(32)
    assert data==b"allowed" and addr[0]==sys.argv[2]
    print("ACL_ALLOWED_PASS",flush=True)
    s.settimeout(1.5)
    try: s.recvfrom(32)
    except TimeoutError: print("ACL_DENIED_PASS",flush=True)
    else: raise RuntimeError("Unexpected packet from denied node")
PY
acl_receiver=$!
pids+=("$acl_receiver")
for _ in $(seq 1 30); do grep -q ACL_READY "$run/acl-receiver.log" && break; sleep .1; done
nsenter -t "${holder[1]}" -n python3 - "${ipaddr[1]}" "${ipaddr[2]}" <<'PY'
import socket,sys
with socket.socket(socket.AF_INET,socket.SOCK_DGRAM) as s:
    s.bind((sys.argv[1],0))
    s.sendto(b"allowed",(sys.argv[2],45100))
PY
for _ in $(seq 1 30); do grep -q ACL_ALLOWED_PASS "$run/acl-receiver.log" && break; sleep .1; done
nsenter -t "${holder[3]}" -n python3 - "${ipaddr[3]}" "${ipaddr[2]}" <<'PY'
import socket,sys
with socket.socket(socket.AF_INET,socket.SOCK_DGRAM) as s:
    s.bind((sys.argv[1],0))
    try: s.sendto(b"denied",(sys.argv[2],45100))
    except OSError: pass
PY
wait "$acl_receiver"
grep -E '^ACL_(ALLOWED|DENIED)_PASS' "$run/acl-receiver.log"
# Pinned generated protocol diagnostic over the actual tunnel.
test -x "$fixture"
for scenario in normal screen-first input-drop; do
  cp="$run/$scenario-client-peer.txt"
  bp="$run/$scenario-base-peer.txt"
  nsenter -t "${holder[2]}" -n "$fixture" CLIENT tailnet "${ipaddr[2]}:45100" "${ipaddr[1]}:45101" "$cp" "$scenario" >"$run/$scenario-client.log" 2>&1 &
  client=$!
  pids+=("$client")
  nsenter -t "${holder[1]}" -n "$fixture" BASE tailnet "${ipaddr[1]}:0" "${ipaddr[2]}:45100" "$bp" "$scenario" >"$run/$scenario-base.log" 2>&1 &
  base=$!
  pids+=("$base")
  for _ in $(seq 1 50); do
    if grep -q '^FIXTURE_ID ' "$run/$scenario-base.log" && grep -q '^FIXTURE_ID ' "$run/$scenario-client.log"; then break; fi
    sleep .1
  done
  awk '/^FIXTURE_ID /{print $2; exit}' "$run/$scenario-base.log" >"$cp"
  awk '/^FIXTURE_ID /{print $2; exit}' "$run/$scenario-client.log" >"$bp"
  wait "$base" || { grep -v '^FIXTURE_ID ' "$run/$scenario-base.log"; exit 1; }
  wait "$client" || { grep -v '^FIXTURE_ID ' "$run/$scenario-client.log"; exit 1; }
  grep -E '^(BASE_|CLIENT_|INPUT_ACK_MS)' "$run/$scenario-base.log" "$run/$scenario-client.log" | sed "s|$run/||"
  echo "TAILNET_SCENARIO_PASS $scenario"
done
# Add the third node explicitly, then exercise both streams concurrently.
python3 -B "$repo/tools/headscale_policy.py" --base "${ipaddr[1]}" --client "${ipaddr[2]}" --client "${ipaddr[3]}" --port 45100 >"$run/policy.json"
"$hs" -c "$run/config.yaml" policy check -f "$run/policy.json" >"$run/policy-check.log" 2>&1
kill -HUP "$head"
for n in 2 3; do
  for _ in $(seq 1 25); do
    nsenter -t "${holder[1]}" -n "$ts" --socket="$run/node1.sock" status --json >"$run/status1.json"
    if python3 - "$run/status1.json" "${ipaddr[$n]}" <<'PY'
import json,sys
j=json.load(open(sys.argv[1]))
sys.exit(0 if any(sys.argv[2] in (p.get("TailscaleIPs") or []) for p in (j.get("Peer") or {}).values()) else 1)
PY
    then break; fi
    sleep .3
  done
  until_direct=true
  [[ "$mode" != derp ]] || until_direct=false
  nsenter -t "${holder[1]}" -n "$ts" --socket="$run/node1.sock" ping --c 5 --timeout=2s --until-direct="$until_direct" "${ipaddr[$n]}" >"$run/path$n.log" 2>&1
  if [[ "$mode" == derp ]]; then
    grep -q 'via DERP(' "$run/path$n.log"
    if grep -E 'via [0-9]+\.[0-9]+\.[0-9]+\.[0-9]+:' "$run/path$n.log" >/dev/null; then
      echo "Unexpected direct path in DERP-only lab"; exit 1
    fi
    echo "PATH_PASS node=$n DERP (isolated underlay)"
  else
    grep -Eq 'via [0-9]+\.[0-9]+\.[0-9]+\.[0-9]+:' "$run/path$n.log"
    echo "PATH_PASS node=$n direct"
  fi
done
for n in 2 3; do
  nsenter -t "${holder[$n]}" -n "$fixture" CLIENT tailnet "${ipaddr[$n]}:45100" "${ipaddr[1]}:45101" "$run/cohort-peer$n.txt" cohort >"$run/cohort-client$n.log" 2>&1 &
  pids+=("$!")
  if [[ "$n" == 2 ]]; then c2=$!; else c3=$!; fi
done
nsenter -t "${holder[1]}" -n "$fixture" BASE_MULTI tailnet "${ipaddr[1]}:0" "${ipaddr[2]}:45100" "$run/cohort-base2.txt" "${ipaddr[3]}:45100" "$run/cohort-base3.txt" >"$run/cohort-base.log" 2>&1 &
base=$!
pids+=("$base")
for _ in $(seq 1 50); do
  if grep -q '^FIXTURE_ID ' "$run/cohort-base.log" && grep -q '^FIXTURE_ID ' "$run/cohort-client2.log" && grep -q '^FIXTURE_ID ' "$run/cohort-client3.log"; then break; fi
  sleep .1
done
for n in 2 3; do
  awk '/^FIXTURE_ID /{print $2; exit}' "$run/cohort-base.log" >"$run/cohort-peer$n.txt"
  awk '/^FIXTURE_ID /{print $2; exit}' "$run/cohort-client$n.log" >"$run/cohort-base$n.txt"
done
wait "$base" || { grep -v '^FIXTURE_ID ' "$run/cohort-base.log"; exit 1; }
wait "$c2" || { grep -v '^FIXTURE_ID ' "$run/cohort-client2.log"; exit 1; }
wait "$c3" || { grep -v '^FIXTURE_ID ' "$run/cohort-client3.log"; exit 1; }
grep -E '^(BASE_MULTI_PASS|COHORT_|CLIENT_PASS)' "$run/cohort-base.log" "$run/cohort-client2.log" "$run/cohort-client3.log" | sed "s|$run/||"
for n in 2 3; do
  nsenter -t "${holder[$n]}" -n "$fixture" CLIENT tailnet "${ipaddr[$n]}:45100" "${ipaddr[1]}:45101" "$run/spatial-peer$n.txt" "$([[ "$n" == 2 ]] && echo spatial-right || echo spatial-left)" >"$run/spatial-client$n.log" 2>&1 &
  pids+=("$!")
  if [[ "$n" == 2 ]]; then c2=$!; else c3=$!; fi
done
nsenter -t "${holder[1]}" -n "$fixture" BASE_MULTI tailnet "${ipaddr[1]}:0" "${ipaddr[2]}:45100" "$run/spatial-base2.txt" "${ipaddr[3]}:45100" "$run/spatial-base3.txt" spatial >"$run/spatial-base.log" 2>&1 &
base=$!
pids+=("$base")
for _ in $(seq 1 50); do
  if grep -q '^FIXTURE_ID ' "$run/spatial-base.log" && grep -q '^FIXTURE_ID ' "$run/spatial-client2.log" && grep -q '^FIXTURE_ID ' "$run/spatial-client3.log"; then break; fi
  sleep .1
done
for n in 2 3; do
  awk '/^FIXTURE_ID /{print $2; exit}' "$run/spatial-base.log" >"$run/spatial-peer$n.txt"
  awk '/^FIXTURE_ID /{print $2; exit}' "$run/spatial-client$n.log" >"$run/spatial-base$n.txt"
done
wait "$base" || { grep -v '^FIXTURE_ID ' "$run/spatial-base.log"; exit 1; }
wait "$c2" || { grep -v '^FIXTURE_ID ' "$run/spatial-client2.log"; exit 1; }
wait "$c3" || { grep -v '^FIXTURE_ID ' "$run/spatial-client3.log"; exit 1; }
grep -E '^(BASE_MULTI_PASS|COHORT_|SPATIAL_COHORT_PASS|CLIENT_PASS)' "$run/spatial-base.log" "$run/spatial-client2.log" "$run/spatial-client3.log" | sed "s|$run/||"
echo "HEADSCALE_COHORT_PASS mode=$mode"
