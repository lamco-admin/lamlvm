import os,sys,shutil
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from mdainfo import info
final,stage1,out,which=sys.argv[1:5]   # which: first | second  = the area to roll back
shutil.copyfile(final,out)
_,res=info(final)
o,s,a,locs=res[0 if which=='first' else 1]
src=open(stage1,'rb'); dst=open(out,'r+b')
src.seek(o); data=src.read(s); dst.seek(o); dst.write(data); dst.close()
print('rolled back',which,'area at',o,'size',s)
