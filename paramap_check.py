import json
d = json.load(open("parameter-map.json"))
print("JSON OK keys:", list(d.keys()))
print("bank04 records:", len(d["bank04"]["records"]))
print("A1 subs:", len(d["panel_commands"]["A1"]), "A2 subs:", len(d["panel_commands"]["A2"]))
