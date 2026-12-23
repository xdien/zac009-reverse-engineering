
import struct, re, t5_rsrc as R
data,_,_,secs=R.load_pe()
def off2rva(off):
    for va,sz,roff in secs:
        if roff<=off<roff+sz: return 0x400000+va+(off-roff)
    return None
# ascii strings
for m in re.finditer(rb"[ -~]{4,}", data):
    s=m.group().decode()
    if re.search(r"Linkwitz|Bessel|Butterworth|POL|Mute|NoiseGate|Noise Gate|dB/oct|dB/octave|Limit", s, re.I):
        print("A", hex(off2rva(m.start()) or 0), repr(s[:120]))
# utf16 strings
u=data.decode("utf-16le","ignore")
# use byte scan to get addresses accurately
pat=re.compile(rb'(?:[ -~]\x00){3,}')
for m in pat.finditer(data):
    s=m.group().decode("utf-16le","replace")
    if re.search(r"Linkwitz|Bessel|Butterworth|POL|Mute|NoiseGate|Noise Gate|dB/oct|dB/octave|Limit", s, re.I):
        print("U", hex(off2rva(m.start()) or 0), repr(s[:120]))
