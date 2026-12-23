import sys, time, gi
gi.require_version('Atspi','2.0')
from gi.repository import Atspi
Atspi.init()
def jalan(o,d=0,maks=8):
    if o is None or d>maks: return
    try:
        nama=(o.get_name() or '')[:70]; peran=o.get_role_name(); ifs=[i for i in o.get_interfaces() if i in('Text','EditableText','Value')]
        ex=''
        if 'Text' in ifs:
            t=o.get_text_iface() if hasattr(o,'get_text_iface') else o
            n=Atspi.Text.get_character_count(o); ex=f' teks({n}, kursor={Atspi.Text.get_caret_offset(o)})={Atspi.Text.get_text(o,0,min(n,60))!r}'
        print('  '*d+f'[{peran}] {nama!r} {ifs}{ex}')
        for i in range(min(o.get_child_count(),12)): jalan(o.get_child_at_index(i),d+1,maks)
    except Exception as e: print('  '*d+'galat',e)
desk=Atspi.get_desktop(0)
for i in range(desk.get_child_count()):
    a=desk.get_child_at_index(i)
    if a and sys.argv[1] in (a.get_name() or ''): jalan(a)
    elif a: print('app lain:',a.get_name())
