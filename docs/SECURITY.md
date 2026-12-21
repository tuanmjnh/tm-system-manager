# Chính sách bảo mật

Cập nhật lần cuối: 20 tháng 12 năm 2026

## 1. Phạm vi

Chính sách này mô tả cách **TM GPUI Desktop** xử lý dữ liệu và bảo vệ ứng dụng. Ứng dụng chạy cục bộ, không có máy chủ riêng và không tạo tài khoản người dùng trực tuyến.

## 2. Dữ liệu được lưu trên thiết bị

Ứng dụng chỉ ghi các tệp sau vào thư mục dữ liệu ứng dụng do hệ điều hành quản lý:

- `settings.json` — cài đặt giao diện, bảo mật và lưu trữ.
- `downloads.json` — lịch sử tải xuống để khôi phục sau khi khởi động lại.
- Nhật ký ứng dụng, bộ nhớ đệm và tệp tạm.

Trên Windows, thư mục cấu hình nằm ở `%APPDATA%\TM\GPUI Desktop Template\config` và dữ liệu nằm ở `%LOCALAPPDATA%\TM\GPUI Desktop Template`. macOS và Linux dùng thư mục chuẩn tương ứng của hệ điều hành.

Ứng dụng **không** thu thập dữ liệu cá nhân, không dùng số liệu thống kê hay quảng cáo, và không tự động gửi tệp đến nơi khác.

## 3. Dọn dẹp an toàn

Tính năng dọn dẹp chỉ được phép xóa trong thư mục `cache` và `temp`. Cấu hình, dữ liệu, cơ sở dữ liệu, nhật ký và tải xuống bị loại trừ. Ứng dụng bỏ qua liên kết tượng trưng và kiểm tra danh sách cho phép trước khi xóa.

## 4. Tải xuống

- Chỉ chấp nhận địa chỉ **HTTPS**.
- Giới hạn số lượt tải đồng thời và số lần thử lại.
- Làm sạch tên tệp trước khi lưu.
- Ghi vào tệp `.part`, kiểm tra SHA-256 nếu có, rồi đổi tên nguyên tử khi hoàn tất.

## 5. Cập nhật

- Gói cập nhật và tệp đính kèm phải có chữ ký **Ed25519** hợp lệ.
- Ứng dụng kiểm tra kênh phát hành, nền tảng, kiến trúc, tỷ lệ người nhận và chống hạ cấp phiên bản.
- Việc cài đặt do trình cài đặt của hệ điều hành thực hiện. Ứng dụng chỉ khởi động lại sau khi cài đặt thành công.
- Khóa riêng tư dùng để ký không nằm trong mã nguồn công khai hoặc trong tệp thực thi.

## 6. Giao diện và kết xuất

Giao diện được kết xuất trực tiếp bằng **GPUI 0.3** với tăng tốc GPU và không sử dụng WebView hay trình duyệt nhúng.

## 7. Giới hạn đã biết

- Các tệp cấu hình và nhật ký trên đĩa không được mã hóa; quyền bảo vệ dựa vào tài khoản người dùng của hệ điều hành.
- Kết nối HTTPS dùng kho chứng chỉ tin cậy của hệ điều hành.
- Ứng dụng không quét mã độc cho tệp do người dùng tải về.

## 8. Báo cáo lỗ hổng

Nếu bạn phát hiện lỗ hổng bảo mật, hãy báo riêng cho người duy trì dự án TM qua kênh liên hệ của dự án. Vui lòng không đăng chi tiết công khai trước khi lỗi được sửa. Hãy kèm theo phiên bản ứng dụng, hệ điều hành và các bước tái hiện.
