#!/usr/bin/env bash
# Exercise login failures without connecting to a tablet or touching SSH keys.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/.ssh"
touch "$work/.ssh/id_example.pub"
cat >"$work/ssh" <<'EOF'
#!/bin/sh
case " $* " in *" -O exit "*) exit 0;; esac
if [ "$FAILURE" = mismatch ]; then
    printf '%s\n' "$@" >"$HOME/options"
    echo 'Host key verification failed.' >&2
elif [ "$FAILURE" = key ]; then
    echo 'root@tablet: Permission denied (publickey,password).' >&2
else
    echo 'ssh: connect to host tablet port 22: No route to host' >&2
fi
exit 255
EOF
cat >"$work/ssh-copy-id" <<'EOF'
#!/bin/sh
touch "$HOME/copy-attempted"
echo 'copy failed visibly' >&2
exit 1
EOF
chmod +x "$work/ssh" "$work/ssh-copy-id"
for script in scripts/install.sh scripts/rm2-doctor.sh; do
    if HOME="$work" PATH="$work:$PATH" RM_HOST=tablet FAILURE=network bash "$script" >"$work/log" 2>&1; then exit 1; fi
    grep -q 'No route to host' "$work/log" || { cat "$work/log"; exit 1; }
    test ! -e "$work/copy-attempted"
    if grep -q 'ssh-keygen -R' "$work/log"; then exit 1; fi
    if HOME="$work" PATH="$work:$PATH" RM_HOST=tablet RM_VERIFY_USB_KEY=1 FAILURE=mismatch bash "$script" >"$work/log" 2>&1; then exit 1; fi
    grep -q 'Host key verification failed' "$work/log"
    grep -Fxq 'HostKeyAlias=10.11.99.1' "$work/options"
    grep -Fxq 'StrictHostKeyChecking=yes' "$work/options"
    grep -Fxq 'UpdateHostKeys=no' "$work/options"
    grep -Fxq 'root@tablet' "$work/options"
    test ! -e "$work/copy-attempted"
done
if HOME="$work" PATH="$work:$PATH" RM_HOST=tablet FAILURE=key bash scripts/install.sh >"$work/log" 2>&1; then exit 1; fi
grep -q 'LEAVE TO STOCK UI' "$work/log"
grep -q 'copy failed visibly' "$work/log"
test -f "$work/copy-attempted"
echo "Login diagnostics passed"
