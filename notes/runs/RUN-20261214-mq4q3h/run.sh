#!/bin/sh
# The baseline of EXP-20261214-g3c206: plain TCP over the same sandhi paths, no hub. Times
# 4 MB read over ssh through `sandhi connect` (ssh's cipher costs little at these rates),
# and the round trip of a small exchange, rogue -> ghost001 and lgspark1 -> ghost001.
set -eu
px='ProxyCommand=sandhi connect %h %p'
opts="-o BatchMode=yes -o HostKeyAlias=ghost001"
t() { python3 -c 'import time; print(time.time())'; }
echo "rogue -> ghost001 over sandhi"
for i in 1 2 3; do
  a=$(t); ssh $opts -o "$px" sandhi-ghost001.leoank true; b=$(t)
  ssh $opts -o "$px" sandhi-ghost001.leoank 'head -c 4194304 /dev/zero' | wc -c > /dev/null; c=$(t)
  python3 -c "print('connect+command %.0f ms' % (1000*($b-$a)), ' 4 MB at %.2f MB/s' % (4.194304/($c-$b)))"
done
echo "lgspark1 -> ghost001 over sandhi (from the spark's home)"
ssh lgspark1 "~/.neusis/hosts/lgspark1/bin/launcher -c 'for i in 1 2 3; do a=\$(date +%s.%N); ssh -o BatchMode=yes -o HostKeyAlias=ghost001 -o \"ProxyCommand=sandhi connect %h %p\" sandhi-ghost001.leoank \"head -c 4194304 /dev/zero\" | wc -c; b=\$(date +%s.%N); echo \"4 MB in \$(echo \"\$b - \$a\" | bc) s\"; done'"
