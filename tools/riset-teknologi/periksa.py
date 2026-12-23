import zipfile,sys
M={'A atribut tak dikenal':'A_ATTR','B elemen tak dikenal':'B_ELEMEN','C mc:Choice':'C_CHOICE','D VML fallback':'D_VML','E sdt alias':'E_SDT','w15:appearance':'w15:appearance','paraId':'1A2B3C4D','w14:glow':'w14:glow','w14:ligatures':'w14:ligatures','framePr dropCap':'dropCap','w:ins':'<w:ins ','w:del':'<w:del ','OMML m:f':'<m:f>','field SEQ':'SEQ Gambar','cols num=2':'w:num="2"','w15:footnoteColumns':'footnoteColumns','F latentStyles':'F_LATENT','G biner':'G_BINER','H customXml':'H_CUSTOMXML'}
fs=sys.argv[1:];D=[]
for f in fs:
    try:
        z=zipfile.ZipFile(f);D.append('\n'.join(z.read(n).decode('utf8','replace') for n in z.namelist()))
    except Exception as e: D.append('');print(f,'GAGAL',e)
print('%-24s'%'penanda',*['%-12s'%f.split('/')[-1][:-5][:12] for f in fs])
for k,v in M.items(): print('%-24s'%k,*['%-12s'%('ya' if v in d else 'HILANG') for d in D])
