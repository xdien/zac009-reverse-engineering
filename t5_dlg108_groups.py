
import t5_rsrc as R
data, rs_rva, rs_sz, secs = R.load_pe(); base=R.rva2off(rs_rva,secs)
b=R.walk_res_id(data, base, 5, 108, secs)[0][1]
dlg=R.parse_dialog(b)
items=dlg["items"]
groups={iid:(rc,itext) for iid,ist,rc,ic,itext in items if iid in range(5610,5618)}
for gid,(grc,gt) in groups.items():
    gx,gy,gw,gh=grc
    members=[]
    for iid,ist,rc,ic,itext in items:
        if iid==gid: continue
        x,y,w,h=rc
        cx=x+w/2; cy=y+h/2
        if gx<=cx<=gx+gw and gy<=cy<=gy+gh:
            members.append((iid,ic,itext,(x,y,w,h),ist))
    print("==",gid,gt,grc)
    for m in sorted(members,key=lambda t:(t[3][1],t[3][0])):
        print("   id=%-5d cls=%s text=%r rect=%s style=%#x"%(m[0],m[1],m[2],m[3],m[4]))
# leftovers outside groups
print("== OUTSIDE")
for iid,ist,rc,ic,itext in items:
    x,y,w,h=rc
    cx=x+w/2;cy=y+h/2
    if not any(gx<=cx<=gx+gw and gy<=cy<=gy+gh for gx,gy,gw,gh in [v[0] for v in groups.values()]):
        print("   id=%-5d cls=%s text=%r rect=%s style=%#x"%(iid,ic,itext,rc,ist))
