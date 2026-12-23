import struct,sys
def info(path):
    f=open(path,'rb'); f.seek(512); lab=f.read(512)
    off=struct.unpack_from('<I',lab,20)[0]
    pv=lab[off:]
    p=32+8; # skip ident (32) + size (8)
    # data descriptors until 16 zero bytes
    ds=[]
    while pv[p:p+16]!=b'\0'*16: ds.append(struct.unpack_from('<QQ',pv,p)); p+=16
    p+=16; ms=[]
    while pv[p:p+16]!=b'\0'*16: ms.append(struct.unpack_from('<QQ',pv,p)); p+=16
    res=[]
    for (o,s) in ms:
        f.seek(o); h=f.read(512)
        areaoff,areasz=struct.unpack_from('<QQ',h,24)
        locs=[]; q=40
        while h[q:q+24]!=b'\0'*24 and q<500:
            locs.append(struct.unpack_from('<QQII',h,q)); q+=24
        res.append((o,s,areasz,locs))
    return ds,res
if __name__=='__main__':
    ds,res=info(sys.argv[1])
    print('data',ds)
    for o,s,a,locs in res:
        for l in locs[:1]:
            print('mda',o,s,'area',a,'locn',l[:2],'wrapped=%s'%(l[0]+l[1]>a))
