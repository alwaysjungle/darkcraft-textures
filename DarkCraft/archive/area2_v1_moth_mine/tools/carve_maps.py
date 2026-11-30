import sys, json
from collections import deque
COLS='ABCDEFGH'
def blank(): return [['#']*32 for _ in range(32)]
def put(g,x,y,ch): g[y][x]=ch
def rect(g,x0,y0,x1,y1,ch='.'):
    for y in range(y0,y1+1):
        for x in range(x0,x1+1): g[y][x]=ch
def sq(x,y): return f'{COLS[x//4]}{y//4+1}'
WALK=set('.^=DoE$?>+N@xbBTOsrwH')
def bfs(g,a,b):
    q=deque([a]); dist={a:0}
    while q:
        c=q.popleft()
        if c==b: return dist[c]
        x,y=c
        for dx,dy in((1,0),(-1,0),(0,1),(0,-1)):
            n=(x+dx,y+dy)
            if 0<=n[0]<32 and 0<=n[1]<32 and n not in dist and g[n[1]][n[0]] in WALK:
                dist[n]=dist[c]+1; q.append(n)
    return None

def S1():
    g=blank()
    rect(g,4,24,6,26); put(g,5,25,'@')                      # Rag Heap
    for x in range(7,12): put(g,x,25,'.')                     # Sorting Run
    put(g,10,25,'E')
    for y in range(26,30): put(g,11,y,'.')
    put(g,11,28,'$')
    for x in range(12,16): put(g,x,29,'.')                    # eaten floor
    put(g,13,29,'T'); put(g,12,30,'$'); put(g,13,30,'.'); put(g,14,30,'.'); put(g,15,30,'^')
    for y in (27,28): put(g,15,y,'.')
    rect(g,13,24,15,26); put(g,13,24,'E')                     # Husk Gallery
    put(g,16,25,'w')                                          # first loose end (route)
    for x in (17,18,19): put(g,x,25,'.')
    put(g,18,26,'$')                                          # dead Warden
    put(g,19,24,'.'); put(g,19,23,'T')                        # live deadfall
    rect(g,17,20,19,22); put(g,18,21,'+')                     # PC1
    for x in range(20,25): put(g,x,21,'.'); put(g,x,22,'r')   # Haulage Gallery
    put(g,23,21,'E'); put(g,24,21,'E')
    put(g,21,20,'w'); put(g,21,19,'?'); put(g,22,19,'.'); put(g,21,18,'$'); put(g,22,18,'.')  # Payroom
    for y in range(16,21): put(g,24,y,'.')                    # bend north
    put(g,25,17,'E'); put(g,26,17,'E'); put(g,25,18,'_'); put(g,26,18,'_')  # Woven Drop
    for y in range(11,16): put(g,24,y,'.')
    put(g,24,14,'T'); put(g,24,12,'E'); put(g,24,13,'s')      # roof peel, drift + crawler
    for x in (25,26,27): put(g,x,13,'.')
    rect(g,28,12,30,14); put(g,29,13,'N')                     # Mother Darn
    rect(g,19,10,23,11); put(g,22,11,'T'); put(g,19,10,'E'); put(g,21,10,'E')  # east lip
    rect(g,13,9,18,14,'_')                                    # Filling Shaft
    for x in range(13,19): put(g,x,11,'=')                    # the Long Weave
    for x in (12,11,10,9): put(g,x,11,'.')
    for y in (10,9,8): put(g,9,y,'.')
    put(g,9,9,'^'); put(g,8,8,'.'); put(g,8,7,'D')            # veil
    rect(g,5,3,8,6,'b')                                       # Tally Hall
    put(g,6,2,'D')
    for x in range(6,15): put(g,x,1,'.')
    for x in (8,10,12): put(g,x,1,'^')
    put(g,13,0,'>'); put(g,14,0,'>')
    rect(g,8,12,10,14); put(g,9,13,'+')                       # PC2
    put(g,9,15,'w')                                           # shortcut panel
    for y in range(16,22): put(g,9,y,'.')
    for x in range(10,17): put(g,x,21,'.')
    return g

def S2():
    g=blank()
    put(g,13,31,'>'); put(g,14,31,'>'); put(g,13,30,'.'); put(g,14,30,'.')
    for y in range(24,30): put(g,13,y,'.')                    # Lace Throat
    for (x,y) in ((12,29),(14,29),(12,27),(14,27),(12,26)): put(g,x,y,'l')
    put(g,14,25,'g')                                          # shrouded bank (teach)
    put(g,13,24,'E'); put(g,12,24,'E')
    for x in range(8,12): put(g,x,24,'.')
    rect(g,4,23,7,27)                                         # Frass Dunes
    put(g,4,27,'_'); put(g,5,27,'_'); put(g,6,25,'T'); put(g,5,26,'E'); put(g,7,26,'E'); put(g,4,26,'$')
    rect(g,4,20,6,22); put(g,5,21,'T'); put(g,4,20,'E'); put(g,6,20,'$')   # Cocoon Gallery
    for y in (19,18,17): put(g,5,y,'^')                       # ramp
    put(g,5,18,'T'); put(g,4,19,'.'); put(g,6,18,'.')        # spool, niches
    rect(g,4,16,6,16); put(g,4,16,'E'); put(g,6,16,'E'); put(g,5,16,'T')    # palisade bay
    put(g,5,15,'D')                                           # palisade gate
    rect(g,4,12,6,14); put(g,5,13,'+')                        # Chapel PC3
    put(g,7,13,'O'); put(g,8,13,'.'); put(g,9,13,'H')         # Undercroft way
    for y in range(14,18): put(g,9,y,'.')
    put(g,9,16,'E')
    for x in (10,11,12): put(g,x,17,'.')
    put(g,11,17,'T')                                          # carding bed
    rect(g,13,16,16,19,'b')                                   # Encased Warden
    put(g,16,15,'H')                                          # ladder up to shrine
    rect(g,16,12,18,14); put(g,17,13,'N'); put(g,18,12,'?')   # Moth Shrine
    put(g,17,11,'.')
    for y in (11,10,9): put(g,5,y,'.')
    for x in (6,7): put(g,x,9,'.')
    rect(g,8,8,13,10)                                         # Larder
    put(g,9,8,'E'); put(g,12,10,'E'); put(g,11,9,'T'); put(g,13,8,'$')
    for x in range(14,19): put(g,x,9,'.')                     # Frass Ridge
    rect(g,16,10,18,10); put(g,16,10,'E'); put(g,15,9,'E')
    put(g,18,8,'f'); put(g,18,7,'f')                          # glimpse hole
    put(g,19,9,'^'); put(g,20,9,'^')
    rect(g,20,10,22,11); put(g,21,10,'+'); put(g,21,9,'.')    # PC4 (Last Light)
    put(g,21,8,'.'); put(g,21,7,'D')                          # boss veil
    rect(g,18,3,21,6,'B')                                     # Lamp Hall
    put(g,22,3,'D')                                           # silk veil to the Moth Road
    for x in range(23,27):
        put(g,x,1,'^'); put(g,x,4,'^')
    for y in (2,3): put(g,23,y,'^'); put(g,26,y,'^')
    rect(g,24,2,25,3,'_'); put(g,25,1,'m')
    return g

def show(g): return '\n'.join(''.join(r) for r in g)
if __name__=='__main__':
    for name,f in (('S1',S1),('S2',S2)):
        g=f(); open(f'{name}.map','w').write(show(g)+'\n'); print(name); print(show(g))
