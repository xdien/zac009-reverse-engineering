import json
old = json.load(open("/home/xdien/.hermes/cache/scratch/zac009/python-zac009/export-01/manifest.json"))
new = json.load(open("/tmp/backup-live-manifest.json"))

print("old keys:", list(old.keys()))
print("new keys:", list(new.keys()))

print("\n--- new global ---")
for k in ["global_02","global_05","global_06","logical_addr","preset_meta"]:
    q = new["queries"].get(k)
    if q:
        print(f"{k}: len={q['length']} payload={q['payload_bytes']}")

print("\n--- new resend_r31 ---")
q = new["queries"]["resend_r31"]
print(f"len={q['length']} payload={q['payload_bytes']}")

print("\n--- new bank 04 block 0 (1st frame) ---")
q = new["queries"]["bank_04_block_0"]
print(f"len={q['length']} payload={q['payload_bytes']}")

# Show raw bytes of first frame of each bank 04 block
print("\n--- bank 04 all blocks (first frame payload) ---")
for blk in range(10):
    q = new["queries"][f"bank_04_block_{blk}"]
    print(f"block {blk}: len={q['length']} payload={q['payload_bytes']}")

print("\n--- bank 03 all blocks ---")
for blk in range(5):
    q = new["queries"][f"bank_03_block_{blk}"]
    print(f"block {blk}: len={q['length']} payload={q['payload_bytes']}")
