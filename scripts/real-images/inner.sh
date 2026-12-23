#!/bin/bash
# inner.sh TAG scenario... : run as root with LAMLVM_REAL_WORK set. TAG names
# the run (host, or a distribution) and prefixes every file it writes.
export PATH=$PATH:/usr/sbin:/sbin
TAG=$1; shift
. "$(dirname "$0")/lib.sh"; . "$(dirname "$0")/scen.sh"
for s in "$@"; do echo "== $TAG $s"; sc_$s; done
echo "== done $TAG; loops left in this script: ${LOOPS[*]}"
