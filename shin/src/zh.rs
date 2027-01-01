//! Simplified Chinese for the port's own texts (the Advanced tab, the Controls screen, Exit, the galleries' help and
//! notices, the save problems), which no patch translates: the Chinese fan patch covers only the original's.
//!
//! They show when the executable's texts are the Chinese patch's ([`chinese`]), drawn with the game's font as the
//! Japanese ones are. A text missing from the table stays English, as the Advanced tab's label does: the other tabs'
//! labels are English art in every language. Every character here is in the Chinese patch's `system.fnt`.

/// The Chinese patch's reset question contains Han characters and no Japanese kana.
pub fn chinese() -> bool {
    is_chinese_text(&crate::adv::menu::config_menu::reset_question())
}

fn is_chinese_text(text: &str) -> bool {
    let has_han = text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
    let has_kana = text
        .chars()
        .any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{ff66}'..='\u{ff9f}'));
    has_han && !has_kana
}

/// A text the port has in English only, in Chinese when the game is
pub fn or_english(english: &'static str) -> &'static str {
    if chinese() {
        text(english).unwrap_or(english)
    } else {
        english
    }
}

/// A text the port has in English and Japanese, in the executable's language (Chinese from the table, else English)
pub fn pick(english: &'static str, japanese: &'static str) -> &'static str {
    if !crate::adv::menu::config_menu::japanese() {
        english
    } else if chinese() {
        text(english).unwrap_or(english)
    } else {
        japanese
    }
}

/// Only the Controls screen uses these names. HUD key caps keep their short labels.
pub fn key_label(input: crate::bindings::Input) -> String {
    use shin_input::inputs::{KeyCode as K, MouseButton as M};

    use crate::bindings::Input::{Key, Mouse};

    match input {
        Mouse(M::Left) => "左键",
        Mouse(M::Right) => "右键",
        Mouse(M::Middle) => "中键",
        Mouse(M::WheelUp) => "滚轮上",
        Mouse(M::WheelDown) => "滚轮下",
        Key(K::Space) => "空格",
        Key(K::Enter) => "回车",
        Key(K::Backspace) => "退格",
        Key(K::Tab) => "制表",
        Key(K::CapsLock) => "大写锁定",
        Key(K::ContextMenu) => "菜单",
        Key(K::ControlLeft) => "左Ctrl",
        Key(K::ControlRight) => "右Ctrl",
        Key(K::ShiftLeft) => "左Shift",
        Key(K::ShiftRight) => "右Shift",
        Key(K::AltLeft) => "左Alt",
        Key(K::AltRight) => "右Alt",
        Key(K::SuperLeft) => "左Super",
        Key(K::SuperRight) => "右Super",
        Key(K::ArrowUp) => "上",
        Key(K::ArrowDown) => "下",
        Key(K::ArrowLeft) => "左",
        Key(K::ArrowRight) => "右",
        Key(K::Home) => "行首",
        Key(K::End) => "行尾",
        Key(K::Delete) => "删除",
        Key(K::Insert) => "插入",
        Key(K::Help) => "帮助",
        Key(K::NumLock) => "数字锁定",
        Key(K::NumpadAdd) => "小键盘+",
        Key(K::NumpadSubtract) => "小键盘-",
        Key(K::NumpadMultiply) => "小键盘*",
        Key(K::NumpadDivide) => "小键盘/",
        Key(K::NumpadEnter) => "小键盘回车",
        Key(K::NumpadBackspace) => "小键盘退格",
        Key(K::NumpadClear) => "小键盘清除",
        Key(K::NumpadClearEntry) => "小键盘清除输入",
        Key(K::NumpadComma) => "小键盘,",
        Key(K::NumpadDecimal) => "小键盘.",
        Key(K::NumpadEqual) => "小键盘=",
        Key(K::NumpadHash) => "小键盘#",
        Key(K::NumpadMemoryAdd) => "小键盘M+",
        Key(K::NumpadMemoryClear) => "小键盘MC",
        Key(K::NumpadMemoryRecall) => "小键盘MR",
        Key(K::NumpadMemoryStore) => "小键盘MS",
        Key(K::NumpadMemorySubtract) => "小键盘M-",
        Key(K::NumpadParenLeft) => "小键盘(",
        Key(K::NumpadParenRight) => "小键盘)",
        Key(K::NumpadStar) => "小键盘星号",
        Key(K::FnLock) => "Fn锁定",
        Key(K::PrintScreen) => "截屏",
        Key(K::ScrollLock) => "滚动锁定",
        Key(K::Pause) => "暂停",
        Key(K::BrowserBack) => "后退",
        Key(K::BrowserFavorites) => "收藏夹",
        Key(K::BrowserForward) => "前进",
        Key(K::BrowserHome) => "主页",
        Key(K::BrowserRefresh) => "刷新",
        Key(K::BrowserSearch) => "搜索",
        Key(K::BrowserStop) => "停止加载",
        Key(K::Eject) => "弹出",
        Key(K::LaunchApp1) => "启动应用1",
        Key(K::LaunchApp2) => "启动应用2",
        Key(K::LaunchMail) => "邮件",
        Key(K::MediaPlayPause) => "播放或暂停",
        Key(K::MediaSelect) => "选择媒体",
        Key(K::MediaStop) => "停止播放",
        Key(K::MediaTrackNext) => "下一曲",
        Key(K::MediaTrackPrevious) => "上一曲",
        Key(K::Power) => "电源",
        Key(K::Sleep) => "睡眠",
        Key(K::AudioVolumeDown) => "降低音量",
        Key(K::AudioVolumeMute) => "静音",
        Key(K::AudioVolumeUp) => "提高音量",
        Key(K::WakeUp) => "唤醒",
        Key(K::Turbo) => "加速",
        Key(K::Abort) => "中止",
        Key(K::Resume) => "继续",
        Key(K::Suspend) => "挂起",
        Key(K::Again) => "重做",
        Key(K::Copy) => "复制",
        Key(K::Cut) => "剪切",
        Key(K::Find) => "查找",
        Key(K::Open) => "打开",
        Key(K::Paste) => "粘贴",
        Key(K::Props) => "属性",
        Key(K::Select) => "选择",
        Key(K::Undo) => "撤销",
        Key(K::IntlBackslash) => "国际反斜线",
        Key(K::IntlRo) => "日文Ro",
        Key(K::IntlYen) => "日元",
        Key(K::Convert) => "转换",
        Key(K::NonConvert) => "无转换",
        Key(K::KanaMode) => "假名模式",
        Key(K::Hiragana) => "平假名",
        Key(K::Katakana) => "片假名",
        Key(K::Lang1) => "语言1",
        Key(K::Lang2) => "语言2",
        Key(K::Lang3) => "语言3",
        Key(K::Lang4) => "语言4",
        Key(K::Lang5) => "语言5",
        Key(K::Numpad0) => "小键盘0",
        Key(K::Numpad1) => "小键盘1",
        Key(K::Numpad2) => "小键盘2",
        Key(K::Numpad3) => "小键盘3",
        Key(K::Numpad4) => "小键盘4",
        Key(K::Numpad5) => "小键盘5",
        Key(K::Numpad6) => "小键盘6",
        Key(K::Numpad7) => "小键盘7",
        Key(K::Numpad8) => "小键盘8",
        Key(K::Numpad9) => "小键盘9",
        _ => return input.label(),
    }
    .to_owned()
}

