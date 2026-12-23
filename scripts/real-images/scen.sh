#!/bin/bash
# Scenarios. Each makes images ${TAG}_<name>*.img, fills LVs with random data,
# records the kernel's view (oracle) while active, then deactivates and detaches.

sc_lin() {
  mk lin 600M; local P=$LOOP; cfg $P
  pvcreate -q $P; vgcreate -q lamlin $P
  lvcreate -q -y -n root -L 96M lamlin; lvcreate -q -y -n swap -L 16M lamlin; lvcreate -q -y -n home -l 5 lamlin
  lvcreate -q -y -n f1 -L 8M lamlin; lvcreate -q -y -n f2 -L 8M lamlin; lvcreate -q -y -n f3 -L 8M lamlin
  lvextend -q -L +8M lamlin/f1; lvextend -q -L +8M lamlin/f2
  lvcreate -q -y -n tagged -L 4M --addtag web --addtag a.b-c_d+e lamlin
  vgchange -q --addtag vgtag1 --addtag vgtag2 lamlin
  fill_vg lamlin; oracle lamlin lin; dumpmeta lin lamlin; deact lamlin; release
}
sc_ext() {
  # extent sizes and PV geometry, one VG per image
  local i=0 spec
  for spec in "e1|-s 1M|--dataalignment 1m" "e4|-s 4M|" "e16|-s 16M|--dataalignment 5m --metadatasize 3m" \
              "m2|-s 4M|--pvmetadatacopies 2 --metadatasize 256k" "bl|-s 4M|--bootloaderareasize 1m" "al|-s 2M|--dataalignment 3m"; do
    IFS='|' read -r n vgopt pvopt <<< "$spec"
    mk $n 300M; local P=$LOOP; cfg $P
    pvcreate -q -y $pvopt $P; vgcreate -q $vgopt lam$n $P
    lvcreate -q -y -n a -L 20M lam$n; lvcreate -q -y -n b -L 12M lam$n; lvcreate -q -y -n c -l 3 lam$n
    lvextend -q -L +10M lam$n/a
    fill_vg lam$n; oracle lam$n $n; dumpmeta $n lam$n; deact lam$n; release
  done
}
sc_nomda() {
  mk nomdaA 200M; local A=$LOOP; mk nomdaB 200M; local B=$LOOP; cfg $A $B
  pvcreate -q -y --pvmetadatacopies 0 $A; pvcreate -q -y $B; vgcreate -q lamnm $A $B
  lvcreate -q -y -n onA -L 24M lamnm $A; lvcreate -q -y -n onB -L 24M lamnm $B
  fill_vg lamnm; oracle lamnm nomda; deact lamnm; release
}
sc_stripe() {
  mk stA 200M; local A=$LOOP; mk stB 200M; local B=$LOOP; cfg $A $B
  pvcreate -q -y $A $B; vgcreate -q lamst $A $B
  lvcreate -q -y -n str64 -i2 -I64k -L 64M lamst
  lvcreate -q -y -n str16 -i2 -I16k -L 32M lamst
  lvcreate -q -y -n onA -L 32M lamst $A; lvcreate -q -y -n onB -L 32M lamst $B
  lvcreate -q -y -n span -L 130M lamst
  fill_vg lamst; oracle lamst stripe; dumpmeta stripe lamst; deact lamst; release
}
sc_raid() {
  local L=() i
  for i in 1 2 3 4 5; do mk rd$i 160M; L+=($LOOP); done; cfg "${L[@]}"
  pvcreate -q -y "${L[@]}"; vgcreate -q lamrd "${L[@]}"
  lvcreate -q -y --type mirror -m1 -L 16M -n mir lamrd
  lvcreate -q -y --type raid1 -m1 -L 16M -n r1 lamrd
  lvcreate -q -y --type raid1 -m2 -L 16M -n r1m2 lamrd
  lvcreate -q -y --type raid0 -i2 -L 16M -n r0 lamrd
  lvcreate -q -y --type raid10 -i2 -m1 -L 16M -n r10 lamrd
  lvcreate -q -y --type raid4 -i2 -L 16M -n r4 lamrd
  lvcreate -q -y --type raid5 -i2 -L 16M -n r5 lamrd
  lvcreate -q -y --type raid6 -i3 -L 15M -n r6 lamrd
  waitsync lamrd; fill_vg lamrd; waitsync lamrd
  oracle lamrd raid; dumpmeta raid lamrd; deact lamrd; release
}
sc_thin() {
  mk pve 400M; local P=$LOOP; cfg $P
  pvcreate -q -y $P; vgcreate -q pve $P
  lvcreate -q -y -n swap -L 16M pve; lvcreate -q -y -n root -L 48M pve
  lvcreate -q -y -T -L 96M pve/data
  lvcreate -q -y -V 40M -T pve/data -n vm-100-disk-0
  lvcreate -q -y -s -n snap1 pve/vm-100-disk-0
  fill_vg pve; lvchange -q -K -ay pve/snap1 2>/dev/null; oracle pve pve; dumpmeta pve pve; deact pve; release
  mk fed 400M; P=$LOOP; cfg $P
  pvcreate -q -y $P; vgcreate -q fedora $P
  lvcreate -q -y -n swap -L 16M fedora
  lvcreate -q -y -T -L 100M fedora/pool00
  lvcreate -q -y -V 64M -T fedora/pool00 -n root
  lvcreate -q -y -V 64M -T fedora/pool00 -n home
  fill_vg fedora; oracle fedora fedthin; dumpmeta fedthin fedora; deact fedora; release
}
sc_snap() {
  mk snap 300M; local P=$LOOP; cfg $P
  pvcreate -q -y $P; vgcreate -q lamsn $P
  lvcreate -q -y -n orig -L 32M lamsn; fill_vg lamsn
  lvcreate -q -y -s -n snap -L 16M lamsn/orig
  dd if=/dev/urandom of=/dev/lamsn/orig bs=1M count=6 conv=fsync status=none
  oracle lamsn snap; dumpmeta snap lamsn; deact lamsn; release
  # a merge that can't run because the origin is open
  mk merge 300M; P=$LOOP; cfg $P
  pvcreate -q -y $P; vgcreate -q lammg $P
  lvcreate -q -y -n o2 -L 32M lammg; fill_vg lammg
  lvcreate -q -y -s -n s2 -L 16M lammg/o2
  dd if=/dev/urandom of=/dev/lammg/o2 bs=1M count=6 conv=fsync status=none
  exec 9<>/dev/lammg/o2
  lvconvert -q -y --merge lammg/s2 2>&1 | tail -2
  sync; oracle lammg mergepending; dumpmeta mergepending lammg
  cp --sparse=always "$IMG/${TAG}_merge.img" "$IMG/${TAG}_mergepending.img"
  exec 9<&-
  deact lammg
  vgchange -q -ay lammg >/dev/null 2>&1; oracle lammg mergedone
  cp --sparse=always "$IMG/${TAG}_merge.img" "$IMG/${TAG}_mergedone.img"
  deact lammg; release
  rm -f "$IMG/${TAG}_merge.img"
}
sc_cache() {
  mk cA 300M; local A=$LOOP; mk cB 100M; local B=$LOOP; cfg $A $B
  pvcreate -q -y $A $B; vgcreate -q lamca $A $B
  lvcreate -q -y -n wt -L 32M lamca $A
  lvcreate -q -y -n wb -L 32M lamca $A
  lvcreate -q -y --type cache-pool -L 16M -n cp1 lamca $B
  lvcreate -q -y --type cache-pool -L 16M -n cp2 lamca $B
  lvconvert -q -y --type cache --cachepool lamca/cp1 --cachemode writethrough lamca/wt
  lvconvert -q -y --type cache --cachepool lamca/cp2 --cachemode writeback lamca/wb
  lvcreate -q -y -n wcorig -L 32M lamca $A
  lvcreate -q -y -n wcvol -L 16M lamca $B
  lvchange -q -an lamca/wcvol lamca/wcorig; lvconvert -q -y --type writecache --cachevol lamca/wcvol lamca/wcorig 2>&1 | tail -1; lvchange -q -ay lamca/wcorig
  fill_vg lamca; oracle lamca cache; dumpmeta cache lamca; deact lamca; release
}
sc_misc() {
  # RAID1 with integrity, best effort: the tools or the kernel module may be absent
  mk integA 600M; local A=$LOOP; mk integ 160M; local B=$LOOP; mk integ2 160M; local C=$LOOP; cfg $A $B $C
  pvcreate -q -y $A $B $C; vgcreate -q lammi $A $B $C
  lvcreate -q -y --type raid1 -m1 --raidintegrity y -L 16M -n ri lammi $B $C 2>&1 | tail -1
  lvcreate -q -y -n plain -L 16M lammi $A
  fill_vg lammi; oracle lammi misc; dumpmeta misc lammi; deact lammi; release
}
sc_many() {
  mk many 1200M; local P=$LOOP; cfg $P
  pvcreate -q -y --metadatasize 4m $P; vgcreate -q -s 1M lammany $P
  local i; for i in $(seq 1 450); do lvcreate -q -y -n lv$i -L 1M lammany; done
  fill_vg lammany; oracle lammany many; deact lammany; release
}
sc_names() {
  local vg lvn i
  vg=$(printf 'v%.0s' $(seq 1 100)); lvn=$(printf 'l%.0s' $(seq 1 20))
  mk names 200M; local P=$LOOP; cfg $P
  pvcreate -q -y $P; vgcreate -q $vg $P
  lvcreate -q -y -n $lvn -L 8M $vg
  lvcreate -q -y -n short -L 8M $vg
  for i in $(seq 1 30); do lvchange -q --addtag tag$i/x=y:z#w $vg/short; done
  vgchange -q --addtag 'vgtag.A_b-c+d=e:f/g' $vg
  fill_vg $vg; oracle $vg names; deact $vg; release
  vg=$(printf 'w%.0s' $(seq 1 120)); lvn=x
  mk longvg 100M; P=$LOOP; cfg $P
  pvcreate -q -y $P; vgcreate -q $vg $P
  lvcreate -q -y -an --zero n -n $lvn -L 8M $vg
  lvcreate -q -y -an --zero n -n y -L 4M $vg
  oracle $vg longvg; release
}
sc_wrap() {
  mk wrap 100M; local P=$LOOP; cfg $P
  pvcreate -q -y --metadatasize 64k $P; vgcreate -q -s 1M lamwr $P
  local i; for i in $(seq 1 30); do lvcreate -q -y -n lv$i -L 2M lamwr; done
  fill_vg lamwr; oracle lamwr wrap; deact lamwr; echo "dm after deact: $(dmsetup ls | grep -c lamwr)" >&2
  for i in $(seq 1 400); do
    lvchange -q --addtag t$i lamwr/lv1 2>/dev/null; lvchange -q --deltag t$i lamwr/lv1 2>/dev/null
    python3 $S/mdainfo.py "$IMG/${TAG}_wrap.img" | grep -q 'wrapped=True' && break
  done
  echo "wrap churn rounds: $i" >&2; deact lamwr
  python3 $S/mdainfo.py "$IMG/${TAG}_wrap.img" >&2
  release
}
sc_pvmove() {
  mk mvA 200M; local A=$LOOP; mk mvB 200M; local B=$LOOP; cfg $A $B
  pvcreate -q -y $A $B; vgcreate -q lammv $A $B
  lvcreate -q -y -n mv -L 100M lammv $A; lvcreate -q -y -n other -L 8M lammv $A
  fill_vg lammv; oracle lammv pvmove_before
  cp --sparse=always "$IMG/${TAG}_mvA.img" "$IMG/${TAG}_mvA_before.img"; cp --sparse=always "$IMG/${TAG}_mvB.img" "$IMG/${TAG}_mvB_before.img"
  pvmove -q -b $A $B >/dev/null 2>&1; sleep 0.05
  pkill -9 -f "pvmove -q -b $A" 2>/dev/null
  sleep 1
  oracle lammv pvmove_inflight; dumpmeta pvmove_inflight lammv
  cp --sparse=always "$IMG/${TAG}_mvA.img" "$IMG/${TAG}_mvA_inflight.img"
  cp --sparse=always "$IMG/${TAG}_mvB.img" "$IMG/${TAG}_mvB_inflight.img"
  pvmove --abort >/dev/null 2>&1
  deact lammv; release
}
sc_miss() {
  mk msA 200M; local A=$LOOP; mk msB 200M; local B=$LOOP; cfg $A $B
  pvcreate -q -y $A $B; vgcreate -q lamms $A $B
  lvcreate -q -y -n la -L 24M lamms $A; lvcreate -q -y -n lb -L 24M lamms $B
  lvcreate -q -y --type raid1 -m1 -L 16M -n rr lamms
  waitsync lamms; fill_vg lamms; oracle lamms miss_before; deact lamms
  cp --sparse=always "$IMG/${TAG}_msA.img" "$IMG/${TAG}_msA_before.img"; cp --sparse=always "$IMG/${TAG}_msB.img" "$IMG/${TAG}_msB_before.img"
  losetup -d $B; LOOPS=($A); cfg $A
  lvchange -q -ay --activationmode partial lamms/la 2>&1 | tail -1
  vgreduce -q --removemissing --force lamms 2>&1 | tail -2
  oracle lamms miss_after; dumpmeta miss_after lamms; deact lamms; release; cp --sparse=always "$IMG/${TAG}_msA.img" "$IMG/${TAG}_msA_after.img"
}
sc_sysid() {
  mk sys 200M; local P=$LOOP; cfg $P
  pvcreate -q -y $P; vgcreate -q lamsys $P
  lvcreate -q -y -n a -L 8M lamsys
  vgchange -q --systemid hostA lamsys 2>&1 | tail -1
  fill_vg lamsys; oracle lamsys sysid; dumpmeta sysid lamsys; deact lamsys; release
}

