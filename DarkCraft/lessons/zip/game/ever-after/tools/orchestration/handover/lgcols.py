import sys,re
t=sys.stdin.read()
def vals(key):
    m=re.search(re.escape(key)+r':([^\n]*)',t)
    return [seg.strip().split(' |')[0] for seg in m.group(1).split(';')] if m else []
L=vals('L p2/p50/p98'); th=vals('third L top/mid/bot'); e=vals('edge fraction'); f=vals('flat fraction')
print('p2 %s p50 %s p98 %s | thirds %s/%s/%s | edge %s flat %s'%(*[float(x) and round(float(x),1) for x in L],*[round(float(x),1) for x in th],e[0],f[0]))
