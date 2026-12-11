//! Text the screen tool writes for the model (not interface text, so it is
//! not translated through the catalog; `scripts/check-i18n.mjs` skips it).

use serde_json::Value;

use crate::backend::NotReady;

/// Words that say a number next to them is a one-time code (traditional and simplified).
pub const OTP_ZH: &str = "驗證碼";
pub const OTP_CN: &str = "验证码";
pub const AUTH_CODE_ZH: &str = "認證碼";
pub const AUTH_CODE_CN: &str = "认证码";

pub const DESC: &str = "看一台機器的螢幕、用滑鼠鍵盤操作桌面程式。它最慢也最容易點錯：網頁上的事一律用 browser，不要用它看截圖點網頁；能用指令或程式自己的介面做的事也不要用它。";
pub const NOTE_ORDER: &str = "先 screenshot 看畫面和編號（打開程式或網頁後回來的結果已附編號清單，可直接用）。點、打字、按鍵、捲動做完會回文字：做了什麼、最前面的程式和視窗換了沒、多了／不見了／變了哪些元件（附編號和欄位內容），換視窗或換頁附整份清單；照這些文字接著做，要看版面、顏色、圖片才 screenshot。優先用 id 或 name，最後才用座標。type 會先清掉欄位原本的字。等東西出現或消失（載入、轉圈）用 wait，不要一直 screenshot。";
pub const NOTE_KEYS: &str = "key 和沒指定欄位的 type 只送到截圖時最前面的程式；中途換了程式就不送。按快捷鍵（ctrl+w、ctrl+q、ctrl+s）前先確定最前面的是要操作的程式（關掉視窗後可能換了）。";
pub const NOTE_BATCH: &str = "看懂了的 2 到 16 個步驟用 batch 一次做完，最快：填表單時把每一格的 type、勾選放進同一個 batch（不要一格一個呼叫），看回來的「變了」確認每一格的內容都對，再送出（送出也可以放在同一個 batch 的最後一步）。不要重新整理（reload）填到一半的表單，會全部清掉；哪一格錯了就只重打那一格。每一步可以寫 expect（做完畫面上應該看到的字）；失敗、沒看到、最前面的程式換了就會停下。batch 裡不能切換程式。";
pub const NOTE_HANDOFF: &str = "只有登入、驗證碼、確認付款、送出後收不回的事才請使用者：先把畫面帶到那一步，用 hand_over_computer（instruction 寫要他做什麼，done_when 寫做完後畫面上會出現的字），他做完你會自動收到新畫面，接著做。驗證碼（圖片、拼圖、簡訊、email）一律交給使用者：不要讀、說、猜、打圖上的字，也不要先按送出試試看，一看到就馬上 hand_over_computer；他交回來如果還是驗證碼頁（打錯了），就再交一次。其他事情自己決定，不要問。不要替他打密碼，系統的權限、密碼詢問框也不要替他按。";
pub const NOTE_OPEN: &str = "開程式（LibreOffice…）、或用程式打開檔案給使用者看：一律用 open_app，不要用 shell 開有視窗的程式，會被沙盒擋掉。";
pub const NOTE_ZOOM: &str = "字太小就用 zoom 放大一塊區域。";

pub const FIRST_SHOT: &str = "第一張截圖。";
pub const OWN_WINDOW: &str = "這是 AnyBot 自己的視窗，不能操作（點擊和按鍵都不會送出）；要操作的程式請先切到前面（open_app）。";
pub const ONLY_PIXELS: &str =
    "畫面變了，但可以操作的元件和它們的字都沒變（可能只是勾選、顏色或圖片）；要確認就 screenshot。";