/// The Chinese for the port's English `text`
pub fn text(english: &str) -> Option<&'static str> {
    Some(match english {
        // the Advanced tab (its own label stays English, as the other tabs' art)
        "Window mode" => "窗口模式",
        "Windowed" => "窗口",
        "Borderless" => "无边框",
        "Fullscreen" => "全屏",
        "Window size" => "窗口大小",
        "V-Sync" => "垂直同步",
        "Frame-rate cap" => "帧率上限",
        "Off" => "关",
        "Supersampling" => "超采样",
        "Resolution" => "分辨率",
        "Full" => "原生",
        "Keep screen on" => "屏幕常亮",
        "Status bar" => "状态栏",
        "Sound in the background" => "后台播放声音",
        "Vibration" => "振动",
        "Borders" => "画面边框",
        "Art" => "背景",
        "Black" => "黑色",
        "Quick buttons" => "快捷按钮",
        "Button prompts" => "按键图标",
        "Auto" => "自动",
        "Keyboard" => "键盘",
        "Confirm button" => "确认键",
        "Right" => "右",
        "Bottom" => "下",
        "Discord status" => "Discord 状态",
        "Controls…" => "按键设置",
        // the Controls screen
        "Advance / Confirm" => "前进 / 确认",
        "Cancel / Back" => "取消 / 返回",
        "System menu" => "系统菜单",
        "Backlog" => "历史记录",
        "Auto mode" => "自动模式",
        "Skip mode" => "快进模式",
        "Hold to fast-forward" => "按住快进",
        "Next chapter" => "下一章节",
        "Previous chapter" => "上一章节",
        "Save (gallery / quick save)" => "保存（鉴赏 / 快速存档）",
        "Quick load" => "快速读档",
        "Screenshot" => "截图",
        "Roll back" => "回退",
        "Page up" => "上一页",
        "Page down" => "下一页",
        "Action" => "操作",
        "Keyboard / Mouse" => "键盘 / 鼠标",
        "Controller" => "手柄",
        "Press a key…" => "请按下按键…",
        "Press a button…" => "请按下手柄按键…",
        "Hold Esc or B to cancel" => "长按 Esc 或 B 取消",
        "Already used by: " => "已被占用：",
        "Reset all controls to default?" => "要将所有按键恢复为默认设置吗？",
        // the title's Exit: the heading stays English, as the patch's own panels keep theirs
        "Close the game." => "退出游戏。",
        // the galleries and the story's touch buttons
        "Save" => "保存",
        "Zoom" => "放大",
        "Hide UI" => "隐藏界面",
        "Previous" => "上一张",
        "Quick save" => "快速存档",
        // the save problems, which the patch leaves in Japanese
        "The save data is damaged and can't be loaded.@rThe game will start from the beginning." => {
            "存档数据已损坏，无法读取。@r将从头开始游戏。"
        }
        "This save data is from a newer version of the game.@rThe game will start with a new save." => {
            "该存档数据来自更新版本的游戏。@r将使用新的存档开始游戏。"
        }
        "The save data could not be read.@rNothing will be saved this time." => {
            "无法读取存档数据。@r本次游戏将不会保存。"
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn recognises_the_chinese_reset_question() {
        assert!(super::is_chinese_text("您确定要将设置还原为初始值吗？"));
        for other in [
            "設定を初期値に戻します。よろしいですか？",
            "設定リセット",
            "設定ﾘｾｯﾄ",
            "Reset ALL settings to default?",
            "Reset “all” settings…",
            "Сбросить настройки?",
            "설정을 초기화할까요?",
            "Réinitialiser les réglages ?",
            "¿Restablecer la configuración?",
            "",
        ] {
            assert!(!super::is_chinese_text(other), "{other}");
        }
    }

    #[test]
    fn controls_translate_labels_but_keep_settings_names() {
        use shin_input::inputs::MouseButton;

        use crate::bindings::Input;

        for (name, label, chinese) in [
            ("Space", "Space", "空格"),
            ("Enter", "Enter", "回车"),
            ("Backspace", "BkSp", "退格"),
            ("MouseRight", "Right click", "右键"),
            ("MouseMiddle", "Middle click", "中键"),
            ("WheelUp", "Wheel up", "滚轮上"),
            ("WheelDown", "Wheel down", "滚轮下"),
            ("ArrowUp", "Up", "上"),
            ("ArrowDown", "Down", "下"),
            ("ArrowLeft", "Left", "左"),
            ("ArrowRight", "Right", "右"),
            ("ShiftLeft", "LShift", "左Shift"),
            ("ControlRight", "RCtrl", "右Ctrl"),
            ("PageUp", "PgUp", "PgUp"),
            ("PageDown", "PgDn", "PgDn"),
            ("NumpadEnter", "NumEnter", "小键盘回车"),
            ("KeyA", "A", "A"),
            ("Digit0", "0", "0"),
            ("F12", "F12", "F12"),
            ("Escape", "Esc", "Esc"),
        ] {
            let input = Input::parse(name).unwrap();
            assert_eq!(super::key_label(input), chinese);
            assert_eq!(input.label(), label);
            assert_eq!(input.name(), name);
        }
        assert_eq!(super::text("Page up"), Some("上一页"));
        assert_eq!(super::text("Page down"), Some("下一页"));
        // The left button is the pointer, never a binding.
        assert_eq!(super::key_label(Input::Mouse(MouseButton::Left)), "左键");
        assert_eq!(Input::parse("MouseLeft"), None);
    }

    /// Every text the port shows in English and Japanese has its Chinese, except the Advanced tab's label and those
    /// that are the same in every language (sizes, rates, brand names)
    #[test]
    fn the_tables_texts_are_translated() {
        assert_eq!(super::text("Advanced"), None, "the tab stays English");
        for english in [
            "Window mode",
            "Windowed",
            "Borderless",
            "Fullscreen",
            "Window size",
            "V-Sync",
            "Frame-rate cap",
            "Off",
            "Supersampling",
            "Resolution",
            "Full",
            "Keep screen on",
            "Status bar",
            "Sound in the background",
            "Vibration",
            "Borders",
            "Art",
            "Black",
            "Quick buttons",
            "Button prompts",
            "Auto",
            "Keyboard",
            "Confirm button",
            "Right",
            "Bottom",
            "Discord status",
            "Controls…",
            "Advance / Confirm",
            "Cancel / Back",
            "System menu",
            "Backlog",
            "Auto mode",
            "Skip mode",
            "Hold to fast-forward",
            "Next chapter",
            "Previous chapter",
            "Save (gallery / quick save)",
            "Quick load",
            "Screenshot",
            "Roll back",
            "Page up",
            "Page down",
            "Action",
            "Keyboard / Mouse",
            "Controller",
            "Press a key…",
            "Press a button…",
            "Hold Esc or B to cancel",
            "Already used by: ",
            "Reset all controls to default?",
            "Close the game.",
            "Save",
            "Zoom",
            "Hide UI",
            "Previous",
            "Quick save",
            "The save data is damaged and can't be loaded.@rThe game will start from the beginning.",
            "This save data is from a newer version of the game.@rThe game will start with a new save.",
            "The save data could not be read.@rNothing will be saved this time.",
        ] {
            assert!(super::text(english).is_some(), "{english}");
        }
        assert_eq!(super::text("1280 x 720"), None);
    }
}
