#!/usr/bin/env bash
# Run the bench.sh workload across two EC2 hosts via SSM Run Command.
# Usage: SRV=i-... LOAD=i-... ./aws/bench-aws.sh
set -euo pipefail
cd "$(dirname "$0")"
: "${SRV:?set SRV to the server instance id}" "${LOAD:?set LOAD to the load generator instance id}"
export AWS_REGION=ap-south-1
OUT=${OUT:-../results-aws}
DURATION=${DURATION:-10s}; MEMORY=1g
CONCURRENCY="50 100 500 1000"; CPU_CONFIGS="0 0,1"
APPS="axum-api:3001 actix-api:3002 rocket-api:3003"
IP=$(aws ec2 describe-instances --instance-ids $SRV --query 'Reservations[0].Instances[0].PrivateIpAddress' --output text)
rm -rf "$OUT"; mkdir -p "$OUT"
REDUCE='import json,sys; d=json.load(sys.stdin); print(json.dumps({k:d.get(k) for k in ("summary","latencyPercentiles","statusCodeDistribution","errorDistribution")}))'
oha_run() { # name url args...
  local name=$1 url=$2; shift 2
  ./ssm.sh $LOAD "oha -z $DURATION --no-tui --output-format json $* $url | python3 -c '$REDUCE'" > "$OUT/$name.json"
}
for cpus in $CPU_CONFIGS; do
  ncpu=$(( $(tr -cd ',' <<< "$cpus" | wc -c) + 1 ))
  for app in $APPS; do
    name=${app%%:*} port=${app##*:}; tag="${name}_${ncpu}cpu"
    echo ">> $tag (cpuset=$cpus)"
    ./ssm.sh $SRV "docker rm -f bench-server >/dev/null 2>&1 || true
docker run -d --rm --name bench-server --network host --cpuset-cpus=$cpus --memory=$MEMORY --memory-swap=$MEMORY $name >/dev/null
until curl -sf http://localhost:$port/health >/dev/null; do sleep 0.2; done
docker exec bench-server cat /sys/fs/cgroup/memory.current > /tmp/idle
for i in \$(seq 1 100); do curl -s -o /dev/null -X POST -H 'Content-Type: application/json' -d \"{\\\"title\\\":\\\"todo \$i\\\"}\" http://localhost:$port/todos; done
cat /tmp/idle" > "$OUT/${tag}_idle.mem"
    ./ssm.sh $LOAD "curl -s http://$IP:$port/todos | head -c 80; echo; oha -z 3s -c 100 --no-tui --output-format quiet http://$IP:$port/todos"
    for c in $CONCURRENCY; do
      echo "   GET c=$c"
      oha_run "${tag}_get_c$c" "http://$IP:$port/todos" -c $c
      ./ssm.sh $SRV "docker exec bench-server cat /sys/fs/cgroup/memory.peak" > "$OUT/${tag}_get_c$c.mem"
    done
    echo "   POST c=100"
    oha_run "${tag}_post_c100" "http://$IP:$port/todos" -c 100 -m POST -H "'Content-Type: application/json'" -d "'{\"title\":\"bench\"}'"
    ./ssm.sh $SRV "docker exec bench-server cat /sys/fs/cgroup/memory.peak" > "$OUT/${tag}_post_c100.mem"
    ./ssm.sh $SRV "docker exec bench-server true && echo alive || echo DEAD; docker rm -f bench-server >/dev/null" > "$OUT/${tag}.status"
  done
done
python3 ../summarize.py "$OUT" | tee "$OUT/summary.md"
