"""Machine-readable definitions for the 8 offline/experimental test plans.

Everything here is *preparation only*: no live command is sent.  Exact byte
diffs are generated from the real mode-04 baseline file
``preset-mode4/bank-04.bin`` (block 7 = H8, 0-based).  Output from MockDsp is
simulation, never experimental evidence.
"""
import hashlib
from pathlib import Path

from . import crossover, output, peq, routing, time_alignment

BLOCK_INDEX = 7  # H8 in mode 04
BLOCK_SIZE = 296
RECORD_SIZE = 8
DEFAULT_BASELINE = Path(__file__).resolve().parents[2] / 'preset-mode4' / 'bank-04.bin'
REQUIRED_SECTIONS = (
    'hypothesis', 'baseline', 'expected_result', 'exact_byte_diff',
    'verification_procedure', 'measurement_method', 'rollback', 'stop_condition',
)
DISCLAIMER = ('Preparation only: no live device commands were sent. Mock/Dry-run output '
              'is protocol simulation, not experimental DSP evidence.')
STOP_CONDITION_COMMON = (
    'Dừng ngay nếu: mất tiếng kênh khác, tiếng lạ/DC/clipping/bảo vệ, trạng thái lạ, '
    'ACK sai/echo sai/checksum sai, readback mismatch, timeout hoặc disconnect. '
    'Không retry tự động; đọc lại/so backup và rollback theo Safety Layer.'
)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def _load_baseline(path=None):
    p = Path(path) if path else DEFAULT_BASELINE
    bank = p.read_bytes()
    if len(bank) != 10 * BLOCK_SIZE:
        raise ValueError(f'baseline must be 2960 bytes: {p}')
    block = bank[BLOCK_INDEX * BLOCK_SIZE:(BLOCK_INDEX + 1) * BLOCK_SIZE]
    return p, bank, block


def _record(block, index):
    return block[index * RECORD_SIZE:(index + 1) * RECORD_SIZE]


def _baseline_info(path, bank, block, record_index):
    rec = _record(block, record_index)
    return {
        'source_file': str(path),
        'block_index': BLOCK_INDEX,
        'block_name': 'H8 (0-based block 7)',
        'record_index': record_index,
        'record_offset_in_block': record_index * RECORD_SIZE,
        'record_hex': rec.hex(),
        'record_sha256': sha256(rec),
        'block_hex': block.hex(),
        'block_sha256': sha256(block),
        'bank_sha256': sha256(bank),
    }


def _step(label, record_index, before_record, after_record, notes=''):
    if len(before_record) != 8 or len(after_record) != 8:
        raise ValueError('records must be 8 bytes')
    diffs = []
    for off, (a, b) in enumerate(zip(before_record, after_record)):
        if a != b:
            diffs.append({'record_offset': off, 'before_hex': f'{a:02x}', 'after_hex': f'{b:02x}'})
    return {
        'label': label,
        'record_index': record_index,
        'record_offset_in_block': record_index * RECORD_SIZE,
        'from_record_hex': before_record.hex(),
        'to_record_hex': after_record.hex(),
        'before_hex': before_record.hex(),
        'after_hex': after_record.hex(),
        'bytes_diff': diffs,
        'changed_byte_count': len(diffs),
        'notes': notes,
    }


