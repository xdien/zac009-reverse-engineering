"""Independent workspace verification and target report generator (offline only)."""
import argparse
import json
from collections import Counter
from hashlib import sha256
from pathlib import Path
from struct import unpack_from


def sha(data):
    return sha256(data).hexdigest()


def verify(root, doc):
    export = root / 'python-zac009/export-01'
    flash = (root / 'input/flash_64k.bin').read_bytes()
    manifest = (export / 'manifest.json').read_bytes()
    listing = (root / 'verified-run/evidence/listing.tsv').read_bytes()
    assert sha(flash) == doc['static_firmware_sha256']
    assert sha(manifest) == doc['manifest_sha256']
    assert sha(listing) == doc['evidence']['listing_sha256']
    prior = json.loads((root / 'python-zac009/export-01-records.json').read_bytes())
    assert doc['complete'] and prior['complete']
    all_raw = (export / 'all-banks.bin').read_bytes()
    meta = json.loads(manifest)
    assert sha(all_raw) == meta['aggregate']['sha256']
    checked = 0
    for g, count, stride, base in [('03', 5, 288, 0x20000806), ('04', 10, 296, 0x20000DA6)]:
        bank = (export / f'bank-{g}.bin').read_bytes()
        assert sha(bank) == meta['banks'][g]['sha256'] and len(bank) == count * stride
        blocks = doc['banks'][g]['blocks']
        assert len(blocks) == count
        for i, block in enumerate(blocks):
            ptr = (0x843C if i == 0 else 0x8440) if g == '03' else 0x8454 + 4*i
            flash_va, = unpack_from('<I', flash, ptr)
            assert len(block['records']) == stride // 8
            assert block['index'] == i and block['status'] == 'ok'
            assert block['live_ram_address'] == base + stride*i
            for r, item in enumerate(block['records']):
                offset = stride*i + 8*r
                agg_offset = offset + (1440 if g == '04' else 0)
                current = bank[offset:offset+8]
                at = flash_va - 0x08000000 + 8*r
                fallback = flash[at:at+8]
                assert item['record'] == r and item['packed_bank_offset'] == offset
                assert item['packed_aggregate_offset'] == agg_offset
                assert current == all_raw[agg_offset:agg_offset+8] == bytes.fromhex(item['runtime_hex'])
                assert fallback.hex() == item['template_hex']
                assert int(item['template_address'], 16) == flash_va + 8*r
                assert int(item['ram_address'], 16) == base + offset
                assert item['differing_byte_offsets'] == [j for j in range(8) if current[j] != fallback[j]]
                earlier = prior['banks'][g]['blocks'][i]['records'][r]
                assert (item['runtime_hex'], item['template_hex']) == (earlier['hex'], earlier['default_hex'])
                forwarded = g == '04' and r < 36
                assert item['usart2']['predicted_payload_hex_if_applied'] == (current.hex() if forwarded else None)
                for field in item['fields']:
                    start = field['offset']
                    end = start + field['size']
                    assert field['runtime_hex'] == current[start:end].hex()
                    assert field['template_hex'] == fallback[start:end].hex()
                    assert field['usart2_frame_offset'] == (12 + start if forwarded else None)
                    for key, raw in [('runtime', current), ('template', fallback)]:
                        chunk = raw[start:end]
                        expected = chunk.hex() if field['encoding'] == 'bytes' else int.from_bytes(chunk, 'little')
                        assert field[key + '_value'] == expected
                checked += 1
    return checked


