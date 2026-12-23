#!/bin/bash
# crun.sh TAG IMAGE scenario... : run scenarios in a privileged container, so
# the image's own lvm2 makes the PVs. Needs root through sudo and podman.
S=$(dirname "$(readlink -f "$0")")
W=${LAMLVM_REAL_WORK:?set LAMLVM_REAL_WORK to a directory on disk, not RAM}
TAG=$1; IM=$2; shift 2
case "$IM" in
 *fedora*|*rocky*|*alma*|*centos*|*oracle*) PKG='dnf -y -q install lvm2 util-linux python3 procps-ng psmisc >/dev/null 2>&1';;
 *debian*|*ubuntu*) PKG='export DEBIAN_FRONTEND=noninteractive; apt-get update -qq >/dev/null 2>&1; apt-get install -y -qq lvm2 util-linux python3 procps psmisc >/dev/null 2>&1';;
 *suse*) PKG='zypper -n -q in lvm2 util-linux python3 procps psmisc >/dev/null 2>&1';;
 *arch*) PKG='pacman -Sy --noconfirm lvm2 util-linux python procps-ng psmisc >/dev/null 2>&1';;
 *) echo "no package recipe for $IM" >&2; exit 1;;
esac
# The container needs the host's /dev so loop devices and device-mapper nodes
# are the ones the kernel made.
sudo podman run --rm --privileged --network host -v /dev:/dev -v "$W:$W" -v "$S:$S:ro" \
  -e LAMLVM_REAL_WORK="$W" "$IM" \
  bash -c "$PKG; export PATH=\$PATH:/usr/sbin:/sbin; lvm version | head -1; bash $S/inner.sh $TAG $*" 2>&1 |
  grep -Ev 'WARNING|created|successfully|changed|Wiping|^ +Logical|Rounding|Using|already|Warning'
sudo chown -R "$(id -u):$(id -g)" "$W/img" "$W/out" "$W/cfg" 2>/dev/null
echo "--- loop devices still attached (expect only ones that existed before):"; sudo losetup -a
