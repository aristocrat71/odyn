#!/bin/sh
# One table for the two speech models: word error rate, load time, time to transcript and
# memory. Each of the RUNS (5) is its own process. Takes the owner's recordings when there.
set -eu

cd "$(dirname "$0")/.."
runs=${RUNS:-5}
out=target/tmp
stats=$out/speech-runs.txt
table=$out/speech-models.md
[ "$(uname -s)" = Darwin ] || { echo "This needs macOS: it uses /usr/bin/time -l." >&2; exit 1; }

set=crates/odyn-speech/tests/fixtures/commands
ls "$set"/*.wav >/dev/null 2>&1 || set=crates/odyn-speech/tests/fixtures/synthetic
set=${ODYN_SPEECH_FIXTURES:-$set}
mkdir -p "$out"
rm -f "$stats"
for model in moonshine-streaming-medium-Q8_0 parakeet-tdt-0.6b-v2-Q8_0; do
  # A new build for each model, so that its first load is the first one of a new program.
  bin=$(ODYN_SPEECH_BUILD="$(date +%s) $model" cargo test -p odyn-speech --test commands \
    --no-run 2>&1 | sed -n 's/.*Executable.*(\(.*\))/\1/p')
  run=0
  while [ "$run" -lt "$runs" ]; do
    run=$((run + 1))
    echo "$model: run $run of $runs"
    # The memory of the run before is back with the system after about 2 s.
    sleep 3
    ODYN_SPEECH_MODEL=$model.gguf ODYN_SPEECH_STATS=$stats ODYN_SPEECH_FIXTURES=$set \
      /usr/bin/time -l "$bin" >"$out/speech-run.log" 2>&1 || { cat "$out/speech-run.log"; exit 1; }
    awk -v model="$model" '/maximum resident set size/ { resident = $1 }
      /peak memory footprint/ { footprint = $1 }
      END { printf "peak %s %.0f %.0f\n", model, resident / 1048576, footprint / 1048576 }' \
      "$out/speech-run.log" >>"$stats"
  done
  grep -q "^load $model " "$stats" || { echo "No $model. Run scripts/fetch-model.sh all." >&2; exit 1; }
done

awk -v runs="$runs" -v set="$set" -f scripts/speech-table.awk "$stats" | tee "$table"
echo
echo "This table is in $table. The transcripts are in $out/speech-<model>.txt."
