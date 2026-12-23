#!/bin/bash
# Sourced by inner.sh. Runs on the host or in a privileged container with
# $LAMLVM_REAL_WORK mounted at the same path.
W=${LAMLVM_REAL_WORK:?set LAMLVM_REAL_WORK to a directory on disk, not RAM}
S=$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")
IMG=$W/img
OUT=$W/out
mkdir -p "$IMG" "$OUT" "$W/cfg"
LOOPS=()

mk() { # name size
  local f=$IMG/${TAG}_$1.img
  rm -f "$f"; truncate -s "$2" "$f"
  LOOP=$(losetup -f --show "$f"); LOOPS+=("$LOOP")
}
cfg() { # loops that lvm may see
  local f="" l
  for l in "$@"; do f="$f\"a|^$l\$|\", "; done
  local d=$W/cfg/$TAG.$$
  mkdir -p "$d"
  cat > "$d/lvm.conf" <<EOF
devices { filter = [ $f "r|.*|" ]
  use_devicesfile = 0
  obtain_device_list_from_udev = 0
  external_device_info_source = "none"
  md_component_detection = 0
  multipath_component_detection = 0 }
activation { udev_sync = 0
  udev_rules = 0
  verify_udev_operations = 0
  monitoring = 0
  retry_deactivation = 1 }
global { use_lvmpolld = 0
  notify_dbus = 0
  system_id_source = "none"
  thin_check_executable = ""
  cache_check_executable = ""
  cache_repair_executable = "" }
backup { backup = 0
  archive = 0 }
EOF
  export LVM_SYSTEM_DIR=$d
}
fill_vg() { # vg : random data into every active visible LV that is a block device
  local n p t
  lvs --noheadings -o lv_name,lv_dm_path,segtype,lv_attr "$1" 2>/dev/null | while read -r n p t a; do
    case "$t" in *pool*|*vdo-pool*) continue;; esac
    [ "${a:4:1}" = a ] || continue
    dd if=/dev/urandom of="$p" bs=1M conv=fsync status=none 2>/dev/null
  done
}
waitsync() { # vg
  local i p
  for i in $(seq 1 90); do
    p=$(lvs -a --noheadings -o sync_percent "$1" 2>/dev/null | tr -d ' ' | grep -Ev '^$|^100.00$' | head -1)
    [ -z "$p" ] && return 0
    sleep 1
  done
  echo "WAITSYNC-TIMEOUT $1 $p" >&2
}
oracle() { # vg label
  local vg=$1 out=$OUT/${TAG}_$2
  { echo "# $(lvm version | head -1 | tr -s ' ')"; echo "# VG $vg"; } > "$out.oracle.tsv"
  lvs -a --noheadings --separator '|' --units b --nosuffix -o lv_name,lv_dm_path,lv_attr,segtype,lv_size "$vg" 2>/dev/null |
  while IFS='|' read -r n p a t s; do
    n=$(echo "$n" | tr -d ' []'); p=$(echo "$p" | tr -d ' '); a=$(echo "$a" | tr -d ' '); t=$(echo "$t" | tr -d ' ')
    if [ "${a:4:1}" = a ] && [ -b "$(readlink -f "$p")" ]; then
      sz=$(blockdev --getsize64 "$p"); h=$(sha256sum < "$p" | cut -d' ' -f1)
      printf 'LV\t%s\t%s\t%s\t%s\t%s\n' "$n" "$sz" "$h" "$t" "$a" >> "$out.oracle.tsv"
    else
      printf 'INACTIVE\t%s\t%s\t%s\t%s\n' "$n" "$(echo $s)" "$t" "$a" >> "$out.oracle.tsv"
    fi
  done
  lvs -a --reportformat json --units b -o +segtype,seg_pe_ranges,lv_uuid,lv_layout,lv_role,lv_tags "$vg" > "$out.lvs.json" 2>&1
  pvs --reportformat json --units b -o +pv_uuid,pe_start,pv_mda_count,pv_mda_size,pv_ba_start,pv_ba_size,dev_size,pv_mda_free 2>&1 > "$out.pvs.json" 2>&1
  vgs --reportformat json --units b -o +vg_uuid,vg_seqno,vg_systemid,vg_lock_type,vg_tags,vg_extent_size,vg_missing_pv_count "$vg" > "$out.vgs.json" 2>&1
}
deact() { # vgs...
  local v i
  for v in "$@"; do
    for i in 1 2 3 4 5; do vgchange -an "$v" >/dev/null 2>&1 && break; sleep 1; done
    dmsetup ls 2>/dev/null | grep "^${v//-/--}-" >&2 && echo "STILL-ACTIVE $v" >&2
  done
}
release() {
  local l
  for l in "${LOOPS[@]}"; do losetup -d "$l"; done
  LOOPS=()
}
dumpmeta() { # label : the text of the VG metadata as lvm itself reports it
  vgcfgbackup -f "$OUT/${TAG}_$1.vgcfg" "${@:2}" >/dev/null 2>&1
}
