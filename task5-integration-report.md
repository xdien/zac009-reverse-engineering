# Task 5 Integration Report — DCP680 static findings → ZAC-009 SDK

**Ngày:** 2026-12-23 (offline file-only)
**Nguồn:** `dcp680-task5-report.md` (không sửa), `t5_*` (không sửa).
**Phạm vi:** chỉ sửa code/docs/tests + chạy unittest/mock offline. Không mở
`/dev/hidraw*`, không USB/UART/COM, không flash/reset/khai thác firmware, không
dynamic differential. DCP680 semantics là `verified-static` trên DCP680; ZAC-009
vẫn `unverified-peer`/`unverified-data` (không nâng confidence).

---

## 1. Files changed

- **Parameter map:** `parameter-map.json` (backup `parameter-map.json.bak-task5`),
  `parameter-map.md`.
- **SDK (`python-zac009/zac009_sdk/`):** `metadata.py`, `output.py`,
  `crossover.py`, `time_alignment.py`, `experiments.py`, `__init__.py`.
- **Tests:** `tests/test_sdk_output_routing_crossover.py`,
  `tests/test_sdk_time_globals.py`, `tests/test_experiments.py`,
  `tests/test_sdk_metadata.py`.
- **Docs:** `experimental-test-plan.md`, `sdk-architecture.md`,
  `gui-architecture.md`, `dcp680-296-buffer-map.md` (Addendum sau Task5),
  `dcp680-zac-r31-r35-compare.md` (Addendum Task-5),
  `phase2-test-report.md` (mục Task5 integration), report này.

Không thay đổi `dcp680-task5-report.md` / `t5_*` / `parameter-map.json.bak`,
`parameter-map.json.bak-20261223`.

---

## 2. Thay đổi chính

### 2.1 r31 (296 bank +0xF8) — layout từ DCP680 static

- `output.py`: `OutputState` fields `enable`, `polarity` (byte1), `level`,
  `time`, `eq_on` (byte6), `eq_preset` (byte7). Deprecated aliases `flag6→eq_on`,
  `ver7→eq_preset`, `pad1→polarity`.
- Labels: polarity `Pol+` (raw 0) / `Pol-` (raw 1); eq_on `EQ Off`/`EQ On`;
  eq_preset raw index. Confidence `unverified-peer` (DCP static candidate only).
- `patch_r31` / `OutputControl`: `set_polarity`, `set_eq_on`, `set_eq_preset`
  + legacy `set_flag6`/`set_ver7`; default read-only, cần Experimental Mode +
  risk acknowledgement.
- `metadata.py`: field ids `r31.polarity`, `r31.eq_on`, `r31.eq_preset`; aliases
  cũ resolve; confidence ZAC `unverified-peer`. `parameter-map.json` thêm
  `zc_observed`, `dcp_defaults`, `mismatch`, `task5_ref`, evidence addresses.
- Mismatch ghi rõ: ZAC `01 00 58 02 00 00 00 06` (byte6=0, byte7=6) vs DCP
  defaults `01 00 58 02 00 00 01 00` (byte6=1, byte7=0).

### 2.2 r32 (296 bank +0x100) — enum + sanitize

- `parameter-map.json` / `parameter-map.md`: `hpf_oct→hpf_slope`,
  `lpf_oct→lpf_slope`; layout có `offset`; enum DCP candidate:
  type `0=Link_Ril`, `1=Bessel`, `2=Butter_W`; HPF slope `0=6dB/Oct`,
  `1=12dB/Oct`; LPF slope mode0 `0..6=12..48 dB/Oct`/`7=OFF`, mode1 `0/1=12/24`;
  mode field `obj+0x840` absent ⇒ ZAC LPF slope label unknown.
- `crossover.py`: `TYPE_CANDIDATES` = DCP labels; `HPF_SLOPE_CANDIDATES`,
  `LPF_SLOPE_MODE0_CANDIDATES`, `LPF_SLOPE_MODE1_CANDIDATES`; labels helpers;
  LPF slope `physical=None`, display `mode unknown`.
- `dcp_sanitize_candidate()` pure helper (8B record hoặc 296B block), **không
  auto-apply**: `hpf_freq<1000→1000`; `lpf_freq < hpf_freq` (strict) → `20000`;
  chỉ HPF slope `7→6`; **không clamp type/LPF slope 7 (OFF)/LPF freq equality**.
- `patch_r32`/`CrossoverControl` không auto-clamp; range sanity ZAC: freq
  1..20000, type 0..2, HPF slope 0..6, LPF slope 0..7; legacy aliases
  `hpf_oct`/`lpf_oct` map sang slope.

### 2.3 Time alignment r31[4:6]

- `time_alignment.py`: formula verified-static DCP `raw<100 → raw*0.1 ms`;
  `raw>=100 → (raw-100)+10.0 ms = raw-90`; 99→9.9, 100→10.0, 101→11.0,
  420→330.0, 960→870.0. `UI_MAX_RAW=960`, `MAX_UI_MS=870.0`,
  `clamp_ui_raw_candidate()` candidate helper (không auto-apply; setter không clamp).
- Ghi rõ không có parser ms→raw; `encode_raw` chỉ là inverse hypothesis của SDK.

### 2.4 r34/r35 (296 bank +0x110/+0x118)

- `parameter-map.json`: giữ field names cũ (`id`, `c56`, `c500`, `flag`, `pad`;
  `c420`, `c56`, `c500`, `flag`, `dd`) để tương thích SDK; thêm
  `dcp_semantics_candidate`, `dcp_evidence`, `mismatch`, `task5_ref`.
