#!/bin/sh
# Apply the Rune file overlay to a Serein checkout.
#
# Usage: apply-rune-overlay.sh [--allow-drift] [--allow-dirty] [--diff FILE]
#                              <serein-checkout> <overlay-dir>
#
# The overlay dir mirrors destination paths: <overlay-dir>/<dest> is copied to
# <checkout>/<dest>. manifest.tsv rows are "<dest>\t<base-sha256|-" where the
# base is the sha256 of the file at the overlay's upstream baseline ("-" for
# new files). Before overwriting an existing destination, its current sha256
# must equal the recorded base; otherwise the overlay fails closed so upstream
# drift is explicit instead of silently clobbering Rune-owned files.
#
# Exit codes: 0 applied, 1 drift/missing/usage error.
set -eu

usage() {
	cat <<'EOF'
usage: apply-rune-overlay.sh [--allow-drift] [--allow-dirty] [--diff FILE] <checkout> <overlay-dir>
EOF
}

allow_drift=0
allow_dirty=0
diff_out=
while [ "$#" -gt 0 ]; do
	case "$1" in
		--allow-drift) allow_drift=1; shift ;;
		--allow-dirty) allow_dirty=1; shift ;;
		--diff)
			[ "$#" -ge 2 ] || { usage; exit 2; }
			diff_out=$2
			shift 2
			;;
		--) shift; break ;;
		-*) echo "apply-rune-overlay: unknown option $1" >&2; usage; exit 2 ;;
		*) break ;;
	esac
done

if [ "$#" -ne 2 ]; then
	usage
	exit 2
fi
target=$1
overlay=$2

[ -d "$target" ] || { echo "apply-rune-overlay: no such checkout: $target" >&2; exit 1; }
target=$(CDPATH= cd -- "$target" && pwd)
overlay=$(CDPATH= cd -- "$overlay" && pwd)
manifest=$overlay/manifest.tsv
[ -f "$manifest" ] || { echo "apply-rune-overlay: missing manifest: $manifest" >&2; exit 1; }

if ! git -C "$target" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
	echo "apply-rune-overlay: not a git worktree: $target" >&2
	exit 1
fi
if [ -n "$(git -C "$target" status --porcelain --untracked-files=no)" ] && [ "$allow_dirty" != 1 ]; then
	echo "apply-rune-overlay: checkout has tracked changes; clean it or pass --allow-dirty" >&2
	exit 1
fi

base_revision=$(awk '!/^#/ {next} /^# base: / {sub(/^# base: /, ""); print; exit}' "$manifest")
[ -n "$base_revision" ] || base_revision=unknown

applied=0
while IFS="$(printf '\t')" read -r dest base || [ -n "${dest:-}" ]; do
	case "${dest:-}" in
		''|\#*) continue ;;
	esac
	src=$overlay/$dest
	dst=$target/$dest
	[ -f "$src" ] || { echo "apply-rune-overlay: missing overlay source: $src" >&2; exit 1; }
	if [ -e "$dst" ]; then
		if [ "$base" != "-" ]; then
			current=$(sha256sum "$dst" | awk '{print $1}')
			if [ "$current" != "$base" ]; then
				if [ "$allow_drift" = 1 ]; then
					echo "apply-rune-overlay: warning: upstream drift in $dest (allowed)" >&2
				else
					{
						echo "apply-rune-overlay: upstream drift in $dest"
						echo "  overlay base: $base"
						echo "  upstream now: $current"
						echo "Refresh the overlay entry or pass --allow-drift."
					} >&2
					exit 1
				fi
			fi
		fi
	else
		if [ "$base" != "-" ]; then
			echo "apply-rune-overlay: warning: $dest is new but has a recorded base" >&2
		fi
	fi
	mkdir -p "$(dirname "$dst")"
	cp -f "$src" "$dst"
	applied=$((applied + 1))
done < "$manifest"

if [ -n "$diff_out" ]; then
	git -C "$target" add -A
	git -C "$target" diff --cached --binary > "$diff_out" || true
	git -C "$target" reset -q
fi

echo "apply-rune-overlay: applied $applied file(s) from base $base_revision" >&2