sc_wbcache() {
  mk wbA 200M; local A=$LOOP; mk wbB 100M; local B=$LOOP; cfg $A $B
  pvcreate -q -y $A $B; vgcreate -q lamwb $A $B
  lvcreate -q -y -n wbo -L 64M lamwb $A
  lvcreate -q -y --type cache-pool -L 24M -n wcp lamwb $B
  dd if=/dev/urandom of=/dev/lamwb/wbo bs=1M conv=fsync status=none
  lvconvert -q -y --type cache --cachepool lamwb/wcp --cachemode writeback --cachepolicy smq lamwb/wbo
  local pass k
  for pass in $(seq 1 40); do for k in 3 7 11 19 23 29 31 37 41 43 47 53; do
    head -c 65536 /dev/urandom | dd of=/dev/lamwb/wbo bs=64k count=1 seek=$k oflag=direct conv=notrunc status=none 2>/dev/null; done; done
  sleep 2; echo "dmstatus: $(dmsetup status lamwb-wbo)" >&2
  oracle lamwb wbcache; deact lamwb; release
}
sc_torn() {
  mk torn 300M; local P=$LOOP; cfg $P
  pvcreate -q -y --pvmetadatacopies 2 --metadatasize 256k $P; vgcreate -q lamtn $P
  lvcreate -q -y -n one -L 16M lamtn; lvcreate -q -y -n two -L 8M lamtn
  fill_vg lamtn; deact lamtn
  cp --sparse=always "$IMG/${TAG}_torn.img" "$IMG/${TAG}_torn_stage1.img"
  vgchange -q -ay lamtn >/dev/null 2>&1
  lvextend -q -L +8M lamtn/one; lvcreate -q -y -n three -L 8M lamtn
  fill_vg lamtn; oracle lamtn torn_final; deact lamtn; release
  local w
  for w in first second; do
    python3 $S/tear.py "$IMG/${TAG}_torn.img" "$IMG/${TAG}_torn_stage1.img" "$IMG/${TAG}_torn_$w.img" $w >&2
    cp --sparse=always "$IMG/${TAG}_torn_$w.img" "$IMG/${TAG}_torn_${w}_lin.img"
    LOOP=$(losetup -f --show "$IMG/${TAG}_torn_${w}_lin.img"); LOOPS+=("$LOOP"); cfg $LOOP
    echo "-- linux on torn_$w:" >&2; vgs --noheadings -o vg_name,vg_seqno lamtn 2>&1 | tail -3 >&2
    vgchange -q -ay lamtn >/dev/null 2>&1; oracle lamtn torn_$w; deact lamtn; release
    rm -f "$IMG/${TAG}_torn_${w}_lin.img"
  done
}
sc_quote() {
  mk quote 100M; local P=$LOOP; cfg $P
  pvcreate -q -y $P; vgcreate -q lamq $P
  lvcreate -q -y -n a -L 8M lamq
  lvcreate -q -y -n b -L 8M --config 'activation { volume_list = ["lamq"] }' lamq
  fill_vg lamq; oracle lamq quote; dumpmeta quote lamq; deact lamq; release
}
sc_zero() {
  mk zero 200M; local P=$LOOP; cfg $P
  pvcreate -q -y $P; vgcreate -q lamzr $P
  lvcreate -q -y -n plain -L 8M lamzr
  lvcreate -q -y --type zero -L 8M -n zz lamzr 2>&1 | tail -1
  lvcreate -q -y --type error -L 8M -n er lamzr 2>&1 | tail -1
  lvcreate -q -y --type striped -i1 -L 8M -n s1 lamzr
  fill_vg lamzr; oracle lamzr zero; dumpmeta zero lamzr; deact lamzr; release
}
sc_export() {
  mk export 200M; local P=$LOOP; cfg $P
  pvcreate -q -y $P; vgcreate -q lamex $P
  lvcreate -q -y -n root -L 16M lamex
  fill_vg lamex; oracle lamex export; deact lamex
  vgexport lamex 2>&1 | tail -1
  vgchange -ay lamex 2>&1 | tail -2 >&2
  release
}
