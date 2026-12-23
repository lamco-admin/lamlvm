#!/usr/bin/env python3
"""compare.py ORACLE.tsv IMAGE... : per image, run audit_lvm and classify each LV."""
import os,subprocess,sys,collections
BIN=os.environ['LAMLVM_AUDIT_BIN']
def load_oracle(p):
    o={}; ver=''
    for l in open(p):
        l=l.rstrip('\n')
        if l.startswith('# LVM') or l.startswith('#  LVM'): ver=l[2:].strip()
        f=l.split('\t')
        if f[0]=='LV': o[f[1]]=dict(size=int(f[2]),sha=f[3],seg=f[4],attr=f[5],active=True)
        elif f[0]=='INACTIVE': o[f[1]]=dict(active=False,seg=f[3],attr=f[4])
    return ver,o
def run(img):
    r=subprocess.run(['timeout','20',BIN,img],capture_output=True,text=True)
    rows={}; pv=None; err=None
    for l in r.stdout.splitlines():
        f=l.split('\t')
        if f[0]=='PV': pv=f[1:]
        elif f[0]=='OPEN-ERR': err=f[1]
        elif f[0]=='LV': rows[f[1]]=dict(status=f[2],size=int(f[3]),sha=f[4],sha_b=f[5],seg=f[6])
    return pv,rows,err,r.returncode,r.stderr.strip()[:200]
def main():
    ver,o=load_oracle(sys.argv[1]); tot=collections.Counter()
    print('ORACLE',sys.argv[1].split('/')[-1],ver)
    for img in sys.argv[2:]:
        pv,rows,err,rc,se=run(img); nm=img.split('/')[-1]
        if err or rc!=0:
            print(f'  {nm}: OPEN-ERR {err} rc={rc} {se}'); tot['open-err']+=1; continue
        print(f'  {nm}: vg={pv[0]} pv={pv[1]} extent={pv[3]} lvs={len(rows)}')
        for name,r in sorted(rows.items()):
            x=o.get(name)
            if x is None: c='NOT-IN-ORACLE'; tot[c]+=1; print(f'    {name:30s} {r["seg"]:22s} {c} {r["status"]}'); continue
            if not x['active']: c='LINUX-INACTIVE:'+r['status'][:60]
            elif r['status']=='ok':
                c='ARTIFACT-kernel-rewrites-metadata-subvolume' if (any(k in name for k in ('_rmeta_','_tmeta','_cmeta','_cdata','_cvol','_imeta','_mlog')) and r['sha']!=x['sha'] and r['sha']==r['sha_b'] and r['size']==x['size']) else 'EXACT' if (r['sha']==x['sha']==r['sha_b'] and r['size']==x['size']) else f'MISMATCH size {r["size"]}/{x["size"]} sha {r["sha"][:8]}/{x["sha"][:8]}/{r["sha_b"][:8]}'
            elif r['status'].startswith('refused'): c='REFUSED '+r['status'][8:]
            else: c='ERR '+r['status']
            tot[c.split(' ')[0].split(':')[0]]+=1
            print(f'    {name:30s} {x["seg"]:12s} {r["seg"]:22s} {c}')
        for name in o:
            if name not in rows and o[name]['active']: print(f'    {name:30s} MISSING-FROM-LAMLVM (linux: {o[name]["seg"]})'); tot['MISSING']+=1
    print('  TOTAL',dict(tot))
main()