def build_plan(baseline_path=None):
    path, bank, block = _load_baseline(baseline_path)
    r31 = _record(block, 31)
    r32 = _record(block, 32)
    r33 = _record(block, 33)
    band18 = _record(block, 18)
    band20 = _record(block, 20)

    # Sanity: this baseline is the mode-04 H8 data documented in the map.
    if r31.hex() != '0100580200000006':
        raise ValueError(f'unexpected r31 baseline: {r31.hex()}')
    if r32.hex() != '3c000001803e0001':
        raise ValueError(f'unexpected r32 baseline: {r32.hex()}')
    if r33.hex() != '6464646464646464':
        raise ValueError(f'unexpected r33 baseline: {r33.hex()}')

    tests = []

    # ---- Test 1: routing left / right / none on H8 ---------------------
    t1_steps = []
    for mode, label in (('left', 'left_only'), ('right', 'right_only'), ('none', 'none')):
        target = routing.route_pattern(mode)
        t1_steps.append(_step(label, 33, r33, target,
                              f'hypothesis parity: {mode} pattern'))
    tests.append({
        'id': 'T1_routing_left_right_none',
        'order': 1,
        'title': 'Routing Left only / Right only / không route trên H8 (r33 block7)',
        'enabled': True,
        'requires_risk_review': False,
        'experimental_required': True,
        'confidence': 'unverified-data (r33 parity lane hypothesis)',
        'hypothesis': ('r33 8 byte là trọng số lane cho output; 0x64=100%, 0x00=0%; '
                       'hypothesis: lane chẵn 0,2,4,6 = Left, lane lẻ 1,3,5,7 = Right. '
                       'CHƯA được chứng minh live; có thể là ma trận/trọng số khác.'),
        'baseline': _baseline_info(path, bank, block, 33),
        'expected_result': ('left_only: chỉ âm thanh ở phía trái (nếu hypothesis parity đúng); '
                            'right_only: chỉ phía phải; none: im lặng cả hai phía. '
                            'Không đổi bất kỳ byte nào ngoài r33 block 7.'),
        'exact_byte_diff': {
            'existing_record_note': 'baseline r33 = 64×8 (100% mọi lane)',
            'sequential': False,
            'steps': t1_steps,
        },
        'verification_procedure': [
            'Chụp backup toàn Bank04 + G0/G1/G2 (Safety Layer) và SHA-256.',
            'Điền input ở mức line/cân bằng (không đổi gain khác), ghi r33 block7 bằng Experimental Mode '
            'qua Safety Layer (payload đúng 8 byte).',
            'Kiểm ACK 0x51 + echo, đọc lại block7, binary diff chỉ 8 byte tại 0x108..0x10F.',
            'Đo từng phía; sau mỗi biến thể trả về baseline hoặc biến thể kế tiếp theo thứ tự.',
        ],
        'measurement_method': ('Mic/loopback theo từng kênh L/R hoặc phân tích file thu; so mức RMS/peak '
                               'từng phía với baseline all-100%. Ghi rõ thiết bị đo, mức input, tần số test.'),
        'rollback': ('Ghi lại r33 gốc 64×8 từ backup bằng Safety Layer; verify ACK + readback + diff zero. '
                     'Nếu rollback fail → RECOVERY_REQUIRED, không gửi tiếp.'),
        'stop_condition': STOP_CONDITION_COMMON + ' Nếu mất cả hai kênh ngoài dự kiến hoặc có tiếng lạ, dừng ngay.',
        'notes': ['r33 0x00/0x64 nằm trong allowlist cũ; 0x32 không dùng ở test này.'],
    })

    # ---- Test 2: mixing weight 100 vs 50 -------------------------------
    lane0_50 = routing.patch_r33(r33, 0, 0x32)
    tests.append({
        'id': 'T2_mixing_weight_100_vs_50',
        'order': 2,
        'title': 'Mixing weight 100 vs 50 (một lane r33 block7)',
        'enabled': True,
        'requires_risk_review': False,
        'experimental_required': True,
        'confidence': 'unverified-data (weight % hypothesis)',
        'hypothesis': ('Byte lane r33 là trọng số % (0x64=100%, 0x32=50%). Nếu DSP trộn biên độ tuyến tính, '
                       '50% cho −6.0 dB ở lane đó; nếu là gain dB hoặc luật khác, kết quả sẽ khác.'),
        'baseline': _baseline_info(path, bank, block, 33),
        'expected_result': ('Lane 0 (đề xuất Left) giảm khoảng 6 dB so baseline nếu tuyến tính; các lane khác '
                            'không đổi. Đây là dự đoán theo hypothesis, không phải hằng số đã xác minh.'),
        'exact_byte_diff': {
            'sequential': False,
            'steps': [_step('lane0_100_to_50', 33, r33, lane0_50,
                            'chỉ byte lane0 đổi 0x64 -> 0x32')],
            'note': ('0x32 bị allowlist cũ Client.write_r33 chặn; chỉ thực hiện qua Experimental Mode '
                     'đã review (allow_experimental_values=True trong Safety Layer).'),
        },
        'verification_procedure': [
            'Backup và xác nhận baseline.',
            'Gửi r33 block7 = 32 64 64 64 64 64 64 64 qua Safety Layer Experimental Mode '
            '(allow_experimental_values=True sau review).',
            'Kiểm ACK/echo, readback, diff đúng byte 0 tại 0x108 (block7).',
            'Đo mức lane liên quan so baseline; sau đó rollback baseline.',
        ],
        'measurement_method': ('Đo RMS/peak của kênh liên quan với tín hiệu test cố định; so với baseline '
                               'cùng điều kiện; ghi rõ nếu không quan sát được thay đổi.'),
        'rollback': 'Ghi lại r33 gốc 64×8 từ backup; verify ACK/readback/diff zero.',
        'stop_condition': STOP_CONDITION_COMMON + ' Nếu giá trị 0x32 bị từ chối hoặc gây trạng thái lạ, dừng.',
        'notes': ['Không được nới allowlist của Client.write_r33 mặc định; chỉ SDK Experimental path có kiểm soát.'],
    })

    # ---- Test 3: output gain raw 600, 570, 540, 480 --------------------
    gain_steps = []
    for raw, db in ((570, -3.0), (540, -6.0), (480, -12.0)):
        target = output.patch_r31(r31, 'level', raw)
        gain_steps.append(_step(f'level_{raw}_{db:+.0f}dB', 31, r31, target,
                                f'DCP display hypothesis: {db:.0f} dB'))
    # 600 baseline itself is the reference, included as a no-write measurement note.
    tests.append({
        'id': 'T3_output_gain_600_570_540_480',
        'order': 3,
        'title': 'Output gain raw 600, 570, 540, 480 (r31[2:4] block7)',
        'enabled': True,
        'requires_risk_review': False,
        'experimental_required': True,
        'confidence': 'unverified-peer (ZAC level unit); verified-static (panel raw layout)',
        'hypothesis': ('r31[2:4] u16 LE là mức/gain; công thức hiển thị DCP hypothesis raw*0.1−60 dB: '
                       '600→0 dB, 570→−3 dB, 540→−6 dB, 480→−12 dB. Chưa live-verify trên ZAC/DSP.'),
        'baseline': _baseline_info(path, bank, block, 31),
        'expected_result': ('Mức output H8 giảm tương ứng 0/−3/−6/−12 dB nếu hypothesis tuyến tính dB đúng; '
                            'byte 0,1,4..7 của r31 không đổi.'),
        'exact_byte_diff': {
            'sequential': False,
            'steps': gain_steps,
            'baseline_note': 'raw 600 = 58 02 = 0 dB theo DCP hypothesis (không ghi).',
        },
        'verification_procedure': [
            'Backup toàn Bank04 + metadata.',
            'Lần lượt ghi r31 block7 level = 570 (3a 02), 540 (1c 02), 480 (e0 01); giữa các lần restore 600.',
            'Mỗi lần kiểm ACK/echo, readback, diff chỉ 2 byte tại 0xFA..0xFB trong block7.',
        ],
        'measurement_method': ('Đo mức output bằng loopback/đo điện áp hoặc SPL ở vị trí cố định; '
                               'so dB tương đối với baseline 600; ghi rõ tín hiệu test và tải.'),
        'rollback': 'Ghi lại r31 gốc 0100580200000006 (level 600) từ backup; verify readback/diff zero.',
        'stop_condition': STOP_CONDITION_COMMON + ' Nếu output tăng thay vì giảm hoặc mất kênh khác, dừng.',
        'notes': ['Không suy ra đơn vị dB tuyệt đối cho ZAC chỉ từ DCP.'],
    })

    # ---- Test 4: PEQ 1000 Hz gain 0 dB vs -12 dB ------------------------
    band18_1000 = peq.patch_record(band18, 'freq', 1000)
    band18_1000_m12 = peq.patch_record(band18_1000, 'gain', 480)
    t4_steps = [
        _step('retune_band18_1250_to_1000Hz', 18, band18, band18_1000,
              'setup bắt buộc: H8 không có band đúng 1000 Hz; band18=1250 Hz'),
        _step('band18_gain_600_to_480', 18, band18_1000, band18_1000_m12,
              '0 dB -> -12 dB theo DCP hypothesis (raw 600 -> 480)'),
    ]
    tests.append({
        'id': 'T4_PEQ_1000Hz_gain_0_vs_minus12dB',
        'order': 4,
        'title': 'PEQ 1000 Hz gain 0 dB và −12 dB (band 18, cần retune trước)',
        'enabled': True,
        'requires_risk_review': False,
        'experimental_required': True,
        'confidence': 'unverified-peer (EQ freq/gain semantics)',
        'hypothesis': ('r00..r30 band EQ: freq Hz, gain raw*0.1−60 dB candidate. H8 mode04 KHÔNG có band '
                       'đúng 1000 Hz (band18=1250 Hz, band17=775, band16=800). Chọn band18 và retune về '
                       '1000 Hz trước, rồi so gain 600 (0 dB) với 480 (−12 dB).'),
        'baseline': _baseline_info(path, bank, block, 18),
        'expected_result': ('Sau retune, band18 tạo notch/peak tại đúng 1000 Hz (nếu freq Hz đúng); '
                            'gain 480 tạo suy giảm khoảng −12 dB tại tâm so mức 0 dB. Âm thanh có thể đổi '
                            'do retune trước khi test gain; không được bỏ qua bước setup.'),
        'exact_byte_diff': {
            'sequential': True,
            'steps': t4_steps,
            'risk_note': ('Retune là biến số bổ sung; phải đo lại baseline sau retune trước khi đổi gain. '
                          'Không bịa baseline 1000 Hz vì dữ liệu H8 không có.'),
        },
        'verification_procedure': [
            'Backup; xác nhận band18 baseline = e2 04 58 02 00 00 00 00 (1250 Hz, gain 600, Q 0).',
            'Ghi band18 freq=1000 (e8 03) trước; kiểm readback/diff 2 byte tại offset band18*8=0x90.',
            'Đo đáp tuyến baseline mới tại 1000 Hz (0 dB).',
            'Ghi band18 gain=480 (e0 01); kiểm readback/diff 2 byte; đo lại đáp tuyến quanh 1000 Hz.',
            'Rollback gain 600 rồi rollback freq 1250 (hoặc restore record gốc từ backup).',
        ],
        'measurement_method': ('Sweep log tần số quanh 1000 Hz (ví dụ 500 Hz–2 kHz), đo biên độ; '
                               'xác định mức tại 1000 Hz và điểm −3 dB. Ghi rõ Q hiện tại (band18 Q=0).'),
        'rollback': ('Restore band18 record gốc e2 04 58 02 00 00 00 00 từ backup bằng Safety Layer; '
                     'verify ACK/readback/diff zero.'),
        'stop_condition': STOP_CONDITION_COMMON + ' Nếu retune không quan sát được hoặc gây tiếng lạ, dừng trước khi test gain.',
        'notes': ['Không có baseline 1000 Hz trong preset-mode4; mọi giá trị 1000 Hz là thao tác setup có chủ ý.'],
    })

    # ---- Test 5: Q raw 52 vs 112 ---------------------------------------
    q52 = peq.patch_record(band20, 'q', 52)
    q112 = peq.patch_record(q52, 'q', 112)
    tests.append({
        'id': 'T5_PEQ_Q_52_vs_112',
        'order': 5,
        'title': 'Q factor raw 52 vs 112 (band 20, 2000 Hz)',
        'enabled': True,
        'requires_risk_review': False,
        'experimental_required': True,
        'confidence': 'unverified-data (Q raw scale)',
        'hypothesis': ('Q raw lớn hơn làm bandwidth hẹp hơn quanh tần số tâm. Chọn band20 = freq 2000 Hz, '
                       'gain 600, Q baseline = 112 (0x70); test Q 52 (0x34) vs 112 (0x70), giữ freq/gain.'),
        'baseline': _baseline_info(path, bank, block, 20),
        'expected_result': ('Q=52 cho băng thông rộng hơn (đỉnh/notch rộng hơn) so Q=112 nếu raw Q tăng '
                            'nghĩa là hẹp hơn; tần số tâm và gain giữ nguyên.'),
        'exact_byte_diff': {
            'sequential': True,
            'steps': [
                _step('band20_Q_112_to_52', 20, band20, q52, 'Q raw 0x70 -> 0x34'),
                _step('band20_Q_52_to_112', 20, q52, q112, 'Q raw 0x34 -> 0x70 (trở về baseline)'),
            ],
        },
        'verification_procedure': [
            'Backup; xác nhận band20 baseline = d0 07 58 02 70 00 00 00 (2000 Hz, gain 600, Q=112).',
            'Ghi Q=52 (34 00); kiểm ACK/readback/diff 2 byte tại offset band20*8+4.',
            'Sweep quanh 2000 Hz; ghi lại đáp tuyến.',
            'Ghi Q=112 (70 00) trở lại; sweep lần nữa để so; sau đó verify về baseline.',
        ],
        'measurement_method': ('Sweep log tần số quanh 2000 Hz (ví dụ 1–4 kHz); đo băng thông −3 dB '
                               'hoặc hình dạng đỉnh; giữ nguyên gain/freq và mức input.'),
        'rollback': 'Restore band20 record d0 07 58 02 70 00 00 00 từ backup; verify ACK/readback/diff zero.',
        'stop_condition': STOP_CONDITION_COMMON + ' Nếu thay đổi Q gây mất ổn định/tiếng lạ, dừng và rollback.',
        'notes': ['Band18 baseline Q=0; chọn band20 vì Q baseline đã là 112 để so trực tiếp 52 vs 112.'],
    })

    # ---- Test 6: HPF/LPF frequency, type/slope unchanged ---------------
    hpf120 = crossover.patch_r32(r32, 'hpf_freq', 120)
    lpf8000 = crossover.patch_r32(r32, 'lpf_freq', 8000)
    tests.append({
        'id': 'T6_crossover_HPF_LPF_frequency',
        'order': 6,
        'title': 'HPF/LPF frequency, giữ type/slope (r32 block7)',
        'enabled': True,
        'requires_risk_review': False,
        'experimental_required': True,
        'confidence': 'verified-static (DCP680 layout/labels) / unverified-peer (ZAC semantics & enum labels)',
        'hypothesis': ('r32 = [u16 HPF Hz][u8 type][u8 slope][u16 LPF Hz][u8 type][u8 slope]. '
                       'Baseline H8 3c 00 00 01 80 3e 00 01 = HPF 60 Hz/type0/slope1 + LPF 16000 Hz/type0/slope1. '
                       'DCP680 static labels: type 0=Link_Ril (Linkwitz-Riley); HPF slope 1=12dB/Oct (0=6dB/Oct); '
                       'LPF slope label is mode-dependent (mode field obj+0x840 NOT in record) => undetermined. '
                       'Đổi riêng tần số: HPF 60→120 (78 00), LPF 16000→8000 (40 1f); giữ type/slope.'),
        'baseline': _baseline_info(path, bank, block, 32),
        'expected_result': ('HPF 120 Hz làm suy giảm bắt đầu cao hơn 60 Hz; LPF 8000 Hz làm suy giảm bắt đầu '
                            'thấp hơn 16000 Hz; các byte type/slope (offset 2,3,5,6) giữ nguyên. '
                            'Nếu DCP schema đúng cho ZAC, baseline mang type=Link_Ril và HPF slope=12dB/Oct; '
                            'LPF slope không gán nhãn dB/oct vì thiếu mode field.'),
        'exact_byte_diff': {
            'sequential': False,
            'steps': [
                _step('hpf_60_to_120Hz', 32, r32, hpf120, 'chỉ bytes 0..1 đổi 3c 00 -> 78 00'),
                _step('lpf_16000_to_8000Hz', 32, r32, lpf8000, 'chỉ bytes 4..5 đổi 80 3e -> 40 1f'),
            ],
            'note': ('DCP clamp/sanitize HPF>=1000 strict-lpf<hpf->20000 và HPF slope 7->6 (chỉ HPF) '
                     'KHÔNG chứng minh cho ZAC; baseline H8 HPF=60 Hz hợp lệ theo dữ liệu H8.'),
        },
        'verification_procedure': [
            'Backup; xác nhận r32 baseline 3c 00 00 01 80 3e 00 01.',
            'Ghi HPF=120 (78 00), giữ nguyên 6 byte còn lại; kiểm ACK/readback/diff 2 byte.',
            'Restore HPF=60, rồi ghi LPF=8000 (40 1f); kiểm ACK/readback/diff 2 byte.',
            'Sweep đáp tuyến mỗi lần; xác nhận type/slope không đổi.',
        ],
        'measurement_method': ('Sweep log 10 Hz–20 kHz; xác định tần số cắt −3 dB (hoặc điểm suy giảm tương đối) '
                               'và độ dốc; ghi rõ giới hạn loa/amp/measurement chain.'),
        'rollback': 'Restore r32 gốc 3c 00 00 01 80 3e 00 01 từ backup; verify ACK/readback/diff zero.',
        'stop_condition': STOP_CONDITION_COMMON + ' Nếu mất dải tần ngoài dự kiến hoặc tiếng lạ, dừng và rollback.',
        'notes': ['Chỉ đổi một tần số mỗi lần; không đổi type/slope trong test này.',
                  'DCP labels: type 0=Link_Ril, HPF slope 1=12dB/Oct; LPF slope mode-dependent, mode unknown.',
                  'DCP sanitize chỉ clamp HPF slope 7->6 (không clamp LPF slope 7=OFF, không clamp type).'],
    })

    # ---- Test 7: time alignment raw 0, 10, 20 --------------------------
    t10 = time_alignment.patch_r31_time(r31, 10)
    t20 = time_alignment.patch_r31_time(r31, 20)
    tests.append({
        'id': 'T7_time_alignment_0_10_20',
        'order': 7,
        'title': 'Time alignment r31[4:6] raw 0, 10, 20 (block7)',
        'enabled': True,
        'requires_risk_review': False,
        'experimental_required': True,
        'confidence': 'unverified-peer (DCP680 time formatter verified-static)',
        'hypothesis': ('r31[4:6] u16 LE là delay; DCP680 static (FUN_004b4830) verified: '
                       'raw<100 → raw*0.1 ms; raw>=100 → (raw-100)+10.0 ms = raw−90 ms; '
                       '99→9.9, 100→10.0, 101→11.0, 420→330.0 ms. UI step clamp [0,960] candidate; '
                       'chưa live-verify cho ZAC/DSP.'),
        'baseline': _baseline_info(path, bank, block, 31),
        'expected_result': ('raw 10 làm trễ 1.0 ms, raw 20 làm trễ 2.0 ms nếu hypothesis đúng; '
                            'có thể kiểm tra bằng độ lệch impulse ở 48 kHz (48 mẫu/ms → 48/96 mẫu).'),
        'exact_byte_diff': {
            'sequential': False,
            'steps': [
                _step('time_raw_0_to_10', 31, r31, t10, 'bytes 4..5: 00 00 -> 0a 00'),
                _step('time_raw_0_to_20', 31, r31, t20, 'bytes 4..5: 00 00 -> 14 00'),
            ],
        },
        'verification_procedure': [
            'Backup; xác nhận r31 baseline 0100580200000006 (time raw 0).',
            'Ghi raw 10 (0a 00); kiểm ACK/readback/diff 2 byte tại 0xFC..0xFD.',
            'Đo impulse/MLS; cross-correlation so baseline; kiểm tra cả 48 kHz samples.',
            'Restore raw 0; ghi raw 20 (14 00); đo lại; restore baseline.',
        ],
        'measurement_method': ('Impulse hoặc MLS; cross-correlation với baseline để đo độ trễ mẫu; '
                               '48 kHz → 1 ms = 48 samples. Ghi rõ sample rate và độ phân giải.'),
        'rollback': 'Restore r31 gốc 0100580200000006 từ backup; verify ACK/readback/diff zero.',
        'stop_condition': STOP_CONDITION_COMMON + ' Nếu trễ gây lệch kênh nghiêm trọng/tiếng lạ, dừng và rollback.',
        'notes': ['Đây là hypothesis DCP cho formatter; không khẳng định delay thực của DSP.'],
    })

    # ---- Test 8: polarity candidate r31[1] (gated) ---------------------
    # Task-5 correction: DCP680 static analysis shows r31[1] (obj+0x1e60) is POL
    # (getter 0x4b17a0, setter 0x4afa80, formatter 0x4b4620: 0=Pol+,1=Pol-);
    # r31[6] (obj+0x1e6a) is EQ on/off (getter 0x4afbb0, setter 0x4afaf0), NOT polarity.
    pol = output.patch_r31(r31, 'polarity', 1)
    tests.append({
        'id': 'T8_polarity_candidate_r31_byte1',
        'order': 8,
        'title': 'Polarity candidate r31[1] 0→1 (gated, risk review bắt buộc)',
        'enabled': False,
        'requires_risk_review': True,
        'experimental_required': True,
        'confidence': 'verified-static on DCP680 (POL byte1 layout) / unverified-peer on ZAC',
        'hypothesis': ('Brief ban đầu ghi polarity ở r31[6]; Task-5 static trên DCP680 sửa lại: '
                       'r31[1] (obj+0x1e60) là POL — getter 0x4b17a0, setter 0x4afa80, formatter '
                       '0x4b4620 (0="Pol+", 1="Pol-"), UI family 0xbfe+ch handler 0x4c4e30. '
                       'r31[6] (obj+0x1e6a) là EQ on/off (getter 0x4afbb0, setter 0x4afaf0), KHÔNG phải '
                       'polarity. Vì ZAC chưa live-verify, đây vẫn chỉ là candidate: r31[1] 0→1 '
                       'có thể đảo pha 180° trên ZAC hoặc không.'),
        'baseline': _baseline_info(path, bank, block, 31),
        'expected_result': ('Nếu ZAC cùng semantics: đảo dấu impulse (đảo pha 180°), biên độ/đáp tuyến '
                            'giữ nguyên. Nếu khác: có thể im tiếng hoặc hành vi khác — phải dừng và rollback. '
                            'Chỉ byte 1 của r31 đổi; byte 6 (EQ on/off candidate) không được chạm.'),
        'exact_byte_diff': {
            'sequential': False,
            'steps': [_step('polarity_0_to_1', 31, r31, pol, 'byte 1: 00 -> 01 (POL candidate)')],
            'gate': 'enabled=false; requires_risk_review=true; chỉ chạy sau khi review rủi ro được ký nhận.',
            'risk_note': ('Alternate byte6 (r31[6]) theo DCP static là EQ on/off, KHÔNG phải polarity: '
                          'không dùng byte6 cho thí nghiệm polarity này. Tham khảo tĩnh: byte6 0→1 '
                          'có thể bật/tắt EQ (31 band propagation), không nằm trong test này.'),
        },
        'verification_procedure': [
            'Không chạy nếu chưa hoàn tất risk review checklist bên dưới.',
            'Backup đầy đủ; xác nhận r31 baseline 0100580200000006 (byte1=0, byte6=0).',
            'Ghi r31[1]=1 (record 0101580200000006) qua Safety Layer với experimental + risk ack.',
            'Kiểm ACK/readback/diff byte 1 tại block7 offset 0xF9 (không đổi byte 6/7).',
            'Đo impulse ở mức nhỏ, kiểm tra dấu/DC/clipping; nếu bất thường dừng ngay và rollback.',
        ],
        'measurement_method': ('Impulse/step ở mức an toàn; so dấu waveform (cross-correlation âm) với baseline; '
                               'kiểm tra DC offset, biên độ, clipping và mọi kênh khác.'),
        'rollback': 'Restore r31 gốc 0100580200000006 (byte1=0) từ backup; verify ACK/readback/diff zero.',
        'stop_condition': ('Dừng ngay nếu có DC/offset/clipping/bảo vệ loa/tiếng lạ, im tiếng, hoặc bất kỳ '
                           'thay đổi ngoài dự kiến; không retry; rollback. ' + STOP_CONDITION_COMMON),
        'risk_review_checklist': [
            'Xác nhận r31[1] mới là POL candidate theo DCP static (r31[6] là EQ on/off, không dùng); '
            'ZAC chưa live-verify nên chấp nhận rủi ro hành vi khác.',
            'Có backup SHA-256 và phương án rollback đã diễn tập trên Mock.',
            'Dùng tín hiệu nhỏ, không tải công suất lớn; có người quan sát nghe/đo.',
            'Chuẩn bị dừng khẩn cấp và không gửi lệnh khác trong lúc test.',
            'Ghi lại mức input/output, thiết bị đo, thời điểm, người thực hiện.',
        ],
        'notes': ['Mặc định enabled=false; test này bị loại khỏi dry-run tự động.',
                  'Correction vs brief: polarity = r31[1]; r31[6] = EQ on/off candidate.'],
    })

    plan = {
        'schema': 'zac009-experimental-test-plan-v1',
        'status': 'PREPARATION_ONLY_NOT_EXECUTED',
        'disclaimer': DISCLAIMER,
        'baseline_file': str(path),
        'baseline_bank_sha256': sha256(bank),
        'baseline_block_index': BLOCK_INDEX,
        'baseline_block_sha256': sha256(block),
        'baseline_note': ('Dữ liệu thật từ preset-mode4/bank-04.bin (mode 04, H8=block7 0-based). '
                          'Không có kết quả live nào được tạo.'),
        'tests': tests,
    }
    validate_plan(plan)
    return plan


