#!/bin/bash
# cmp_all.sh TAG [labels...] : compare every oracle with its images
TAG=$1; shift
S=$(dirname "$(readlink -f "$0")")
cd "${LAMLVM_REAL_WORK:?set LAMLVM_REAL_WORK}"
declare -A M=( [lin]="lin" [e1]="e1" [e4]="e4" [e16]="e16" [m2]="m2" [bl]="bl" [al]="al" [nomda]="nomdaA nomdaB" [stripe]="stA stB"
 [raid]="rd1 rd2 rd3 rd4 rd5" [pve]="pve" [fedthin]="fed" [snap]="snap" [mergepending]="mergepending" [mergedone]="mergedone"
 [cache]="cA cB" [misc]="integA integ integ2" [many]="many" [names]="names" [longvg]="longvg" [wrap]="wrap" [pvmove_before]="mvA_before mvB_before" [pvmove_inflight]="mvA_inflight mvB_inflight"
 [miss_before]="msA_before msB_before" [miss_after]="msA_after" [sysid]="sys" [torn_final]="torn" [torn_first]="torn_first" [torn_second]="torn_second" [wbcache]="wbA wbB" [zero]="zero" [export]="export" )
for l in "${@:-${!M[@]}}"; do
  [ -f out/${TAG}_$l.oracle.tsv ] || continue
  imgs=(); for i in ${M[$l]}; do [ -f img/${TAG}_$i.img ] && imgs+=(img/${TAG}_$i.img); done
  python3 "$S/compare.py" out/${TAG}_$l.oracle.tsv "${imgs[@]}"
done