pub const SAME_SCREEN: &str = "畫面跟上一步一樣，這個動作可能沒有作用。";
pub const ELEMENTS_HEAD: &str = "可以操作的元件（用編號指定）：";
pub const NO_ELEMENTS: &str = "畫面上沒有讀到可以操作的元件，只能看圖用座標。";
pub const FIELD_VALUE: &str = " 內容：";
pub const NO_LOOK_YET: &str = "還沒有截過圖。先用 screenshot 看一下畫面。";
/// A number given before any look: nothing was done, and the look is given at once (#585).
pub const NO_LOOK_SHOWN: &str = "還沒看過畫面，編號是猜的，所以這一步什麼都沒有做（沒有點、沒有打字）。下面是現在的畫面和編號，照它再做一次。";
/// The name a covered code picture is listed by.
pub const COVERED_CODE: &str = "驗證碼圖片（已遮住，只有使用者能看）";
/// Typing into the field of a code only a person may read.
pub const CAPTCHA_NO_TYPE: &str = "沒有打字：這是驗證碼，只能由使用者自己看圖輸入。現在用 hand_over_computer 請他輸入並送出（done_when 寫送出後會出現的字）。";

/// A look shows a code only a person may read (#585).
pub fn captcha_seen(field: Option<u32>) -> String {
    let at = field.map_or(String::new(), |n| format!("（輸入欄 [{n}]）"));
    format!(
        "畫面上有驗證碼{at}，圖已經遮住：驗證碼只能由使用者自己看圖輸入，你不要猜、不要打字、不要按送出。現在就呼叫 hand_over_computer（instruction：請在畫面上輸入驗證碼並送出；done_when：送出後會出現的字），他做完你會收到新畫面再接著做。"
    )
}
pub const NO_ACTION: &str =
    "action 要寫 screenshot、zoom、click、type、key、scroll、drag、open_app、wait 或 batch";
pub const NEED_WAIT: &str = "wait 要給 text（等它出現）或 gone（等它消失）";

/// `wait` saw what it waited for, after `ms`.
pub fn waited(want: &str, gone: bool, ms: u128) -> String {
    let how = if gone { "消失" } else { "出現" };
    format!("等到「{want}」{how}了（{:.1} 秒）", ms as f64 / 1000.0)
}

/// `wait` gave up after `secs`.
pub fn wait_timeout(want: &str, gone: bool, secs: u64) -> String {
    let how = if gone { "還在" } else { "還沒出現" };
    format!("等了 {secs} 秒，「{want}」{how}")
}
pub const NEED_TARGET: &str = "要給 id、name 或 x 和 y 其中一種";
pub const NEED_TEXT: &str = "type 要給 text";
pub const NEED_KEY: &str = "key 要給按鍵，例如 ctrl+s";
pub const NEED_APP: &str = "open_app 要給 app 的名字";
pub const NEED_REGION: &str = "zoom 要給 x、y、w、h（截圖上的像素）";
pub const REGION_EMPTY: &str = "這一塊不在畫面上";
pub const NEED_STEPS: &str = "batch 要給 2 到 16 個步驟 steps";
pub const BATCH_NO_APP: &str =
    "batch 裡不能切換程式（open_app、alt+tab、super 這類鍵）；先用 open_app 切過去再 screenshot";
pub const BATCH_NESTED: &str = "batch 裡不能再放 batch，也不能放 screenshot、zoom 或 wait";

/// What the user does on a Mac where `app` (empty: not known) may not use the screen yet.
fn mac_permission(app: &str) -> String {
    let app = if app.is_empty() {
        "啟動 AnyBot 的程式"
    } else {
        app
    };
    format!(
        "這台 Mac 還沒允許「{app}」看和操作螢幕。macOS 會跳出詢問視窗，請使用者按「打開系統設定」，把「{app}」的開關打開；沒看到視窗的話，到「管理 → 機器」這台的選單按「打開權限設定」"
    )
}

