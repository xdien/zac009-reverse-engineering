#!/usr/bin/env python3
"""Rebuild the offline evidence in a new output directory (Ghidra 11.2.1/JDK 21)."""
import argparse, shutil, subprocess, sys, zipfile
from pathlib import Path

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('archive',type=Path);p.add_argument('ghidra',type=Path);p.add_argument('output',type=Path); a=p.parse_args()
    archive=a.archive.resolve(strict=True); ghidra=a.ghidra.resolve(strict=True)
    out=a.output.resolve(); out.mkdir(exist_ok=False,parents=True)
    scripts=Path(__file__).resolve().parent
    evidence=out/'evidence'; project=out/'project'; project.mkdir(); originals=out/'input'; originals.mkdir()
    def py(script,*args): subprocess.run([sys.executable,str(scripts/script),*map(str,args)],check=True)
    py('inventory.py',archive,out/'inventory.json'); py('layout.py',archive,out/'layout.json'); py('scatter.py',archive,evidence)
    py('protocol_fixtures.py',archive,evidence/'scatter.json',evidence/'protocol_fixtures.json')
    with zipfile.ZipFile(archive) as z, z.open('flash_64k.bin') as src, (originals/'flash_64k.bin').open('xb') as dst:shutil.copyfileobj(src,dst)
    subprocess.run(list(map(str,[ghidra/'support/analyzeHeadless',project,'ZAC009','-import',originals/'flash_64k.bin','-loader','BinaryLoader','-loader-baseAddr','0x08000000','-processor','ARM:LE:32:Cortex','-cspec','default','-scriptPath',scripts,'-preScript','SeedZac.java','-postScript','ExportZac.java',evidence,'-log',out/'ghidra.log'])),check=True)
    py('make_function_map.py',evidence,out/'layout.json',out/'function_map.csv')
if __name__=='__main__':main()
