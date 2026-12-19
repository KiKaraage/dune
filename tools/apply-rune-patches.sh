#!/bin/sh
# Apply the archived Serein x Rune patch series with git am.
#
# ARCHIVAL: the canonical Rune side is now the file overlay in rune-overlay/,
# and CI no longer applies patches. This helper is kept for provenance/history
# and can be pointed at patches/archive/rune explicitly.
#
# Usage: tools/apply-rune-patches.sh [--through N] <serein-checkout> [patch-dir]
#
# The default patch dir is the patch-home repo's patches/archive/rune. --through N
# stops after patch number N (for example 7 to regenerate the lockfile patch
# separately in CI). Fails closed: a rejected patch aborts the am session and
# leaves the target checkout as it was, unless RUNE_KEEP_AM=1 asks to keep the
# in-progress rejects for inspection.
set -eu

root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
through=

usage() {
	cat <<'EOF'
usage: tools/apply-rune-patches.sh [--through N] <serein-checkout> [patch-dir]
EOF
}

while [ "$#" -gt 0 ]; do
	case "$1" in
		--through)
			[ "$#" -ge 2 ] || { usage >&2; exit 2; }
			through=$2
			shift 2
			;;
		--through=*)
			through=${1#*=}
			shift
			;;
		-h|--help)
			usage
			exit 0
			;;
		--)
			shift
			break
			;;
		-*)
			echo "apply-rune-patches: unknown option: $1" >&2
			usage >&2
			exit 2
			;;
		*)
			break
			;;
	esac
done

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
	usage >&2
	exit 2
fi

target=$1
patch_dir=${2:-"$root/patches/archive/rune"}

if ! target=$(CDPATH= cd -- "$target" 2>/dev/null && pwd); then
	echo "apply-rune-patches: target directory not found: $1" >&2
	exit 1
fi
if [ ! -d "$patch_dir" ]; then
	echo "apply-rune-patches: patch directory not found: $patch_dir" >&2
	exit 1
fi
patch_dir=$(CDPATH= cd -- "$patch_dir" && pwd)

if [ -n "$through" ]; then
	case "$through" in
		''|*[!0-9]*)
			echo "apply-rune-patches: --through expects a number" >&2
			exit 2
			;;
	esac
fi

if ! git -C "$target" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
	echo "apply-rune-patches: not a git worktree: $target" >&2
	exit 1
fi
git_dir=$(git -C "$target" rev-parse --absolute-git-dir)
if [ -d "$git_dir/rebase-apply" ]; then
	echo "apply-rune-patches: a git am/rebase is already in progress in $target" >&2
	exit 1
fi
if [ -n "$(git -C "$target" status --porcelain --untracked-files=no)" ]; then
	echo "apply-rune-patches: target checkout has tracked changes; refusing to mix patches: $target" >&2
	exit 1
fi

# Collect patch files in order without relying on word splitting for paths.
set --
for patch_file in "$patch_dir"/[0-9][0-9][0-9][0-9]-*.patch; do
	[ -f "$patch_file" ] || continue
	name=$(basename "$patch_file")
	number=${name%%-*}
	if [ -n "$through" ] && [ "$number" -gt "$through" ]; then
		continue
	fi
	set -- "$@" "$patch_file"
done

if [ "$#" -eq 0 ]; then
	echo "apply-rune-patches: no patch files found in $patch_dir" >&2
	exit 1
fi

if ! git -C "$target" \
	-c user.name="Serein Rune patchgen" \
	-c user.email="rune@localhost" \
	am --3way "$@"; then
	echo "apply-rune-patches: git am failed; rejecting the series (fail closed)" >&2
	git -C "$target" status --short >&2 || true
	if [ "${RUNE_KEEP_AM:-0}" != "1" ]; then
		git -C "$target" am --abort >/dev/null 2>&1 || true
		echo "apply-rune-patches: aborted git am; target left unchanged" >&2
	else
		echo "apply-rune-patches: RUNE_KEEP_AM=1; resolved via git am --continue or --abort" >&2
	fi
	exit 1
fi
