---
name: 每日打卡
description: 在記錄檔裡記下今天最重要的一件事
---

打開 ~/Documents/每日記錄.md（沒有就在文件資料夾建一個），在當天日期下寫一行：今天做完的最重要一件事，一句話就好。寫完把那一行唸給使用者聽。

可以用 shell 先確認檔案在、看最後五行：`mkdir -p ~/Documents && touch ~/Documents/每日記錄.md && tail -n 5 ~/Documents/每日記錄.md`。
