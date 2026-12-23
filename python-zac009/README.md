# ZAC009 — thư viện/CLI chỉ đọc

Python 3.10+, chỉ dùng thư viện chuẩn. `zac009.frame`, `zac009.client`, `zac009.export` và `zac009.analysis` tách khỏi lớp truyền Linux. Thêm thư mục dự án vào `PYTHONPATH` hoặc chạy từ thư mục này; không cần cài gói.

Phạm vi: chỉ `A2/09/04` và các block RAM hiện hành đã đối chiếu tĩnh của `A2/03`, `A2/04` với offset 9 = `77`, slot = 0. Không có đường gửi khung tùy ý qua CLI/API client, không truy vấn preset lưu, không CC/handshake, ghi/apply/save/update, retry hoặc quét địa chỉ. Codec thuần và lớp vận chuyển là primitive riêng, không phải API chính sách; dùng `ReadOnlyClient` cho I/O.

Chủ thiết bị báo `A2/09/04` trả `MLPH-EV1.03` khớp fixture tĩnh. Không có một giao dịch HID thật nào trong lần triển khai này. Tất cả trả lời bank trong test là dữ liệu tổng hợp, không phải capture. Phiên bản đúng là điều kiện cần (không phải chứng thực thiết bị hay bảo đảm mọi unit cùng phiên bản có cùng firmware).

## Dùng ngoại tuyến / bàn giao vận hành

    python3 -m unittest discover -s tests -v
    python3 -m zac009 --help
    python3 -m zac009 analyze ./export-01 --output ./records.json
    python3 -m zac009 analyze ./export-01 --firmware ../input/flash_64k.bin --output ./records-vs-static.json
    python3 -m zac009 inspect ./export-01 --firmware ../input/flash_64k.bin
    python3 -m zac009 inspect ./export-01 --firmware ../input/flash_64k.bin --format json --output ./dsp.json

Chỉ cho người điều phối sau kiểm tra thiết bị độc lập; các ví dụ sau thực sự gửi HID nếu chạy:

    python3 -m zac009 version --serial SERIAL-CHÍNH-XÁC
    python3 -m zac009 export --serial SERIAL-CHÍNH-XÁC --address 01 --timeout 1 ./export-01

Bỏ `--serial` chỉ khi có đúng một match. `--address` là đúng một byte hex đã biết; mặc định `01` từ startup/fixture, không suy ra địa chỉ thực tế trên máy khác. Linux chọn `/sys/class/hidraw` theo VID/PID `0483:5750`, `bcdDevice=0200`, `Audio_Equipment`, interface 00, descriptor USB device/config (bao gồm interrupt IN `82`, OUT `01`) và report descriptor 33 byte so sánh từng byte. `--serial` so khớp chính xác. Đường node được tra lại khi mở; không chọn đại khi trùng. Cần quyền đọc/ghi node cho báo cáo Output qua interrupt; không thực hiện GET_REPORT/SET_REPORT, firmware write hay ghi cấu hình. Đóng phần mềm của hãng và mọi client khác trước khi chạy. `flock` chỉ phối hợp chương trình cùng tuân thủ, không chặn chương trình ngoài.

    from zac009 import ReadOnlyClient
    from zac009.hidraw import Hidraw

    with Hidraw(serial='SERIAL-CHÍNH-XÁC') as hid:
        reader = ReadOnlyClient(hid, address=0x01, timeout=1)
        assert reader.read_version() == b'MLPH-EV1.03'
        block = reader.read_block(0x03, 0)  # bytes; chưa gán ngữ nghĩa DSP

Mỗi giao dịch dùng chung một deadline monotonic cho gửi và nhận; 0,05–10 giây/giao dịch, một yêu cầu đang chờ, không resync, không nuốt frame lạ, không retry. Phản hồi phải là `53`, echo đúng cả byte 5–11, length cố định, XOR/terminator đúng, report cuối chỉ padding zero. Linux đọc đúng 64 byte dữ liệu không Report ID (buffer I/O 65 để phát hiện report dài sai); chỉ `os.write` được thêm byte 0 giả ở đầu. Nếu syscall đang nằm trong kernel khi hết hạn, không thể hủy/tuyên bố chưa gửi; worker giữ fd cho tới khi syscall xong, caller hết chờ theo deadline, phiên bị khóa và không gửi tiếp. Khi có lỗi, đóng transport; không chia sẻ phiên với phần mềm khác. Lỗi thời hạn/định dạng cũng có thể là kết quả của traffic đồng thời hoặc ngắt kết nối.

## Export / phân tích

`export` tạo thư mục mới (parent đã tồn tại), không ghi đè. Bản đầy đủ: `bank-03.bin` 1.440 byte, `bank-04.bin` 2.960 byte, `all-banks.bin` 4.400 byte. Đây là byte payload đúng như client nhận và kiểm, không có header/padding và không đổi endian. `manifest.json` ghi nguồn, USB identity cho CLI live, kết quả phiên bản, địa chỉ, slot, bằng chứng tĩnh, cỡ và SHA-256 từng file/block, offset logic/offset file/VA RAM, `complete`, và `failed` / `not_attempted`. Nếu lỗi, chỉ nối block đã kiểm theo thứ tự: không đệm các vùng thiếu, không hợp thức hóa fragment. CLI trả 1 nếu export không đầy đủ; lỗi tra hoặc mở thiết bị chưa phải giao dịch và không tạo manifest. Không phải snapshot nguyên tử: RAM có thể thay đổi giữa các yêu cầu.

`analyze` không mở USB. Kiểm byte theo metadata và hash (kiểm nhất quán, không xác thực nguồn), rồi trình bày từng lát 8 byte, cả record cuối; không suy ra rằng mọi record được firmware gửi xuống DSP. `--firmware` tùy chọn: chỉ nhận bản 64 KiB khớp SHA-256 đã ghim, không thực thi ảnh. So sánh byte với template fallback từ bảng con trỏ đã chứng minh; khác biệt không có nghĩa preset hỏng và trùng không chứng minh trạng thái startup/EEPROM. Mọi cách gán gain/mute/EQ/crossover/delay/routing vẫn là ứng viên chưa xác minh; công cụ không gán các nhãn đó.

`inspect` chỉ đọc export có sẵn và dùng đúng bộ kiểm manifest/hash của `analyze`. Chế độ text mặc định; JSON schema `zac009-dsp-inspector-v1` có byte gốc, offset trong record/khối/file, VA RAM và flash, cách đọc số nguyên, độ tin cậy ngữ nghĩa và địa chỉ bằng chứng. `EQ-like`, `crossover-like` và `routing/mixing-like` là giả thuyết theo cấu trúc trên đúng target; không quy đổi đơn vị, polarity hay enum. `predicted_payload_hex_if_applied` là dự đoán payload USART2 từ phân tích tĩnh, không phải capture hay yêu cầu gửi. Không cần kết nối thiết bị để chạy.

Export thiếu nhưng nhất quán vẫn đọc được (exit 0, `complete: false`); block `failed`/`not_attempted` có runtime `null`, không thay bằng zero hay template. Có flash thì template của block thiếu vẫn hiển thị riêng. Lỗi kiểm tra trả exit 1. `--output` chỉ tạo file mới ngoài thư mục export; không dùng tùy chọn này nếu muốn in stdout.

Đối chiếu lệnh, biên khối, chiều dài và địa chỉ lệnh: xem `EVIDENCE.md`.
