#!/usr/bin/env bash
# Benchmark axum / actix / rocket in Docker under CPU + RAM limits.
# Requires: docker, oha (cargo install oha), python3.
# Usage: ./bench.sh            (builds images, runs everything, prints table)
#        DURATION=5s ./bench.sh
set -euo pipefail
cd "$(dirname "$0")"

DURATION=${DURATION:-10s}
MEMORY=${MEMORY:-1g}
CONCURRENCY=${CONCURRENCY:-"50 100 500 1000"}
# Server cores. CPUs 6,7 are hyperthread siblings of 0,1 and are left idle.
CPU_CONFIGS=${CPU_CONFIGS:-"0 0,1"}
# Load generator runs on cores the server never touches.
OHA_CPUS=${OHA_CPUS:-"2-5,8-11"}
APPS="axum-api:3001 actix-api:3002 rocket-api:3003"
OUT=results
rm -rf "$OUT" && mkdir -p "$OUT"

oha_run() { # name url [extra oha args...]
  local name=$1 url=$2; shift 2
  taskset -c "$OHA_CPUS" oha -z "$DURATION" --no-tui --output-format json "$@" "$url" > "$OUT/$name.json"
}

for app in $APPS; do
  docker build -q --build-arg APP="${app%%:*}" -t "${app%%:*}" . > /dev/null
done

for cpus in $CPU_CONFIGS; do
  ncpu=$(( $(tr -cd ',' <<< "$cpus" | wc -c) + 1 ))
  for app in $APPS; do
    name=${app%%:*} port=${app##*:}
    tag="${name}_${ncpu}cpu"
    echo ">> $tag (cpuset=$cpus, mem=$MEMORY)"

    docker rm -f bench-server > /dev/null 2>&1 || true
    # --network host avoids docker-proxy/NAT overhead skewing results.
    docker run -d --rm --name bench-server --network host \
      --cpuset-cpus="$cpus" --memory="$MEMORY" --memory-swap="$MEMORY" \
      "$name" > /dev/null
    until curl -sf "http://localhost:$port/health" > /dev/null; do sleep 0.2; done
    docker exec bench-server cat /sys/fs/cgroup/memory.current > "$OUT/${tag}_idle.mem"

    # Seed 100 todos so GET /todos returns a realistic payload.
    for i in $(seq 1 100); do
      curl -s -o /dev/null -X POST -H 'Content-Type: application/json' \
        -d "{\"title\":\"todo $i\"}" "http://localhost:$port/todos"
    done

    # Warm-up (discarded).
    taskset -c "$OHA_CPUS" oha -z 3s -c 100 --no-tui --output-format quiet "http://localhost:$port/todos"

    for c in $CONCURRENCY; do
      echo "   GET /todos c=$c"
      oha_run "${tag}_get_c$c" "http://localhost:$port/todos" -c "$c"
      docker exec bench-server cat /sys/fs/cgroup/memory.peak > "$OUT/${tag}_get_c$c.mem"
    done

    # POST last: it grows the map, which would skew later GET runs.
    echo "   POST /todos c=100"
    oha_run "${tag}_post_c100" "http://localhost:$port/todos" -c 100 -m POST \
      -H 'Content-Type: application/json' -d '{"title":"bench"}'
    docker exec bench-server cat /sys/fs/cgroup/memory.peak > "$OUT/${tag}_post_c100.mem"

    # Was the container OOM-killed or still alive?
    if docker exec bench-server true 2> /dev/null; then echo alive > "$OUT/${tag}.status"; else echo DEAD > "$OUT/${tag}.status"; fi
    docker rm -f bench-server > /dev/null 2>&1 || true
  done
done

python3 summarize.py "$OUT" | tee "$OUT/summary.md"
