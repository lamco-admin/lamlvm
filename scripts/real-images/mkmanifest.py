import re,os,sys
W=os.environ['LAMLVM_REAL_WORK']; R=W+'/real'; os.makedirs(R,exist_ok=True)
src=open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'cmp_all.sh')).read()
M=dict(re.findall(r'\[(\w+)\]="([^"]*)"',src))
tags=sys.argv[1:]; lines=[]
# The oracle for this one is read a moment before the merge finishes and the
# image a moment after, so the two can't agree.
SKIP={'mergedone'}
for tag in tags:
    for label,imgs in M.items():
        if label in SKIP: continue
        o=f'{W}/out/{tag}_{label}.oracle.tsv'
        if not os.path.exists(o): continue
        for i in imgs.split():
            im=f'{W}/img/{tag}_{i}.img'
            if not os.path.exists(im): continue
            for f,n in ((im,os.path.basename(im)),(o,os.path.basename(o))):
                d=f'{R}/{n}'
                if not os.path.islink(d): os.symlink(f,d)
            lines.append(f'{tag}_{i}.img\t{tag}_{label}.oracle.tsv')
open(R+'/manifest.tsv','w').write('\n'.join(sorted(set(lines)))+'\n')
print(len(set(lines)),'pairs')
