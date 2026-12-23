import ast,subprocess,sys,re,collections,glob,os
W=os.environ['LAMLVM_REAL_WORK']
S=os.path.dirname(os.path.abspath(__file__))
for tag in sys.argv[1:]:
    tot=collections.Counter(); bad=[]; ver=''
    for o in sorted(glob.glob(f'{W}/out/{tag}_*.oracle.tsv')):
        label=os.path.basename(o)[len(tag)+1:-len('.oracle.tsv')]
        r=subprocess.run([f'{S}/cmp_all.sh',tag,label],capture_output=True,text=True).stdout
        for l in r.splitlines():
            if l.startswith('ORACLE'): ver=l.split('LVM version:')[-1].strip()
            m=re.search(r'TOTAL (\{.*\})',l)
            if m:
                for k,v in ast.literal_eval(m.group(1)).items(): tot[k]+=v
            if re.search(r'MISMATCH|MISSING-FROM|OPEN-ERR|ERR ',l): bad.append(f'{label}: {l.strip()[:150]}')
    print(tag,ver,dict(tot))
    for b in bad: print('   ',b)
