#!/bin/sh
# Regenerate rune-overlay/ from a source checkout relative to an upstream base.
#
# Usage: gen-rune-overlay.sh <source-tree> <base-sha> <output-dir> [--exclude PATH ...]
#
# Copies every file added/modified by the base..HEAD diff plus uncommitted and
# untracked files in the source working tree (excluding the given paths and
# build/font noise) into <output-dir>/<dest>, and writes manifest.tsv with the
# sha256 of the base version ("-" for new files). Run this when canonical
# Rune-side files change so the overlay stays the source of truth.
set -eu

if [ "$#" -lt 3 ]; then
	cat <<'EOF' >&2
usage: gen-rune-overlay.sh <source-tree> <base-sha> <output-dir> [--exclude PATH ...]
EOF
	exit 2
fi
source=$1
base=$2
out=$3
shift 3

excludes=
while [ "$#" -gt 0 ]; do
	case "$1" in
		--exclude)
			[ "$#" -ge 2 ] || { echo "gen-rune-overlay: --exclude needs a path" >&2; exit 2; }
			excludes="$excludes
$2"
			shift 2
			;;
		*) echo "gen-rune-overlay: unknown argument $1" >&2; exit 2 ;;
	esac
done

is_excluded() {
	path=$1
	oldIFS=$IFS
	IFS='
'
	for ex in $excludes; do
		[ -n "$ex" ] || continue
		case "$path" in
			"$ex"|"$ex"/*)
				IFS=$oldIFS
				return 0
				;;
		esac
	done
	IFS=$oldIFS
	return 1
}

git -C "$source" rev-parse --is-inside-work-tree >/dev/null 2>&1 || {
	echo "gen-rune-overlay: not a git worktree: $source" >&2
	exit 1
}
git -C "$source" cat-file -e "$base^{commit}" 2>/dev/null || {
	echo "gen-rune-overlay: base not found: $base" >&2
	exit 1
}

mkdir -p "$out"
# Regeneration clears previously generated entries but preserves the
# hand-written README.md so repeated builds do not wipe the documentation.
find "$out" -mindepth 1 -maxdepth 1 ! -name README.md -exec rm -rf {} +
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT

{
	git -C "$source" diff --name-only "$base" HEAD
	git -C "$source" status --porcelain | awk '{
		status = $1
		path = substr($0, 4)
		if (status ~ /^[RC]/ && index(path, " -> ")) {
			sub(/.* -> /, "", path)
		}
		print path
	}'
} | sed 's#^\./##' | sort -u > "$tmp"

: > "$out/manifest.tsv"
echo "# base: $base" >> "$out/manifest.tsv"
echo "# source: $(git -C "$source" rev-parse HEAD)" >> "$out/manifest.tsv"
echo "# format: <dest>TAB<base-sha256|->" >> "$out/manifest.tsv"
printf '%s\n' "$base" > "$out/base"

count=0
while IFS= read -r path; do
	[ -n "$path" ] || continue
	if is_excluded "$path"; then
		continue
	fi
	if [ ! -f "$source/$path" ]; then
		# Deleted in the working tree: the overlay has no copy. Skip for now;
		# deletions need explicit handling and should be rare in this series.
		continue
	fi
	if git -C "$source" cat-file -e "$base:$path" 2>/dev/null; then
		base_hash=$(git -C "$source" show "$base:$path" | sha256sum | awk '{print $1}')
	else
		base_hash="-"
	fi
	mkdir -p "$out/$(dirname "$path")"
	cp -f "$source/$path" "$out/$path"
	printf '%s\t%s\n' "$path" "$base_hash" >> "$out/manifest.tsv"
	count=$((count + 1))
done < "$tmp"

echo "gen-rune-overlay: wrote $count file(s) to $out (base $base)" >&2