- DCP candidate: r34 `[Threshold, Ratio, At.Time, Re.Time]` defaults
  `[300,56,100,1]`; r35 `[Level, At.Time, Re.Time]` defaults `[420,56,100,0]`;
  Level `raw*0.1-30.0 dBu` (420→12.0 dBu); At.Time 56→50 ms; r34 no formatter/
  scale (names medium confidence); Re.Time formatter `0x4b4bc0` unresolved.
- ZAC mismatch: r34 `[4,56,500,1,0]`, r35 `[420,56,500,0,1]` vs DCP defaults ⇒
  **không map ZAC r34/r35**; giữ `unverified-data`.
- Docs ghi Source 2063 no-op/no storage; NoiseGate 2059/2060 → InData `+0x1e7c`
  → 288B bank block0 `+0x108` (`r33[0]`) only element 0; không thuộc ZAC Bank04.

### 2.5 Test plan (`experiments.py` + `experimental-test-plan.md`)

- Test 8: id `T8_polarity_candidate_r31_byte1`; polarity candidate = r31[1]
  (`01 00 58 02 00 00 00 06` → `01 01 58 02 00 00 00 06`, byte1 00→01); ghi rõ
  brief ban đầu nói r31[6] nhưng Task-5 static cho r31[1]=POL, r31[6]=EQ on/off;
  risk note ghi byte6 alternate là EQ on/off không phải polarity;
  `enabled=false`, `requires_risk_review=true`; `validate_plan` kiểm byte1.
- Test 6: labels type `Link_Ril`, HPF slope `12dB/Oct`, LPF slope mode-dependent/
  mode unknown; note sanitize strict/HPF-only.
- Test 7: hypothesis cập nhật 99/100/101/420 + UI clamp 960.

---

## 3. Evidence addresses (từ `dcp680-task5-report.md`)

- r31: getter/setter/formatter enable `0x4b1760`/`0x4afa30`/`0x4b4750`, UI
  `0x4c4aa0`; polarity `0x4b17a0`/`0x4afa80`/`0x4b4620`, UI `0x4c4e30`; time
  `0x4b1720`/`0x4af9d0`/`0x4b4830`, UI `0x4f1cd0`; eq_on `0x4afbb0`/`0x4afaf0`;
  eq_preset `0x4b17e0`/`0x4afcc0`/`0x4afe20` table `0x4afe70`.
- r32: getters `0x4794b0`/`0x478610`/`0x478650`; setters `0x479fe0`/`0x479b80`;
  type formatter `0x477ee0`; HPF slope `0x478080`; LPF slope `0x478180` (mode
  `obj+0x840`); sanitize `0x43f870`.
- r34/r35: writers `0x4b41f0`/`0x4b3f60`; handlers r34 `0x43b8c0`/`0x43be40`/
  `0x43c2e0`/`0x43c790`; r35 `0x43a500`/`0x43a910`/`0x43ac80`; formatters
  `0x4b4990`/`0x4b4a80`/`0x4b4bc0`.
- Dialog 108: Source id 2063 handler `0x43a420` no-op; NoiseGate 2059/2060
  `0x43a450` → `0x4d3d60` → 288B `+0x108`.

---

## 4. Test / validation output (thật)

```bash
cd /home/xdien/.hermes/cache/scratch/zac009/python-zac009
python3 -m unittest discover tests -v
```

Kết quả (exit code 0): **Ran 95 tests ... OK** (92 cũ + 3 test methods mới:
`test_r31_task5_layout_labels_and_dcp_default_mismatch`,
`test_dcp_sanitize_candidate_boundaries`,
`test_task5_parameter_map_r31_r32_consistency`; nhiều assertion mới cho time
99/100/101/420/960, Test 8 byte1/byte6, sanitize boundaries).

```bash
cd /home/xdien/.hermes/cache/scratch/zac009
python3 -m json.tool parameter-map.json > /dev/null   # JSON_OK (exit 0)
```

Ghi chú: test chạy trên `MockDsp`/thuần Python; không mở thiết bị, không có kết
quả live/dynamic.

---

## 5. Danh sách unverified còn lại (không nâng confidence ZAC)

1. **ZAC r31 semantics:** byte1=POL, byte6=EQ on/off, byte7=preset index chỉ là
   DCP schema-similar candidate; ZAC tail mismatch (byte6/7 0/6 vs DCP 1/0).
2. **ZAC r32 labels:** type/slope labels chưa xác minh trên ZAC; LPF slope label
   không xác định vì mode `obj+0x840` không có trong record; DCP sanitize không
   áp cho ZAC.
3. **ZAC time r31[4:6]:** formula DCP verified-static nhưng chưa live-verify trên
   ZAC; UI clamp `[0,960]` là candidate; không có parser ms→raw.
4. **r34/r35:** DCP names medium confidence, không scale cho r34, Re.Time
   formatter `0x4b4bc0` mâu thuẫn/unresolved; ZAC values mismatch DCP defaults
   ⇒ ZAC `unverified-data`.
5. **Source / NoiseGate:** Source id 2063 no-op/no storage; NoiseGate chỉ
   block0 `+0x108` qua InData element 0, propagation chưa rõ.
6. **Consumers:** không tìm thấy 296-bank→object reader (output-only likely);
   consumer chỉ dialog 108 (medium confidence cho "no other").
7. **Dynamic differential:** không có Wine/preset sample ⇒ chưa thực hiện; mọi
   thứ vẫn offline, không chạm hardware path.
