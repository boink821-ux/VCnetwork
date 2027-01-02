import re,glob
t=open('crates/modsig/src/table.rs').read()
have={int(x.replace('_',''),16) for x in re.findall(r'0x([0-9a-fA-F_]+)',t)}
miss={}
for f in glob.glob('apps/larp/src/**/*.rs',recursive=True)+glob.glob('apps/leonidalaw/src/**/*.rs',recursive=True)+glob.glob('apps/phonemod/src/**/*.rs',recursive=True):
    s=open(f).read(); 
    for i,l in enumerate(s.splitlines(),1):
        if l.strip().startswith('//'): continue
        for x in re.findall(r'\bAddr\(0x([0-9a-fA-F_]+)\)',l):
            v=int(x.replace('_',''),16)
            if v not in have: miss.setdefault(v,[]).append((f.split('/')[-1],i,l.strip()[:110]))
for v,w in sorted(miss.items()): print(hex(v),w[:3])
print(len(miss))
