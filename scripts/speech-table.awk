# Turns the numbers of scripts/speech-compare.sh into one table for both models.
# A list is kept as text, one value after the other, under a key that starts with the model.

function add(key, value) { all[key] = all[key] " " value }

# The value at this place of the sorted list: 0.5 is the median, 1 is the worst.
function at(key, place,    list, n, i, j, t) {
  n = split(all[key], list, " ")
  if (n == 0) return "-"
  for (i = 2; i <= n; i++)
    for (j = i; j > 1 && list[j - 1] + 0 > list[j] + 0; j--) {
      t = list[j]; list[j] = list[j - 1]; list[j - 1] = t
    }
  i = int(n * place + 0.5)
  return list[i < 1 ? 1 : i]
}

function row(label, a, b) { printf "| %s | %s | %s |\n", label, a, b }

function both(label, key, place, unit) {
  row(label, at(A " " key, place) unit, at(B " " key, place) unit)
}

function four(m, kind,    i, text) {
  for (i = 3; i <= 6; i++)
    if ((m " " kind " " i) in all) text = text (text == "" ? "" : ", ") at(m " " kind " " i, 0.5)
  return text
}

function rate(m) {
  return sprintf("%.1f%% (%d of %d words)", 100 * wrong[m] / said[m], wrong[m], said[m])
}

BEGIN { A = "moonshine-streaming-medium-Q8_0"; B = "parakeet-tdt-0.6b-v3-Q8_0" }

$1 == "file" {
  m = $2; f = $3
  if (!((m, f) in errors)) {
    errors[m, f] = $4; wrong[m] += $4; said[m] += $5
    if (!(f in words)) { order[++count] = f; words[f] = $5; sound[f] = $6 }
  } else if (errors[m, f] != $4) changed = 1
  add(m " time", $7); add(m " time " f, $7)
  if (f == order[1]) add(m " opening", $7)
  heard[m] += $6; spent[m] += $7
}
$1 == "load" {
  if (loads[$2]++) add($2 " load", $3); else opening[$2] = $3 " s"
  add($2 " again", $4)
}
$1 ~ /^memory/ { for (i = 3; i <= 6; i++) add($2 " " $1 " " i, $i) }
# What the whole machine has wired, as the rise since before the load.
$1 == "memory2" { for (i = 4; i <= 5; i++) add($2 " wired " i, $i - $3) }
$1 == "peak" { add($2 " resident", $3); add($2 " footprint", $4) }

END {
  printf "Recordings: %s. %d recordings, %d runs of each model.\n\n", set, count, runs
  row("", "Moonshine v2 Medium", "Parakeet TDT 0.6B v3")
  row("---", "---", "---")
  row("Word error rate of the set", rate(A), rate(B))
  row("Load: first of a new build", opening[A], opening[B])
  both("Load: later runs, median", "load", 0.5, " s")
  both("Load: later runs, worst", "load", 1, " s")
  both("Load again in the same process, 3 s after the unload, median", "again", 0.5, " s")
  both("Time to transcript: median", "time", 0.5, " s")
  both("Time to transcript: worst", "time", 1, " s")
  both("Time to transcript: first recording after a load, median", "opening", 0.5, " s")
  row("Times as fast as the sound", sprintf("%.0f", heard[A] / spent[A]), sprintf("%.0f", heard[B] / spent[B]))
  row("Footprint in MB: before load, loaded, after the set, unloaded", four(A, "memory1"), four(B, "memory1"))
  row("Resident in MB: before load, loaded, after the set, unloaded", four(A, "memory0"), four(B, "memory0"))
  row("Wired in the whole machine in MB, more than before load: loaded, after the set", \
    four(A, "wired"), four(B, "wired"))
  both("Highest footprint of the process, median", "footprint", 0.5, " MB")
  both("Highest resident memory of the process, median", "resident", 0.5, " MB")
  printf "\nThe wrong words were %s in every run.\n\n", changed ? "not the same" : "the same"
  print "| Recording | Sound | Words | Moonshine: wrong | Parakeet: wrong | Moonshine: time, median | Parakeet: time, median |"
  print "| --- | --- | --- | --- | --- | --- | --- |"
  for (i = 1; i <= count; i++) {
    f = order[i]
    printf "| %s | %s s | %d | %d | %d | %s s | %s s |\n", f, sound[f], words[f], \
      errors[A, f], errors[B, f], at(A " time " f, 0.5), at(B " time " f, 0.5)
  }
}