def validate_plan(plan):
    """Validate structure, ordering and exact-diff arithmetic."""
    if plan.get('status') != 'PREPARATION_ONLY_NOT_EXECUTED':
        raise ValueError('plan must be marked PREPARATION_ONLY_NOT_EXECUTED')
    tests = plan.get('tests')
    if not isinstance(tests, list) or len(tests) != 8:
        raise ValueError('plan must contain exactly 8 tests')
    for expected_order, test in enumerate(tests, start=1):
        if test.get('order') != expected_order:
            raise ValueError(f'test order mismatch at {expected_order}')
        for section in REQUIRED_SECTIONS:
            if section not in test or not test[section]:
                raise ValueError(f'{test.get("id")}: missing section {section}')
        baseline = test['baseline']
        for key in ('record_hex', 'record_sha256', 'block_sha256', 'bank_sha256', 'record_index'):
            if not baseline.get(key):
                raise ValueError(f'{test["id"]}: baseline missing {key}')
        if sha256(bytes.fromhex(baseline['record_hex'])) != baseline['record_sha256']:
            raise ValueError(f'{test["id"]}: baseline record SHA mismatch')
        if sha256(bytes.fromhex(baseline['block_hex'])) != baseline['block_sha256']:
            raise ValueError(f'{test["id"]}: baseline block SHA mismatch')
        steps = test['exact_byte_diff'].get('steps')
        if not steps:
            raise ValueError(f'{test["id"]}: no exact byte diff steps')
        for step in steps:
            a = bytes.fromhex(step['from_record_hex'])
            b = bytes.fromhex(step['to_record_hex'])
            if len(a) != 8 or len(b) != 8:
                raise ValueError(f'{test["id"]}: step record must be 8 bytes')
            actual = [{'record_offset': i, 'before_hex': f'{x:02x}', 'after_hex': f'{y:02x}'}
                      for i, (x, y) in enumerate(zip(a, b)) if x != y]
            if actual != step['bytes_diff']:
                raise ValueError(f'{test["id"]}: exact byte diff mismatch for {step["label"]}')
        if test['id'] == 'T8_polarity_candidate_r31_byte1':
            if test['enabled'] is not False or test['requires_risk_review'] is not True:
                raise ValueError('T8 polarity test must be disabled and require risk review')
            # Task-5 correction: polarity is byte 1 (record 01 01 58 02 00 00 00 06).
            if test['exact_byte_diff']['steps'][0]['to_record_hex'] != '0101580200000006':
                raise ValueError('T8 polarity candidate must toggle r31 byte 1')
    # Baseline records must match the shared baseline block.
    block = bytes.fromhex(plan['tests'][0]['baseline']['block_hex'])
    if sha256(block) != plan['baseline_block_sha256']:
        raise ValueError('shared baseline block SHA mismatch')
    return True
