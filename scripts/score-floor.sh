#!/bin/sh
# Holds a whole mutastic run to a score floor, read from the events it wrote with --format=jsonl:
#
#   scripts/score-floor.sh events.jsonl 75
#
# CI's whole runs judge new misses with --fail-on-new, which sets the threshold aside, so the
# floor is checked here, on the score in the run's run-finished event. A floor is the score the
# code had when it was set, rounded down: raise it as tests catch more, never lower it.
set -eu
events=$1
floor=$2
score=$(jq -r 'select(.reason == "run-finished") | .score' "$events")
if [ -z "$score" ]; then
  echo "::error::$events has no run-finished event: the run didn't finish"
  exit 1
fi
summary=$(jq -r 'select(.reason == "run-finished")
  | "\(.killed) caught, \(.survived) missed, \(.noCoverage) not covered, \(.timeout) timed out"' \
  "$events")
if awk -v score="$score" -v floor="$floor" 'BEGIN { exit !(score >= floor) }'; then
  echo "mutation score $score, at or above the floor of $floor ($summary)"
else
  echo "::error::mutation score $score is below the floor of $floor ($summary)"
  exit 1
fi
