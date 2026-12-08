import json, struct, sys
p = sys.argv[sys.argv.index("--")+1]
data=open(p,'rb').read(); ln=struct.unpack('<I',data[12:16])[0]
js=json.loads(data[20:20+ln])
for i,n in enumerate(js['nodes']):
    print(i, n.get('name','?'), "children=",n.get('children'), "mesh=",n.get('mesh'), "trans=",n.get('translation'))
