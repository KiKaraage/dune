#!/bin/sh
# Refresh the archived Serein x Rune patch series against a new upstream base.
#
# ARCHIVAL: CI no longer applies patches or regenerates the lockfile patch; the
# canonical Rune side is the rune-overlay/ file overlay. This helper is kept
# for provenance/history and defaults to patches/archive/rune.
#
# Usage:
#   tools/refresh-rune-patches.sh [--upstream-repo URL] <new-base-ref>
#   tools/refresh-rune-patches.sh --ci-regenerate-lockfile [--upstream-repo URL] \
#       <base-ref> [--out DIR]
#
# Default mode is text/git only: clone upstream, git am --3way the archived
# series, and regenerate patches 0001..0006 with git format-patch --binary.
# Patch 0007 (the shell lockfile) is preserved verbatim. The script fails
# closed on rejects and does not modify the archive. The --ci-regenerate-lockfile
# mode runs Cargo and is therefore refused outside GitHub Actions; it is only
# useful for recreating the historical patch and is not used by CI.
set -eu

root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
patch_dir="$root/patches/archive/rune"
upstream_repo=${UPSTREAM_REPO_URL:-https://github.com/ViceVerse-cz/Serein.git}
mode=refresh
out_dir=

usage() {
	cat <<'EOF'
usage:
  tools/refresh-rune-patches.sh [--upstream-repo URL] <new-base-ref>
  tools/refresh-rune-patches.sh --ci-regenerate-lockfile [--upstream-repo URL] <base-ref> [--out DIR]
EOF
}

while [ "$#" -gt 0 ]; do
	case "$1" in
		--ci-regenerate-lockfile)
			mode=lockfile
			shift
			;;
		--upstream-repo)
			[ "$#" -ge 2 ] || { usage >&2; exit 2; }
			upstream_repo=$2
			shift 2
			;;
		--upstream-repo=*)
			upstream_repo=${1#*=}
			shift
			;;
		--out)
			[ "$#" -ge 2 ] || { usage >&2; exit 2; }
			out_dir=$2
			shift 2
			;;
		--out=*)
			out_dir=${1#*=}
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
			echo "refresh-rune-patches: unknown option: $1" >&2
			usage >&2
			exit 2
			;;
		*)
			break
			;;
	esac
done

if [ "$#" -ne 1 ]; then
	usage >&2
	exit 2
fi
ref=$1

if [ ! -d "$patch_dir" ]; then
	echo "refresh-rune-patches: patch directory not found: $patch_dir" >&2
	exit 1
fi
if [ ! -f "$root/tools/apply-rune-patches.sh" ]; then
	echo "refresh-rune-patches: apply helper not found: tools/apply-rune-patches.sh" >&2
	exit 1
fi
if ! command -v git >/dev/null 2>&1; then
	echo "refresh-rune-patches: git is required" >&2
	exit 1
fi

if [ "$mode" = "lockfile" ]; then
	if [ "${GITHUB_ACTIONS:-}" != "true" ]; then
		echo "refresh-rune-patches: --ci-regenerate-lockfile runs Cargo and is CI-only; refusing outside GitHub Actions" >&2
		exit 1
	fi
	if ! command -v cargo >/dev/null 2>&1; then
		echo "refresh-rune-patches: cargo is required in CI lockfile mode" >&2
		exit 1
	fi
	if [ -z "$out_dir" ]; then
		out_dir="$root/ci-artifacts"
	fi
fi

tmp=$(mktemp -d "${TMPDIR:-/tmp}/rune-refresh.XXXXXX")
cleanup_tmp() {
	if [ "${keep_tmp:-0}" != "1" ]; then
		rm -rf "$tmp"
	fi
}
trap cleanup_tmp EXIT INT TERM

repo="$tmp/serein"
# Blobless partial clone keeps the refresh light while still allowing git am
# to fetch preimage blobs on demand for three-way fallback.
if ! git clone --quiet --filter=blob:none --no-tags "$upstream_repo" "$repo"; then
	echo "refresh-rune-patches: could not clone $upstream_repo" >&2
	exit 1
fi
if ! git -C "$repo" checkout --quiet "$ref"; then
	echo "refresh-rune-patches: could not check out $ref" >&2
	exit 1
fi
base=$(git -C "$repo" rev-parse HEAD)

