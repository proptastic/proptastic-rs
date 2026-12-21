#!/bin/sh
# The shares a change's mutants run in, a crate at a time, for the Mutants workflow's jobs on a pull
# request or a merge queue entry:
#
#   sh scripts/mutant-shards.sh BASE    # e.g. origin/main
#
# It prints `shards=` and a JSON list of {crate, shard, shards}, for $GITHUB_OUTPUT, and a line a
# crate to stderr. A crate the change doesn't touch gets no share, so no job. One it touches gets a
# share for every 30 mutants on its changed lines, at least 1 and at most 6: each share builds the
# crate and runs its tests once for coverage, about 10 minutes, before its mutants, at about 17 s
# each with 2 workers when many tests reach the code, and must end inside the job's 30 minutes.
# On 20 Dec 2026, #271's 91 mutants in proptastic were cut at 30 minutes, at 78% and 81%, in one
# job.
#
# The count only sizes the shares. What runs is still `mutastic run --since`, which finds the
# mutants itself, so a crate whose changed files hold none still gets its one share, as before.
# mutastic's mutants command doesn't take --since, so the changed lines are read from git here as
# --since reads them: from the merge-base of HEAD and BASE to the working tree.
set -eu

base=$1
per=30
most=6
since=$(git merge-base HEAD "$base")
list=$(mktemp)
ranges=$(mktemp)
trap 'rm -f "$list" "$ranges"' EXIT

shards='[]'
for dir in crates/*/; do
  crate=${dir#crates/}
  crate=${crate%/}
  # The proc-macro crate, which mutastic can't mutate yet; its derives are tested through the
  # library's tests, whose crate it does mutate.
  [ "$crate" = proptastic-macros ] && continue
  git diff --quiet "$since" -- "$dir" && continue
  # Each changed hunk's new lines, as path:first-last; a hunk that only removes lines has none.
  git diff -U0 --no-color --no-ext-diff --no-renames "$since" -- "$dir" | awk '
    /^\+\+\+ b\// { file = substr($2, 3) }
    /^@@/ {
      split($3, new, ",")
      first = substr(new[1], 2)
      count = (new[2] == "" ? 1 : new[2])
      if (count > 0) print file ":" first ":" first + count - 1
    }' > "$ranges"
  mutastic mutants "$dir" > "$list"
  mutants=$(awk -F: '
    NR == FNR { file[NR] = $1; first[NR] = $2; last[NR] = $3; n = NR; next }
    $1 ~ /^m[0-9a-f]+ / {
      split($0, words, " ")
      split(words[2], at, ":")
      for (i = 1; i <= n; i++)
        if (file[i] == at[1] && at[2] + 0 >= first[i] && at[2] + 0 <= last[i]) { count++; break }
    }
    END { print count + 0 }' "$ranges" "$list")
  count=$(((mutants + per - 1) / per))
  [ "$count" -lt 1 ] && count=1
  [ "$count" -gt "$most" ] && count=$most
  echo "$crate: $mutants mutants on its changed lines, in $count shares" >&2
  shards=$(printf '%s' "$shards" | jq -c --arg crate "$crate" --argjson count "$count" \
    '. + [range(1; $count + 1) | {crate: $crate, shard: ., shards: $count}]')
done
echo "shards=$shards"
