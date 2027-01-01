#!/bin/bash
# An owner-triggered, one-boot firmware trial. Do not change the normal boot until confirmed.
set -euo pipefail
umask 077
fail() { echo "$1" >&2; exit 1; }
[[ $EUID == 0 && $# == 1 ]]
cd /var/lib/rosplus-updater
exec 9>lock
flock -n 9 || fail 'Updater busy'
[[ ! -e pending ]] || fail 'Confirm the system update first'
[[ $(uname -r) == *-rsp060 ]] || fail 'Install the 0.6.0 kernel first'
cd /boot/firmware
mountpoint -q .
ready() { grep -qw memory /sys/fs/cgroup/cgroup.controllers; }
owned() { grep -qx '# ROSPlus memory trial 061' tryboot.txt; }
case "$1" in
memory-trial)
    ! ready || fail 'Memory controller already active'
    [[ ! -e tryboot.txt && ! -e rsp-memory.txt ]] || fail 'Another trial exists'
    [[ -s cmdline.txt && -s config.txt && $(awk 'END{print NR}' cmdline.txt) == 1 ]]
    if grep -Eq '^[[:space:]]*cmdline=' config.txt; then fail 'Custom cmdline detected'; fi
    if systemctl is-active -q docker; then
        running=$(docker ps -q)
        [[ -z $running ]] || fail 'Stop all containers first'
    fi
    printf '%s cgroup_enable=memory\n' "$(cat cmdline.txt)" >rsp-memory.txt
    { cat config.txt; printf '\n[all]\n# ROSPlus memory trial 061\ncmdline=rsp-memory.txt\n'; } >rsp-limit.tmp
    mv rsp-limit.tmp tryboot.txt
    sync
    systemctl reboot --reboot-argument='0 tryboot'
    ;;
memory-confirm)
    owned
    ready || fail 'Memory controller inactive'
    grep -qw 'cgroup_enable=memory' /proc/cmdline
    systemctl is-active --quiet ssh
    printf '%s cgroup_enable=memory\n' "$(cat cmdline.txt)" | cmp - rsp-memory.txt
    cp cmdline.txt rsp-before-memory.txt
    cp rsp-memory.txt rsp-limit.tmp
    sync
    mv rsp-limit.tmp cmdline.txt
    sync
    rm tryboot.txt rsp-memory.txt
    echo 'Memory controller confirmed'
    ;;
memory-cancel)
    owned
    rm -f tryboot.txt rsp-memory.txt
    echo 'Trial cleared. Reboot to restore the previous command line.'
    ;;
*) exit 2;;
esac