if [ "$mode" = "lockfile" ]; then
	# Patches 0001..0006 create the shell workspace and packaging; patch 0007
	# is the lockfile we are about to regenerate.
	if ! bash "$root/tools/apply-rune-patches.sh" --through 6 "$repo" "$patch_dir"; then
		echo "refresh-rune-patches: series did not apply onto $base; failing closed" >&2
		exit 1
	fi
	if [ -e "$repo/tools/rune-shell/Cargo.lock" ]; then
		echo "refresh-rune-patches: upstream unexpectedly produced tools/rune-shell/Cargo.lock before regeneration" >&2
		exit 1
	fi

	(
		cd "$repo"
		cargo generate-lockfile --manifest-path tools/rune-shell/Cargo.toml
		# crates/extensions pins wasmi =2.0.4, whose caret deps otherwise
		# resolve to wasmi_ir/core/collections 2.0.6 (renamed ops break
		# wasmi 2.0.4's dispatch loop). Pin the whole family, as before.
		cargo update --manifest-path tools/rune-shell/Cargo.toml -p wasmi_ir --precise 2.0.4
		cargo update --manifest-path tools/rune-shell/Cargo.toml -p wasmi_core --precise 2.0.4
		cargo update --manifest-path tools/rune-shell/Cargo.toml -p wasmi_collections --precise 2.0.4
		cargo update --manifest-path tools/rune-shell/Cargo.toml -p wasmi --precise 2.0.4
	)
	if [ ! -f "$repo/tools/rune-shell/Cargo.lock" ]; then
		echo "refresh-rune-patches: Cargo did not generate tools/rune-shell/Cargo.lock" >&2
		exit 1
	fi

	git -C "$repo" add tools/rune-shell/Cargo.lock
	git -C "$repo" \
		-c user.name="Serein Rune patchgen" \
		-c user.email="rune@localhost" \
		commit --quiet -m "chore(rune-shell): pin standalone workspace lockfile"

	mkdir -p "$out_dir"
	rm -f "$out_dir"/0007-*.patch
	git -C "$repo" format-patch --binary --no-signature --start-number 7 -1 HEAD -o "$out_dir"
	set -- "$out_dir"/0007-*.patch
	if [ "$#" -ne 1 ] || [ ! -f "$1" ]; then
		echo "refresh-rune-patches: failed to produce the regenerated 0007 patch" >&2
		exit 1
	fi
	printf 'regenerated lockfile patch for %s: %s\n' "$base" "$1"
	exit 0
fi

# Local refresh: verify the full current series applies, regenerate 0001..0006,
# and preserve 0007 verbatim. No Cargo is invoked in this mode.
if ! RUNE_KEEP_AM=1 bash "$root/tools/apply-rune-patches.sh" "$repo" "$patch_dir"; then
	keep_tmp=1
	echo "refresh-rune-patches: series did not apply cleanly onto $base; patches/rune untouched" >&2
	echo "refresh-rune-patches: retained worktree for conflict resolution: $repo" >&2
	echo "refresh-rune-patches: resolve rejects, run git am --continue, or inspect and re-run" >&2
	exit 1
fi

commit_count=$(git -C "$repo" rev-list --count "$base..HEAD")
if [ "$commit_count" -ne 7 ]; then
	echo "refresh-rune-patches: expected 7 commits in the series, found $commit_count" >&2
	exit 1
fi

out="$tmp/out"
mkdir -p "$out"
git -C "$repo" format-patch --binary --no-signature --start-number 1 -o "$out" "$base..HEAD~1"

set -- "$patch_dir"/0007-*.patch
if [ "$#" -ne 1 ] || [ ! -f "$1" ]; then
	echo "refresh-rune-patches: expected exactly one existing 0007 patch in $patch_dir" >&2
	exit 1
fi
lock_patch=$1
cp "$lock_patch" "$out/$(basename "$lock_patch")"

set -- "$out"/[0-9][0-9][0-9][0-9]-*.patch
if [ "$#" -ne 7 ]; then
	echo "refresh-rune-patches: expected 7 refreshed patches, found $#" >&2
	exit 1
fi

stage="$root/patches/archive/rune.refresh.$$"
old="$root/patches/archive/rune.old.$$"
rm -rf "$stage" "$old"
mkdir -p "$stage"
cp "$out"/*.patch "$stage"/
cp "$patch_dir/README.md" "$stage/README.md"
printf '%s\n' "$base" > "$stage/BASE"

mv "$patch_dir" "$old"
mv "$stage" "$patch_dir"
rm -rf "$old"
printf 'refreshed patches/archive/rune against %s; 0007 preserved verbatim\n' "$base"
printf 'next: the overlay workflow is canonical; this archival refresh is not used by CI\n'
