#!/bin/sh
# kisslake CI on claudebuntu: build and test one commit in a rust container.
#   claudebuntu.sh <commit>     (started by the bare repo's post-receive hook)
# Layout under $ROOT: repo.git (push target), work/ (checkout), cache/ (cargo registry and
# target dir, reused between builds), logs/<commit>.log, status (last result, one line).
# Binaries: /srv/salvage/exports/kisslake/<commit>/ and .../latest -> <commit>.
set -u
ROOT=/srv/salvage/build/kisslake
OUT=/srv/salvage/exports/kisslake
IMAGE=rust:1-bookworm
sha=$1
short=$(printf %.10s "$sha")
mkdir -p "$ROOT/logs" "$ROOT/cache/registry" "$ROOT/cache/target" "$OUT"
log="$ROOT/logs/$short.log"
exec 9>"$ROOT/lock"
flock 9   # one build at a time; later pushes queue here
echo "running $short $(date -Is)" > "$ROOT/status"
{
  echo "== kisslake $sha  $(date -Is)"
  rm -rf "$ROOT/work" && mkdir -p "$ROOT/work"
  git --git-dir="$ROOT/repo.git" archive "$sha" | tar -x -C "$ROOT/work"
  mkdir -p "$OUT/$short"
  docker run --rm \
    -v "$ROOT/work":/src -v "$ROOT/cache/registry":/usr/local/cargo/registry \
    -v "$ROOT/cache/target":/src/target -v "$OUT/$short":/out \
    -e KISSLAKE_BUILD_COMMIT="$(printf %.7s "$sha")" \
    -e KISSLAKE_BUILD_DATE="$(git --git-dir="$ROOT/repo.git" log -1 --format=%cs "$sha")" \
    -w /src "$IMAGE" sh ci/build-linux.sh
} > "$log" 2>&1
rc=$?
summary=$(grep -E '^test result' "$log" | awk '{p+=$4; f+=$6} END {printf "tests %d passed, %d failed", p, f}')
if [ $rc -eq 0 ]; then
  ln -sfn "$short" "$OUT/latest"
  echo "ok $short $(date -Is) $summary -> $OUT/$short" > "$ROOT/status"
else
  echo "FAILED $short $(date -Is) $summary (exit $rc) log: $log" > "$ROOT/status"
fi
cat "$ROOT/status" >> "$log"