pub fn not_ready(n: &NotReady) -> String {
    let text = |k: &str| {
        n.params
            .get(k)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    if n.code == "own_window" {
        return OWN_WINDOW.to_owned();
    }
    let why = match n.code.as_str() {
        "no_driver" => "這個版本還沒有可用的螢幕操作底層".to_owned(),
        "no_adapter" => "螢幕操作的底層已經準備好，但這個版本還沒有接上它".to_owned(),
        "no_desktop" => match text("tried").as_str() {
            "" => "這台機器找不到桌面".to_owned(),
            tried => format!("這台機器找不到桌面（{tried}）"),
        },
        "download_failed" => format!("螢幕操作的底層下載失敗：{}", text("why")),
        "bad_checksum" => "螢幕操作的底層下載回來，但檢查碼對不上，沒有使用".to_owned(),
        "permission" => format!("需要在系統設定打開：{}", text("which")),
        "mac_permission" => mac_permission(&text("app")),
        "not_checked" => "還沒檢查過，按「重試」會準備好底層並檢查".to_owned(),
        "input_unsupported" => format!("這個桌面（{}）的滑鼠鍵盤控制還不支援", text("desktop")),
        "portal_declined" => {
            "桌面跳出的「允許遠端控制」視窗沒有按允許；按「重試」會再問一次".to_owned()
        }
        "portal_no_answer" => {
            "桌面跳出的「允許遠端控制」視窗還沒有回答；按「重試」會再問一次".to_owned()
        }
        "portal_missing" => {
            "這個桌面沒有遠端桌面的系統服務（xdg-desktop-portal），沒辦法控制滑鼠鍵盤".to_owned()
        }
        "portal_failed" => format!("桌面的遠端控制沒有開成：{}", text("why")),
        "driver_failed" => format!("螢幕操作的底層沒有回應：{}", text("why")),
        "user_active" => "你正在動滑鼠，先暫停；停下來再試".to_owned(),
        "no_background" => "這台不支援背景操作".to_owned(),
        other => format!("原因代碼 {other}"),
    };
    format!("螢幕操作還沒準備好：{why}")
}

pub fn failed(why: &str) -> String {
    format!("螢幕操作失敗：{why}")
}

pub fn app_is(name: &str) -> String {
    format!("最前面的程式：{name}")
}

pub fn typed_missing(text: &str) -> String {
    format!(
        "上一次打的字「{text}」沒有進到欄位裡（欄位裡沒有剛打的字）；看一下畫面（screenshot）再點欄位重打。"
    )
}

pub fn title_changed(title: &str) -> String {
    format!("視窗標題換成「{title}」。")
}

pub fn front_now(app: &str, title: &str) -> String {
    if title.is_empty() {
        app_is(app)
    } else {
        format!("{}（{title}）", app_is(app))
    }
}

pub fn front_changed(from: &str, to: &str) -> String {
    format!("最前面的程式從 {from} 換成 {to}。")
}

pub fn header(app: &str, title: &str, w: u32, h: u32) -> String {
    if title.is_empty() {
        format!("{} 截圖 {w}×{h}", app_is(app))
    } else {
        format!("{}（{title}） 截圖 {w}×{h}", app_is(app))
    }
}

pub fn list_added(names: &[String]) -> String {
    format!("多了：{}", names.join("、"))
}

pub fn list_gone(names: &[String]) -> String {
    format!("不見了：{}", names.join("、"))
}

pub fn list_changed(names: &[String]) -> String {
    format!("變了：{}", names.join("、"))
}

pub fn no_such_number(n: u32) -> String {
    format!("畫面上沒有編號 {n}，它可能已經不在了；先 screenshot 再選")
}

pub fn no_such_name(name: &str) -> String {
    format!("畫面上找不到字是「{name}」的元件")
}

pub fn many_names(name: &str, found: &[String]) -> String {
    format!("「{name}」有好幾個：{}；用編號指定", found.join("、"))
}

pub fn nothing_there(x: i64, y: i64) -> String {
    format!("座標 ({x}, {y}) 不在畫面上")
}

pub fn not_in_front(now: &str, then: &str) -> String {
    format!("沒有按：現在最前面的是 {now}，不是截圖時的 {then}；先 screenshot")
}

pub fn blocked(why: &str) -> String {
    format!("沒有做：{why}")
}

pub fn done(what: &str) -> String {
    format!("已經{what}。")
}

pub fn expect_missing(step: usize, text: &str) -> String {
    format!("第 {step} 步做完，畫面上沒有看到「{text}」，後面的步驟沒有做")
}

pub fn step_failed(step: usize, why: &str) -> String {
    format!("第 {step} 步沒做成：{why}；後面的步驟沒有做")
}

pub fn step_ok(step: usize, what: &str) -> String {
    format!("第 {step} 步：{what}")
}

pub fn batch_front(step: usize, from: &str, to: &str) -> String {
    format!("第 {step} 步做完，最前面的程式從 {from} 換成 {to}，後面的步驟沒有做")
}

pub fn bad_steps(n: usize) -> String {
    format!("batch 要 2 到 16 個步驟，現在有 {n} 個")
}

/// The Bot waited its turn for the screen as long as it may and did not get it.
pub fn queue_gave_up(bot: &str, minutes: u64) -> String {
    format!(
        "螢幕一直由 {bot} 使用中，排隊等了 {minutes} 分鐘還沒輪到，這一步沒有做。先做別的事（能用指令或 browser 做的就改用它們），晚點再試；或告訴使用者你在等螢幕。"
    )
}

/// The user pressed stop while the Bot waited in line for the screen.
pub fn queue_stopped() -> String {
    "已停止：還在排隊等螢幕，這一步沒有做。".to_owned()
}

/// The Bot got a desktop of its own because another Bot was using the person's (Linux).
pub fn own_desk(bot: &str, display: &str) -> String {
    format!(
        "（{bot} 正在用使用者的螢幕，所以你拿到一個自己的桌面 {display}：你在這裡開的程式和視窗只有你看得到，跟使用者的桌面分開；檔案是同一份，存檔、讀檔照常。之後你這個 Bot 的螢幕操作都在這個桌面，閒置十分鐘會自動關掉。只允許開一個的程式（例如使用者已經開著、同一個設定檔的瀏覽器）可能會開到使用者的桌面上；要上網用 browser 工具，它本來就每個對話各自分開。）"
    )
}

/// The person drove the screen while the Bot's step waited: the step was not done.
pub fn given_back() -> String {
    "使用者剛剛自己操作過螢幕，畫面已經和你上次看到的不一樣，所以你這一步沒有做。先 screenshot 看現在的畫面，再決定接下來怎麼做。".to_owned()
}

/// The user pressed stop while the screen was in the person's hands.
pub fn stopped() -> String {
    "已停止：使用者正在操作螢幕。".to_owned()
}

pub fn clicked(what: &str, right: bool, double: bool) -> String {
    let how = match (right, double) {
        (true, _) => "右鍵點了",
        (_, true) => "連點兩下",
        _ => "點了",
    };
    format!("{how} {what}")
}

pub fn typed_into(what: &str) -> String {
    format!("在 {what} 打了字")
}

pub fn typed_front(app: &str) -> String {
    format!("對最前面的 {app} 打了字")
}

pub fn pressed(combo: &str, app: &str) -> String {
    format!("對 {app} 按了 {combo}")
}

pub fn scrolled(up: bool, n: i64) -> String {
    format!("往{}捲了 {n} 格", if up { "上" } else { "下" })
}

pub fn cursor_at(x: i64, y: i64) -> String {
    format!("游標在 ({x}, {y})")
}

pub fn hovered(what: &str) -> String {
    format!("游標停在 {what} 上")
}

pub fn held(what: &str, ms: i64) -> String {
    format!("按住 {what} {ms} 毫秒後放開")
}

pub fn dragged(from: &str, to: &str) -> String {
    format!("從 {from} 拖到 {to}")
}

pub fn opened(app: &str) -> String {
    format!("打開 {app}，它在最前面了")
}

pub fn opened_not_front(app: &str, front: &str) -> String {
    format!("送出了打開 {app}，但 2.5 秒內最前面的還是 {front}")
}

pub const NO_ELEMENTS_HERE: &str = "這一塊裡沒有可以操作的元件。";

pub fn zoomed(x: i64, y: i64, w: i64, h: i64, times: f64) -> String {
    format!("放大了截圖上 ({x}, {y}) 起 {w}×{h} 的一塊，{times} 倍")
}

/// `hand_over_computer` (#562): the tool, its arguments and what it says when the person is done.
pub const HAND_DESC: &str = "請使用者親手做一步：只用在登入、驗證碼（含拼圖、簡訊、email；驗證碼你絕對不要自己讀或打，看到就交給他）、確認付款、送出後收不回的事。先把那一頁帶到那一步再呼叫。問題卡會替他打開那個畫面：卡在你自己的瀏覽器（browser）裡的頁面，where 寫 browser；在桌面的程式，where 寫 screen；不寫就用你最後操作的那一個。他做完你會自動收到新的頁面或畫面，接著做。其他事情自己決定，不要找使用者。";
pub const HAND_INSTRUCTION: &str =
    "要使用者做什麼，一句白話，不提工具名稱（例如：搜尋網站跳出驗證，請在右邊打開的頁面完成驗證）";
pub const HAND_WHERE: &str =
    "要他做的地方：browser＝你自己的瀏覽器裡的頁面，screen＝桌面；不寫就用你最後操作的那一個";
pub const HAND_DONE_WHEN: &str = "做完之後頁面或畫面上會出現的字（例如「註冊完成」「訂單已成立」、或下一頁的標題）；看到就自動接著做";
pub const HAND_DONE: &str = "我完成了";
/// What separates the ways a `done_when` says the screen could look ("A或B", "A、B", "A/B").
pub const DONE_WHEN_OR: &[char] = &['或', '、', '，', ',', '/', '／'];
pub const HAND_SKIP: &str = "跳過";
pub const HAND_SKIPPED: &str =
    "使用者選擇跳過這一步。不要再要求同一件事；照現在的狀況繼續，或說明做不到的部分。";
pub fn hand_seen(want: &str) -> String {
    format!("畫面上出現了「{want}」：使用者做完了。下面是現在的畫面，先確認再接著做。")
}
pub const HAND_PRESSED: &str = "使用者按了「我完成了」。下面是現在的畫面，先確認再接著做。";
pub fn hand_said(text: &str) -> String {
    format!("使用者沒有按按鈕，而是說：「{text}」。照他說的做；下面是現在的畫面。")
}

/// Words in the name of a browser's address bar, in the languages its screen reader speaks.
pub const ADDRESS_BAR: &[&str] = &["address", "location", "url", "網址"];
pub const NO_VAULT: &str = "這裡沒有秘密庫，不能填秘密";
pub const FILL_NEED_TARGET: &str =
    "填秘密要指定欄位：先 screenshot，再用 id（或 name）指定要填的欄位";
pub const FILL_NO_VALUE: &str = "這筆秘密沒有這一欄的值";
pub const NO_PLACEHOLDER: &str = "沒有打字：{{secret:…}} 只有 shell 指令看得懂，打進欄位就是一串錯的字。要填密碼箱裡的登入、卡片或聯絡資訊，用 type 加 secret（vault_list 的編號）和 field，並用 id 指定欄位。";

pub fn no_such_secret(id: i64) -> String {
    format!("沒有編號 {id} 的秘密；用 vault_list 看有哪些")
}

pub fn not_fillable(name: &str) -> String {
    format!("「{name}」不是登入資訊、卡片或聯絡資訊，不能填進欄位")
}

pub fn bad_fill_field(field: &str) -> String {
    format!("這種秘密沒有「{field}」這一欄")
}

pub fn fill_refused(why: &str) -> String {
    format!("沒有填入：{why}")
}

pub fn secret_filled(name: &str, field: &str, what: &str) -> String {
    format!("把「{name}」的 {field} 填進 {what}（值不顯示）")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // FR-scr-16
    #[test]
    fn the_notes_teach_the_bot_to_ask_the_person_to_take_over_with_a_question_card() {
        assert!(NOTE_HANDOFF.contains("hand_over_computer") && NOTE_HANDOFF.contains("done_when"));
        assert!(given_back().contains("screenshot"));
        // #700: system permission and password dialogs are the person's to answer
        assert!(NOTE_HANDOFF.contains("權限") && NOTE_HANDOFF.contains("不要替他按"));
        // #700: a shortcut goes to the program in front, which may have changed
        assert!(NOTE_KEYS.contains("ctrl+w") && NOTE_KEYS.contains("最前面"));
    }

    // #696: web pages go through the browser tool, never the desktop browser by screenshots
    #[test]
    fn the_screen_is_for_desktop_programs_and_web_pages_go_to_the_browser() {
        assert!(DESC.contains("網頁上的事一律用 browser"));
        for text in [DESC, NOTE_OPEN, HAND_DESC] {
            assert!(!text.contains("使用者平常的瀏覽器"), "{text}");
            assert!(!text.contains("使用者自己的瀏覽器"), "{text}");
        }
    }

    #[test]
    fn every_reason_the_screen_is_not_ready_has_a_sentence_with_its_details() {
        let say = |code: &str, params: Value| not_ready(&NotReady::with(code, params));
        assert!(say("download_failed", json!({"why": "連不上"})).contains("連不上"));
        let mac = say(
            "mac_permission",
            json!({"missing": ["screen_recording"], "app": "AnyBot"}),
        );
        assert!(
            mac.contains("「AnyBot」") && mac.contains("打開權限設定"),
            "{mac}"
        );
        let unknown = say("mac_permission", json!({"missing": ["accessibility"]}));
        assert!(unknown.contains("啟動 AnyBot 的程式"), "{unknown}");
        assert!(say("permission", json!({"which": "輔助使用"})).contains("輔助使用"));
        for code in [
            "no_driver",
            "no_adapter",
            "no_desktop",
            "bad_checksum",
            "no_background",
            "portal_declined",
            "portal_no_answer",
            "portal_missing",
        ] {
            assert!(
                say(code, Value::Null).starts_with("螢幕操作還沒準備好："),
                "{code}"
            );
        }
        assert!(say("something_new", Value::Null).contains("something_new"));
    }

    #[test]
    fn the_short_sentences_carry_their_arguments() {
        assert!(header("Writer", "", 10, 20).contains("10×20"));
        assert!(header("Writer", "doc", 10, 20).contains("（doc）"));
        assert!(front_changed("A", "B").contains('A') && front_changed("A", "B").contains('B'));
        assert!(bad_steps(40).contains("40"));
        assert!(
            queue_gave_up("小幫手", 10).contains("小幫手") && queue_gave_up("a", 10).contains("10")
        );
        assert!(own_desk("小幫手", ":91").contains(":91") && queue_stopped().contains("排隊"));
        assert!(stopped().contains("停止"));
        assert!(opened("Writer").contains("Writer"));
        assert!(opened_not_front("Writer", "Term").contains("Term"));
    }

    #[test]
    fn a_screen_that_is_not_ready_says_which_way_it_is_not() {
        let own = not_ready(&NotReady::new("own_window"));
        assert_eq!(own, OWN_WINDOW);
        let adapter = not_ready(&NotReady::new("no_adapter"));
        let driver = not_ready(&NotReady::new("no_driver"));
        assert!(!adapter.is_empty() && adapter != driver);
        let bare = not_ready(&NotReady::new("no_desktop"));
        let tried = not_ready(&NotReady::with(
            "no_desktop",
            serde_json::json!({"tried": "wayland-0, :0"}),
        ));
        assert!(tried.contains("wayland-0, :0") && !bare.contains("wayland-0"));
        assert!(tried.len() > bare.len());
    }

    #[test]
    fn what_was_done_names_how_and_to_what() {
        assert!(front_now("gedit", "notes.txt").contains("notes.txt"));
        assert_eq!(front_now("gedit", ""), app_is("gedit"));
        let (plain, right, twice) = (
            clicked("OK", false, false),
            clicked("OK", true, true),
            clicked("OK", false, true),
        );
        assert!(plain != right && plain != twice && right != twice);
        assert!([&plain, &right, &twice].iter().all(|s| s.contains("OK")));
        assert!(not_fillable("wifi").contains("wifi"));
        assert!(bad_fill_field("cvv").contains("cvv"));
        assert!(fill_refused("not this site").contains("not this site"));
    }
}