def report(doc, checked):
    groups = {g: [b['records'] for b in bank['blocks']] for g, bank in doc['banks'].items()}
    src = 'runtime_hex'
    ref = 'template_hex'
    n04 = len(groups['04'])

    def u16(r, key, offset):
        return unpack_from('<H', bytes.fromhex(r[key]), offset)[0]

    def eq_values(key, offset):
        return [u16(r, key, offset) for b in groups['04'] for r in b[:31]]

    gain = Counter(eq_values(src, 2))
    q = Counter(eq_values(src, 4))
    tfreq = [u16(r, ref, 0) for r in groups['04'][0][:31]]
    freq_diffs = doc['summary']['frequency_slot_differences']
    eq03 = [r for b in groups['03'] for r in b[:31]]
    assert all([u16(r, ref, 0) for r in b[:31]] == tfreq for b in groups['04'] + groups['03'])
    assert Counter(eq_values(ref, 2)) == {600: 310}
    assert Counter(eq_values(ref, 4)) == {52: 310}
    assert all((u16(r, ref, 2), u16(r, ref, 4)) == (600, 52) for r in eq03)
    assert all(r[k].endswith('0000') for b in groups['04'] for r in b[:31] for k in [src, ref])
    routing = {k: [tuple(i for i, v in enumerate(bytes.fromhex(b[33][k])) if v != 0)
                   for b in groups['04']] for k in (src, ref)}
    for b in groups['04']:
        for k in (src, ref):
            assert set(bytes.fromhex(b[33][k])) <= {0, 100}
    total04 = lambda k: sum(b[k] for b in doc['banks']['04']['blocks'])
    cw = lambda n: ', '.join(map(str, n))
    lines = [
        'ZAC-009 / MLPH-EV1.03 — báo cáo DSP ngoại tuyến, snapshot export-01',
        '',
        'Phạm vi và nguồn',
        '  Slot 0, 0483:5750 / Audio_Equipment theo manifest do chủ thiết bị thu. Đây là ảnh RAM được đọc theo từng block, không phải snapshot nguyên tử, EEPROM, hay đo tín hiệu âm thanh.',
        f"  Manifest SHA-256: {doc['manifest_sha256']}",
        f"  Flash gốc SHA-256: {doc['static_firmware_sha256']}",
        f"  Ghidra listing SHA-256: {doc['evidence']['listing_sha256']}",
        f'  Kiểm độc lập {checked} record: từng byte khớp file bank, aggregate, template theo literal trong flash và JSON analyze trước đó. Báo cáo này không truy cập thiết bị.',
        '  Nguồn dấu vết: verified-run/evidence/listing.tsv và decompiled/ (ưu tiên listing); đối chiếu security-deliverables/{firmware_report.md,memory_map.md,protocol.md} và python-zac009/EVIDENCE.md.',
        '  Cao = byte/hành vi thấy trực tiếp; vừa = vai trò suy luận trên riêng ZAC-009; thấp = ứng viên; chưa rõ = không có căn cứ gán. Giá trị bên dưới là mã thô, không phải đơn vị âm học.',
        '',
        '1. Kiểm kê byte và địa chỉ',
        '  04/i: 37 record × 8 byte; VA 0x20000DA6 + 0x128*i + 8*r, i=0…9. 03/i: 36 × 8; VA 0x20000806 + 0x120*i + 8*r, i=0…4.',
        '  Nhánh đọc live: 0x08008082–0x080080D2 (03), 0x080081E8–0x08008244 (04). Fallback: 0x08008100–0x0800811A và 0x08008286–0x0800831C; đây không phải byte runtime của preset.',
        '  Bank / i    RAM          fallback     record khác / byte khác',
    ]
    for g, bank in doc['banks'].items():
        for b in bank['blocks']:
            lines.append(f"  {g} / {b['index']}       0x{b['live_ram_address']:08X}   {b['static_reference']['address']}   {b['differing_records']:3} / {b['differing_bytes']:3}")
    lines += [
        f"  Bank 04: {total04('differing_records')}/370 record khác, {total04('differing_bytes')}/2960 byte khác so với fallback.",
        f"  Bank 03: {doc['summary']['bank03_observed_zero_bytes']}/{doc['summary']['bank03_observed_bytes']} byte runtime là 00, cả 5 block. Fallback khác 35/36 record và 162/288 byte mỗi block; chỉ r33 trùng zero. Các mẫu 03 có cùng grid EQ-like và r32 có hai mã 20/20000 với aux 00 00; không thay template vào runtime. Mẫu r31 khác +6..7 giữa i=0 (C2 01) và i=1…4 (58 02).",
        '  Không kết luận bank 03 không có chức năng hay các cổng vào bị mute: chưa nối được các byte 03 tới khâu xử lý âm thanh.',
        '',
        '2. Bank 04 r00…30: EQ-like [vừa]',
        '  +0 u16le là ứng viên mã tần số [vừa]: 31 điểm tăng theo grid gần log trong cả 10 mẫu 04 và 5 mẫu 03; 306/310 vị trí runtime khớp slot trong flash. Grid template:',
        '    ' + cw(tfreq),
        '  Ngoại lệ theo slot (output, record, fallback → runtime): ' + '; '.join(
            f"{x['output']}, {x['record']}, {x['template']} → {x['runtime']}" for x in freq_diffs) + '.',
        '  r24 ở output 6/7 nhỏ hơn cả r23 và r22; không sắp thứ tự các record rồi gán lại band. Dạng này cũng phù hợp grid mặc định có thể chỉnh từng slot, không phải bộ band bị khóa. Chưa có phép quy đổi sang Hz trên đúng target.',
        f'  +2 u16le là ứng viên gain theo band [vừa]: fallback 600 ở 310/310; runtime {gain[600]}/310 bằng 600, {sum(v for k,v in gain.items() if k < 600)} dưới và {sum(v for k,v in gain.items() if k > 600)} trên, min–max {min(gain)}–{max(gain)}. 600 là mốc template, không chứng minh 0 dB hoặc neutrality; không áp scale ×10 của r31 vào EQ.',
        f'  +4 đọc thử u16le: runtime {dict(q)}; fallback 52 ở 310/310; phần byte cao đều 00, +6/+7 cũng 00 ở cả hai nguồn. Q/bandwidth [thấp], có thể là một mã 8 bit kèm byte cờ/padding cố định, tham số shape hay một tham số chế độ. Không đủ biến thiên để xác định Q, bandwidth, hệ số scale hoặc ánh xạ mode.',
        '  Ma trận mã +2 runtime theo slot (các cột là output logic; mã +4 đều 112):',
        '  r   F_flash | ' + ' '.join(f'{i:>4}' for i in range(n04)),
    ]
    for r in range(31):
        lines.append(f'  {r:02}  {tfreq[r]:7} | ' + ' '.join(f'{u16(b[r], src, 2):4}' for b in groups['04']))
    lines += [
        '',
        '3. Bank 04 r31…36: mã và ngoại lệ',
        '  Các dòng dưới là byte gốc runtime / fallback. r31…35: payload USART2 dự đoán = đúng 8 byte runtime; r36 không được phát trên đường đã truy. Offset đầu record: r31 +0xF8, r32 +0x100, r33 +0x108, r34 +0x110, r35 +0x118, r36 +0x120.',
        '  i   r    runtime          / fallback',
    ]
    for i, b in enumerate(groups['04']):
        for r in b[31:]:
            lines.append(f"  {i}  {r['record']:2}    {r[src]} / {r[ref]}")
    lines += [
        '',
        '  r31 +2 [cao cho mã điều khiển, vừa cho level-like]: 600 ở cả 10 runtime và 10 fallback. Byte +0 khác fallback tại ' + cw([i for i, b in enumerate(groups['04']) if b[31][src][:2] != b[31][ref][:2]]) + '; byte +6 khác riêng output 0. +0/+6 là ứng viên toggle độc lập; không biết mute, phase, bypass hay cờ khác.',
        '  r32 [vừa], dạng hai nửa 4 byte như cặp cạnh crossover (HPF/LPF là ứng viên). +0 và +4 u16le; +2,+3 và +6,+7 là aux. Các cặp (thấp, cao) runtime:',
        '    ' + '; '.join(f'{i}: {u16(b[32], src, 0)}/{u16(b[32], src, 4)}' for i, b in enumerate(groups['04'])) + '. Fallback 20/20000 ở cả 10; runtime +4 khác cả 10, +0 khác ở 5/6/7.',
        '  Aux của từng nửa 04 runtime và fallback đều 00 01; 03 fallback cùng vị trí là 00 00. Chưa phân giải byte nào là filter type, slope, bypass, enable hoặc là một mã gộp/reserved; hai layout so sánh không chứng minh enum hay polarity. Không gọi 100/16000 là cutoff đo được.',
        '  r33 [vừa] giống vector routing/mix, mỗi lane u8 [thấp về nghĩa]. 0 và 100 là các mã quan sát, KHÔNG phải phần trăm, không chứng minh số cổng vào hay tên lane. Vị trí byte khác zero theo output:',
    ]
    for i, (live, fall) in enumerate(zip(routing[src], routing[ref])):
        lines.append(f'    {i}: [{cw(live)}] / [{cw(fall)}]')
    lines += [
        f"  Fallback {sum(len(x)==1 for x in routing[ref])}/10 có một lane khác 0, nhưng runtime {sum(len(x)==1 for x in routing[src])}/10: {dict(sorted(Counter(map(len, routing[src])).items()))} (số lane khác 0 → số output). Runtime output 9 có cả 8 lane bằng 100. Loại cách đọc 'mọi output chỉ chọn đúng một nguồn' theo giả thuyết lane trực tiếp; dữ liệu phù hợp mask, hệ số mix hoặc bảng gán khác.",
        '  r34: byte +0 thay đổi theo output (không phải ID duy nhất), phần đuôi 00 38 00 F4 01 01 00 không đổi giữa các output và hai nguồn. r35: fallback A4 01 38 00 F4 01 00 00; runtime chỉ output 8/9 đổi sang 00 00 01 00 00 00 00 01 (đổi offset ' + cw(groups['04'][8][35]['differing_byte_offsets']) + '). Đây có thể là cấu hình bổ sung, liên kết hoặc nhiều tham số; không gán delay, pha, limiter hay enum. Các số lặp 56/500 khi đọc u16le không đủ chứng minh nghĩa.',
        '  r36: runtime 8 byte zero cả 10, fallback bảy byte 20 rồi 00 cả 10. Dạng giống trường text được đệm bằng dấu cách, nhưng chưa tìm thấy consumer text hoặc chứng minh đó là tên/label. Full block có nó; không có payload USART2 cho record này trên các đường normal đã truy.',
        '',
        '4. Đường phát và xử lý cục bộ [cao cho hành vi mã]',
        '  0x080098EC: 0x080098FC–0x08009906 bỏ nhóm 01/02/03 trước khi phát. Ví dụ call-site 03: 0x080081BA, 0x0800A2F4, 0x0800A32C; không chứng minh có phát hay bank 03 là input EQ đang hoạt động.',
        '  04: 0x08009986–0x0800999A tính VA như trên (literal 0x080099FC) và LDRB từng byte +0…+7. 0x080099BE–0x080099CA phát nguyên byte, không đổi endian, làm tròn, clamp hoặc tách bit. Field offset k của record nằm tại byte 12+k trên USART2. Không có nhánh riêng tại serializer cho r31, r32/33 hoặc output 8/9.',
        f"  Ví dụ 04/6/24 tại {groups['04'][6][24]['ram_address']}: {groups['04'][6][24][src]} là payload dự đoán, không phải {groups['04'][6][24][ref]} của fallback tại {groups['04'][6][24]['template_address']}.",
        '  Khung 24 byte (offset từ 0): sync 0…3 = 5A 5A 5A EE; 4…6 = 51 01 03; 7…9 = group, block, record; 10 = byte RAM 0x200001C1; 11 = 08; 12…19 = payload; 20/21 lặp block/record; 22 = XOR byte 4…21; 23 = AA. Header/tail: 0x0800990E–0x08009966, 0x080099CC–0x080099E8. 0x08009A4C → 0x08009E64 (store tại 0x08009E68), literal 0x08009A6C = USART2 0x40004400, DR +4, đợi cờ 0x40 rồi vòng chờ 0x0800618A; không phải xử lý delay âm thanh.',
        '  0x080089E0–0x08008A54 bulk: 0x200001C1=1, lưu và zero byte 0x200019E6; gửi 09/0/1 rồi 09/0/0; call-site 0x08008A24 lặp 10 × 36 = 360 record 04 (2.880 byte payload); khôi phục byte global, gửi lại 09/0/1 và xóa cờ header. Cùng giới hạn r<36 ở apply 0x080084C4 và nhánh nhiều record 0x0800A430. Nhánh gửi đơn 0x0800A46C/0x0800A4B0 chỉ sau kiểm r!=36 tại 0x0800A412–0x0800A414, sau sao chép ở 0x0800A3F4–0x0800A410. Serializer không tự loại r36; kết luận giới hạn ở caller đã truy. 0x0800C2EA phát lại theo bộ ba đã lưu, không tính trường DSP.',
        '  0x080073F8 xử lý lưu/đọc nguyên khối hoặc 8 byte theo record, 0x0800739C gọi bulk sau load preset. Đọc slot 0 đã thu đi nhánh lấy RAM, không phải apply. Các VA thao tác ở trên chỉ là dấu vết đọc tĩnh; không thao tác thiết bị.',
        '  r31 là ngoại lệ ở caller, không ở serializer: 0x0800AC74–0x0800AC90 lấy byte unsigned ×10 rồi ghi halfword tại bank block+0xFA và gửi r31; 0x0800B334–0x0800B360 ghi tương tự hai output 4/5 (VA 0x20001340/0x20001468). 0x0800AB7A–0x0800AB92 tăng bước 1 chỉ khi <600, 0x0800AC28–0x0800AC32 giảm bước 1 khi khác 0. Nhánh ×10 riêng không clamp 600; 0…2550 là bound toán học cho byte đầu vào nhánh đó, không phải dải vận hành hay volume DSP.',
        '  Nhánh đọc 0x0800ADAC–0x0800ADB8 dùng u16 /10 lấy byte thấp; 0x0800B04A–0x0800B060 đọc cặp qua giá trị output 4, chia /10 và phát 2 byte. Đích này là USART1 (0x08009A70, base 0x40013800), KHÔNG phải USART2: 600 đọc lại thành mã 60 ở nhánh này, nhưng payload USART2 +2/+3 vẫn 58 02. Đây là encoding của đường điều khiển cục bộ, không phải hệ số âm lượng vật lý.',
        '  0x08008E94–0x08008E9A gửi 04/0/31 khi khởi tạo, kiểm 0x200001C0 tại 0x08008F0C rồi bulk qua thunk 0x08006BC0 tại 0x08008F30. RX 0x08009C30 nhận khung peer riêng, bắt đầu sau 3 byte 7F, lấy trạng thái/marker 5A; không đọc lại nội dung EQ. 0x0800A968–0x0800A9B4 và nhánh phụ 0x0800A9D4 giữ bảng 0x32 byte khác ở 0x200019A6 và phát r31 cho 0…5, không ghép bảng vào payload 04 (reload 0x08006E04–0x08006E10).',
        '  Global 09 nằm ngoài snapshot. 0x0800999C–0x080099B8: đọc từ 0x200019D8 + 8*r; 09/r1 +0 (RAM 0x200019E0) bị ép 00 nếu +0x0E (r1 +6) bằng 0; bản thân +6 cũng là byte trong payload. 09/r0 +0 còn được mirror sang 0x200001D7. 0x0800A602–0x0800A62A / 0x0800A0C0–0x0800A154 xử lý mode nguồn riêng: case 2 set PB9 ở 0x0800A102, các case khác clear, có gửi 09/r0 và 09/r1. Đây là GPIO/transport gating đã chứng minh, không phải giải mã r33, tên cổng, hoặc polarity mute âm thanh.',
        '',
        '5. Chưa xác định và vì sao',
        '  Không có ảnh firmware của peer, capture USART2 đồng thời, đối chiếu từng thay đổi từ UI hay đo đáp tuyến. MCU chủ yếu chuyển byte, lưu/đọc và lên lịch; không thấy tính EQ/crossover, chuyển dB, áp delay hoặc đảo phase trên các consumer đã truy. EQ gain, Q, loại/dốc lọc và gán lane chưa thể chốt. Mute có thể là gate global, một cờ output, hoặc chức năng peer khác; zero cưỡng bức chỉ chứng minh điều kiện trên byte, không chứng minh im lặng. Không xác định bit phase hay vị trí/đơn vị delay từ snapshot này. Không dùng dữ liệu sibling.',
        '  Cần bằng chứng target bổ sung đã có từ phía chủ thiết bị (ví dụ cặp snapshot có nhãn UI đã lưu, capture peer hay tài liệu nền DSP) để phân biệt các ứng viên. Không thu thêm dữ liệu hoặc thử cấu hình trong lần phân tích này.',
        '',
        '  Chi tiết từng byte, field, offset, mức tin cậy và dự đoán payload: export-01-dsp.json; view đầy đủ: export-01-dsp.txt.',
    ]
    return '\n'.join(lines) + '\n'


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('workspace', type=Path)
    p.add_argument('inspector_json', type=Path)
    p.add_argument('report', type=Path)
    args = p.parse_args()
    doc = json.loads(args.inspector_json.read_bytes())
    checked = verify(args.workspace, doc)
    text = report(doc, checked)
    with args.report.open('x', encoding='utf-8') as stream:
        stream.write(text)
    print(f'Verified {checked} records against original banks, aggregate, flash, prior analyzer and inspector field/payload mappings.')
    print(args.report.resolve())


if __name__ == '__main__':
    main()
