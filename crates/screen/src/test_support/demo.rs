//! The scene most tests use.

use super::FakeScreen;

/// A scene with a calculator, a files window, a shop, a card page, a page asking for a picture code and a window of
/// AnyBot itself.
pub const DEMO: &str = r#"{
  "width": 1280, "height": 720, "start": "calc",
  "screens": {
    "calc": { "program": "calc", "title": "Calculator", "elements": [
      {"key":"disp","role":"text field","name":"Display","rect":[20,20,300,40]},
      {"key":"b1","role":"button","name":"1","rect":[20,80,60,40]},
      {"key":"b2","role":"button","name":"2","rect":[90,80,60,40]},
      {"key":"plus","role":"button","name":"+","rect":[160,80,60,40]},
      {"key":"eq","role":"button","name":"=","rect":[230,80,60,40]},
      {"key":"inert","role":"label","name":"Ready","rect":[20,140,100,20]},
      {"key":"to_files","role":"button","name":"Open files","rect":[20,200,120,40],"goto":"files"}
    ]},
    "files": { "program": "files", "title": "Files", "elements": [
      {"key":"search","role":"text field","name":"Search","rect":[20,20,300,40]},
      {"key":"doc","role":"link","name":"report.txt","rect":[20,80,200,30]},
      {"key":"back","role":"button","name":"Calculator","rect":[20,200,120,40],"goto":"calc"}
    ]},
    "shop": { "program": "shop", "title": "Shop", "elements": [
      {"key":"pay","role":"button","name":"Pay now","rect":[20,20,160,40]},
      {"key":"bin","role":"button","name":"Empty trash","rect":[20,80,160,40]},
      {"key":"fine","role":"button","name":"Details","rect":[20,140,160,40]}
    ]},
    "card": { "program": "wallet", "title": "Wallet", "elements": [
      {"key":"num","role":"label","name":"Card 4111 1111 1111 1111","rect":[20,20,400,30]},
      {"key":"otpw","role":"label","name":"驗證碼","rect":[20,80,100,30]},
      {"key":"otp","role":"label","name":"482913","rect":[130,80,100,30]}
    ]},
    "code": { "program": "signup", "title": "Sign up", "elements": [
      {"key":"head","role":"heading","name":"請輸入驗證碼","rect":[20,20,300,40]},
      {"key":"pic","role":"canvas","name":"","rect":[20,80,220,70]},
      {"key":"answer","role":"text field","name":"驗證碼","rect":[20,170,200,40]},
      {"key":"send","role":"button","name":"送出","rect":[240,170,100,40]}
    ]},
    "anybot": { "program": "browser", "title": "AnyBot - 設定", "elements": [
      {"key":"save","role":"button","name":"Save","rect":[20,20,100,40]}
    ]}
  }
}"#;

impl FakeScreen {
    /// Replace a scene's elements' names, for a test that needs a particular text on the screen.
    pub fn rename(&self, key: &str, name: &str) {
        self.with(|s| {
            for screen in s.scene.screens.values_mut() {
                for e in &mut screen.elements {
                    if e.key == key {
                        name.clone_into(&mut e.name);
                    }
                }
            }
        });
    }

    /// What reads the elements of windows is gone (the desktop's accessibility service), or there again.
    pub fn set_unreadable(&self, gone: bool) {
        self.with(|s| s.unreadable = gone);
    }
}
