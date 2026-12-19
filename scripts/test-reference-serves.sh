#!/bin/sh
# Tests reference-serves.sh offline: curl and sleep are stand-ins on the PATH, curl answering each
# call with the next status of a list, its last again once the list runs out, or failing as when
# nothing answers, and sleep only noting how long it was asked to wait. Run it after changing
# reference-serves.sh: sh scripts/test-reference-serves.sh

here=$(cd "$(dirname "$0")" && pwd) || exit 2
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0
cases=0

mkdir "$work/bin"
cat > "$work/bin/curl" <<'EOF'
#!/bin/sh
for last; do :; done
echo "$last" >> "$STANDIN/asked"
count=$(wc -l < "$STANDIN/asked")
status=$(sed -n "${count}p" "$STANDIN/answers")
[ -n "$status" ] || status=$(tail -n 1 "$STANDIN/answers")
[ "$status" = fail ] && exit 7
printf '%s' "$status"
EOF
cat > "$work/bin/sleep" <<'EOF'
#!/bin/sh
echo "$1" >> "$STANDIN/slept"
EOF
chmod +x "$work/bin/curl" "$work/bin/sleep"
printf '{"editions":{"rust":{"docs":{"reference":"https://docs.rs/proptastic/{version}/proptastic/"}}}}\n' \
  > "$work/contract.json"

# run <answers...> -- <args...>: reference-serves.sh, curl answering as listed.
run() {
  rm -f "$work/asked" "$work/slept"
  : > "$work/answers"
  while [ "$1" != -- ]; do
    echo "$1" >> "$work/answers"
    shift
  done
  shift
  cases=$((cases + 1))
  STANDIN=$work PATH="$work/bin:$PATH" CONTRACT=${CONTRACT_FILE:-$work/contract.json} \
    sh "$here/reference-serves.sh" "$@" > "$work/out" 2> "$work/err"
  status=$?
}

# expect <name> <status> <what it slept, one line> [<text the output holds>]
expect() {
  slept=$(cat "$work/slept" 2> /dev/null | tr '\n' ' ' | sed 's/ $//')
  if [ "$status" -ne "$2" ]; then
    echo "FAIL $1: exited $status, not $2: $(cat "$work/out" "$work/err")"
    failures=$((failures + 1))
  elif [ "$slept" != "$3" ]; then
    echo "FAIL $1: slept \"$slept\", not \"$3\""
    failures=$((failures + 1))
  elif [ -n "${4:-}" ] && ! cat "$work/out" "$work/err" | grep -qF -- "$4"; then
    echo "FAIL $1: expected \"$4\", got: $(cat "$work/out" "$work/err")"
    failures=$((failures + 1))
  fi
}

run 200 -- 1.3.0
expect "a reference that serves at once" 0 "" \
  "https://docs.rs/proptastic/1.3.0/proptastic/ serves, after 0s"
if [ "$(cat "$work/asked")" != https://docs.rs/proptastic/1.3.0/proptastic/ ]; then
  echo "FAIL the address asked: $(cat "$work/asked")"
  failures=$((failures + 1))
fi

run 302 302 404 200 -- 1.3.0
expect "docs.rs still building, then serving" 0 "30 60 120" "serves, after 210s"

run fail 500 200 -- 1.3.0
expect "nothing answering, then an error, then serving" 0 "30 60" "answered HTTP 000"

run 302 -- 1.3.0
expect "never serving, within the hour" 1 "30 60 120 240 300 300 300 300 300 300 300 300 300 300 150" \
  "didn't serve within 3600s (last: HTTP 302)"

REFERENCE_FIRST_WAIT=5 REFERENCE_MOST_WAIT=15 REFERENCE_WAIT=40 run 302 -- 1.3.0
expect "waits as said" 1 "5 10 15 10" "didn't serve within 40s"

run 200 -- 1.3
expect "a two-part version is a version too" 0 ""

run 200 -- v1.3.0
expect "a tag isn't a version" 2 "" "v1.3.0 isn't a version"

run 200 --
expect "no version" 2 "" "usage: sh scripts/reference-serves.sh <version>"

REFERENCE_FIRST_WAIT=0 run 200 -- 1.3.0
expect "a wait of nothing" 2 "" "the waits are whole seconds, at least 1"

printf '{"editions":{"rust":{}}}\n' > "$work/none.json"
CONTRACT_FILE=$work/none.json run 200 -- 1.3.0
expect "a contract with no reference" 2 "" "names no reference for rust"

printf '{"editions":{"rust":{"docs":{"reference":"https://docs.rs/proptastic/"}}}}\n' \
  > "$work/latest.json"
CONTRACT_FILE=$work/latest.json run 200 -- 1.3.0
expect "a reference with no version" 2 "" "has no {version}"

echo "test-reference-serves: $cases cases, $failures failed"
[ "$failures" -eq 0 ]
