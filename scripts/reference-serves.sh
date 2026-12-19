#!/bin/sh
# Checks the API reference serves for a release, as the contract's D7 asks of an edition's release
# workflow: the address the contract's `editions.rust.docs.reference` names, `{version}` the
# release, answers 200 itself, not a redirect. docs.rs builds a release's docs some minutes after
# crates.io takes it, and until then sends the address on to the crate's page, so this asks again,
# waiting twice as long each time from REFERENCE_FIRST_WAIT seconds (30) up to REFERENCE_MOST_WAIT
# (300) between, and fails once REFERENCE_WAIT seconds (3,600) have gone by without a 200.
#
#   sh scripts/reference-serves.sh 1.3.0
#
# CONTRACT names the contract to read, contract/v1.json by default. It needs curl and jq.
set -eu

version=${1:?usage: sh scripts/reference-serves.sh <version>}
contract=${CONTRACT:-$(dirname "$0")/../contract/v1.json}
first=${REFERENCE_FIRST_WAIT:-30}
most=${REFERENCE_MOST_WAIT:-300}
bound=${REFERENCE_WAIT:-3600}

case $version in
  *[!0-9.]* | '' | .* | *. | *..*)
    echo "reference-serves: $version isn't a version" >&2
    exit 2
    ;;
esac
for number in "$first" "$most" "$bound"; do
  case $number in
    '' | *[!0-9]* | 0)
      echo "reference-serves: the waits are whole seconds, at least 1: $first, $most, $bound" >&2
      exit 2
      ;;
  esac
done
template=$(jq -er '.editions.rust.docs.reference' "$contract") || {
  echo "reference-serves: $contract names no reference for rust (editions.rust.docs.reference)" >&2
  exit 2
}
case $template in
  *'{version}'*) ;;
  *)
    echo "reference-serves: the reference, $template, has no {version}" >&2
    exit 2
    ;;
esac
url=$(printf '%s\n' "$template" | sed "s/{version}/$version/g")

waited=0
wait=$first
while :; do
  status=$(curl --silent --output /dev/null --write-out '%{http_code}' --max-time 30 "$url") ||
    status=000
  if [ "$status" = 200 ]; then
    echo "reference-serves: $url serves, after ${waited}s"
    exit 0
  fi
  if [ "$waited" -ge "$bound" ]; then
    echo "::error::the API reference for $version, $url, didn't serve within ${bound}s (last: HTTP $status): see docs.rs's build log for proptastic $version" >&2
    exit 1
  fi
  if [ $((waited + wait)) -gt "$bound" ]; then
    wait=$((bound - waited))
  fi
  echo "reference-serves: $url answered HTTP $status; asking again in ${wait}s"
  sleep "$wait"
  waited=$((waited + wait))
  wait=$((wait * 2))
  if [ "$wait" -gt "$most" ]; then
    wait=$most
  fi
done
