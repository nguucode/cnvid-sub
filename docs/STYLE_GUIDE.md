# Hướng dẫn dịch: sub video Trung → Việt

Chuyển thể từ [quy trình dịch của thuongtin (Notion: Prompt dịch How To Live Better)](https://thuongtin.notion.site/Prompt-d-ch-How-To-Live-Better-t-ti-ng-Trung-sang-ti-ng-Vi-t-41172ac96186819dae67c730db8d7152), bản khái quát trong vault (`_system/context/translation.md`) và [STYLE_GUIDE của VietHoaGameXua](https://github.com/nguucode/VietHoaGameXua/blob/main/docs/STYLE_GUIDE.md). Bỏ phần EPUB, thêm phần riêng cho phụ đề: lời gốc lấy từ ASR/OCR nên có thể sai, mỗi dòng gắn với một khoảng thời gian, người xem chỉ có vài giây để đọc.

Quy mô một video ngắn (vài phút) là mức "Vừa" trong `translation.md`: có bảng thuật ngữ, một lượt dịch có ngữ cảnh đầy đủ, một lượt soát đối kháng và kiểm tự động.

## 1. Ba thước đo, không thước đo nào bù được cho thước đo khác

- **A. Đúng nghĩa.** Không thêm, không bớt, không bịa. Nguồn mơ hồ thì bản dịch cũng mơ hồ.
- **B. Tiếng Việt tự nhiên.** Người xem đọc một lần là hiểu, không có "mùi convert".
- **C. Đúng làm phụ đề.** Mỗi dòng dịch khớp đúng dòng gốc và timestamp, đọc kịp trong thời gian dòng hiện trên màn hình.

## 2. Văn phong

- **Không translationese** (bẫy riêng của tiếng Trung):
  - Không giữ trật tự từ tiếng Trung. Định ngữ dài kiểu `…的…` phải đảo lại cho đúng tiếng Việt.
  - Không dịch thành ngữ, 成语 từng chữ. Tìm cách nói tương đương; không có thì diễn nghĩa.
  - Không dùng Hán Việt gượng ép kiểu convert ("vô cùng kinh hãi", "hắn trong lòng chấn động"). Chỉ dùng Hán Việt khi thể loại cần (mục 2a) và người xem phổ thông hiểu được.
  - Không lạm dụng bị động "bị/được".
  - Không thêm từ nối máy móc.
- **Chủ ngữ bị lược.** Tiếng Trung hay bỏ chủ ngữ, tân ngữ. Dựng lại từ ngữ cảnh (dòng trước, dòng sau, ai đang nói) rồi mới dịch. Không đoán ra được thì để câu tiếng Việt cũng không có chủ ngữ, miễn vẫn tự nhiên, rồi ghi chú.
- **Không có dấu vết văn AI.** Không tô đậm, không làm thoại kịch tính hơn bản gốc, không thêm câu cảm thán mà bản gốc không có.
- **Giữ giọng nhân vật.** Câu cụt, câu chửi, câu bỏ lửng của nhân vật được giữ nguyên như vậy, không "sửa cho hay".
- **Câu nói đùa, chơi chữ** (đồng âm, 谐音梗): ưu tiên giữ ý buồn cười. Không giữ được thì dịch nghĩa và ghi chú.

## 2a. Tệp keyword của video (làm trước khi dịch)

Đọc **toàn bộ** lời gốc trước khi dịch dòng đầu tiên. Video ngắn nên luôn làm được.

1. Chốt 2–3 keyword về thể loại và bối cảnh. Ví dụ: cổ trang/cung đấu, tiên hiệp/huyền huyễn, đô thị hiện đại, hài, review/vlog, AI 漫剧 (phim AI).
2. Ghi kèm hệ quả văn phong:
   - **Cổ trang, tiên hiệp:** giọng hơi cổ. Xưng hô ta/ngươi, bổn cung, trẫm, thần, nô tỳ. Tên người, tên địa danh, chiêu thức đọc Hán Việt.
   - **Hiện đại:** giọng đời thường. Xưng hô tôi/anh/em/cậu/mày/tao theo quan hệ. Tên người vẫn đọc Hán Việt; tên thương hiệu, app, địa danh có tên quen thì dùng tên quen.
   - **Review, vlog, thuyết minh:** giọng nói chuyện với người xem. Người dẫn xưng "mình", gọi người xem là "các bạn"; người dẫn xưng "tôi" thì gọi "mọi người".
3. Ghi vào `glossary.md` cạnh output của video (hoặc của cả series, dùng lại cho các tập sau).

## 2b. Xưng hô

Đây là chỗ dịch Trung → Việt hay sai nhất: `你/我/他` không mang thông tin quan hệ, còn tiếng Việt bắt buộc phải chọn.

- Xác định **ai nói với ai**, giới tính, vai vế, quan hệ (vợ chồng, chủ tớ, kẻ thù…) từ ngữ cảnh trước khi chọn đại từ.
- Mỗi **cặp nhân vật** dùng một cách xưng hô cố định, ghi vào bảng xưng hô trong `glossary.md`. Chỉ đổi khi quan hệ trong truyện đổi (ví dụ từ thù thành yêu), và ghi lại đổi từ dòng nào.
- Không rõ người nói (giọng thuyết minh, giọng vô danh): dùng ngôi trung tính kiểu "tôi – anh/cô" hoặc "ta – ngươi" tùy thể loại. Không gán giới tính khi chưa có căn cứ.
- `他/她` khi chỉ người thứ ba: dùng "hắn/y/nàng/chàng/ông ta/cô ấy…" theo giọng của **người đang nói** và thể loại.

## 2c. Tên riêng và thuật ngữ

- **Tên người Trung đọc Hán Việt** (林婉儿 → Lâm Uyển Nhi). Không giữ pinyin, trừ người thật nổi tiếng mà người Việt quen gọi theo kiểu khác.
- **Danh xưng, chức vị:** cổ trang thì Hán Việt (王爷 → vương gia, 皇后 → hoàng hậu). Hiện đại thì dịch nghĩa (总裁 → chủ tịch/tổng tài, theo giọng của video).
- **Thuật ngữ mạng, slang** (yyds, 绝绝子, 内卷, 躺平): dịch theo nghĩa, chọn từ người Việt trẻ đang dùng. Từ nào đã quen ở Việt Nam (nội cuốn, nằm thẳng) thì có thể giữ.
- **Mỗi khái niệm chỉ một cách gọi** trong cả video và cả series. Ghi vào `glossary.md`.

## 3. Lời gốc từ ASR/OCR có thể sai

Lời tiếng Trung không phải bản gốc của tác giả mà là kết quả nhận dạng giọng nói (ASR) hoặc đọc chữ trên hình (OCR).

- **ASR hay sai chữ đồng âm** (他/她/它, 在/再, tên riêng viết sai chữ). Nếu chữ sai làm câu vô nghĩa mà ngữ cảnh chỉ rõ chữ đúng thì dịch theo chữ đúng và ghi chú "nguồn có thể sai: X → Y". **Không sửa cột tiếng Trung gốc.**
- **OCR hay sai chữ có nét gần giống** (己/已/巳, 末/未), và hay dính chữ watermark, tên kênh vào dòng thoại. Bỏ chữ watermark ra khỏi dòng thoại rồi ghi chú.
- **Nguồn vô nghĩa, không cứu được:** để trống cột dịch và ghi chú `nguon_hong`. Không bịa ra câu cho xuôi.
- **Phồn thể/giản thể:** cột gốc nên là giản thể. Gặp phồn thể thì dịch bình thường; việc chuyển chữ do bước nhận dạng lo, không phải người dịch.

## 4. Quy tắc phụ đề (cổng G9, kiểm tự động)

- **Một dòng gốc ↔ một dòng dịch.** Không gộp, không tách, không đổi thứ tự, không đổi `id`, không sửa timestamp. Câu bị cắt ngang qua hai dòng thì mỗi dòng dịch phần tương ứng, sao cho hai dòng ghép lại vẫn đọc xuôi.
- **Độ dài:** tối đa khoảng 22 ký tự/giây, tính từ lúc dòng hiện đến khi dòng sau xuất hiện. Ngưỡng này nới hơn chuẩn 17 vì thoại phim ngắn rất nhanh. Tiếng Việt thường dài gấp 2–3 lần số chữ Hán. Dòng quá dài thì rút gọn cách diễn đạt, không bỏ ý chính.
- **Không còn chữ Hán trong cột tiếng Việt**, trừ khi có chủ ý (ví dụ tên trên biển hiệu) và có ghi chú.
- **Dấu câu kiểu Việt:** `，。？！：“”` đổi thành `, . ? ! : " "`. Giữ dấu `…` khi nhân vật bỏ lửng.
- **CSV:** UTF-8 có BOM (`utf-8-sig`) để Excel đọc đúng chữ Hán và dấu tiếng Việt. Cột tối thiểu: `id, start, end, zh, vi, note`.

## 5. Mức lỗi

| Mức | Ví dụ |
|---|---|
| CRITICAL | Dòng dịch rỗng mà nguồn không hỏng, lệch dòng hoặc số dòng không khớp, sai nghĩa làm người xem hiểu ngược. |
| HIGH | Mất ý, bịa thêm ý, sai xưng hô (sai giới tính, sai vai vế), tên riêng không thống nhất với glossary, còn chữ Hán trong bản Việt. |
| MEDIUM | Không tự nhiên, mùi convert, Hán Việt gượng, dòng quá dài so với thời lượng. |
| LOW | Lỗi vặt dấu câu, viết hoa, chính tả nhỏ. |

## 6. Sửa một lỗi (10 bước)

1. Xác định vị trí (`id` + timestamp).
2. Đọc dòng gốc **trong ngữ cảnh**: vài dòng trước và sau, ai đang nói. Có nghi ngờ thì xem lại đoạn video đó.
3. Hiểu nghĩa gốc. Nghi nguồn sai thì áp mục 3.
4. Ghi lý do sai.
5. Viết bản sửa.
6. So lại với tiếng Trung.
7. Đọc lại xem có tự nhiên không, có đọc kịp không.
8. Ghi vào file.
9. Rà các dòng xung quanh.
10. **Tìm lỗi cùng kiểu trong cả video, cả series** và sửa hết. Nếu là quy tắc mới thì cập nhật file này hoặc `glossary.md`.

## 7. Điều kiện PASS (cứng)

- Kiểm tự động: 0 CRITICAL, 0 HIGH.
- 0 chỗ mất ý, 0 ý bịa thêm.
- Xưng hô và tên riêng khớp `glossary.md`.
- Đã có một lượt review đối kháng độc lập (G11): người soát chủ động tìm lỗi, không đọc chỉ để xác nhận.
- Đã xem thử vài đoạn có sub chạy trên video (thay cho bước "đọc trọn chương" của bản gốc).

Điểm số chỉ là phụ. Không đánh PASS giả.

## 8. Quy trình mỗi video

Tách audio → nhận dạng lời gốc (ASR, hoặc OCR nếu video có sub cứng) → đọc toàn bộ lời gốc, chốt keyword, nhân vật, bảng xưng hô, glossary (mục 2a–2c) → dịch theo lô **có ngữ cảnh**, mỗi lô kèm vài dòng trước và sau → kiểm tự động → review đối kháng → sửa CRITICAL/HIGH → xuất CSV.
