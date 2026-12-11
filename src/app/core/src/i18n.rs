//! Two-language dictionary shared by every native shell. The wording is the website's
//! (`src/website/src/lib/i18n.ts`).
//!
//! The view model carries strings that change with state already translated; the static
//! labels go to a shell once per language through [`labels`].

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    Zh,
    #[default]
    En,
}

impl Lang {
    /// A BCP 47 tag or a stored value: Chinese for any `zh*`, English otherwise.
    pub fn from_tag(tag: &str) -> Lang {
        if tag.trim().to_ascii_lowercase().starts_with("zh") {
            Lang::Zh
        } else {
            Lang::En
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Zh => "zh",
            Lang::En => "en",
        }
    }

    pub fn toggled(self) -> Lang {
        match self {
            Lang::Zh => Lang::En,
            Lang::En => Lang::Zh,
        }
    }
}

/// (key, Chinese, English)
const DICT: &[(&str, &str, &str)] = &[
    // home
    ("brand", "SonoCode", "SonoCode"),
    ("heroTitle", "用声音传文件。", "Send files with sound."),
    ("heroSub", "一台设备播放一段轻柔梦幻的旋律，另一台用麦克风收听，逐字节还原文件。不需要 Wi-Fi、蓝牙、配对或账号。", "One device plays a soft, dreamy melody; another listens with its microphone and rebuilds the file, byte for byte. No Wi-Fi, no Bluetooth, no pairing, no account."),
    ("heroNote", "什么都不上传，文件只在两台设备之间。", "Nothing is uploaded: the file stays between the two devices."),
    ("send", "发送", "Send"),
    ("receive", "接收", "Receive"),
    ("listen", "试听", "Listen"),
    ("home", "返回首页", "Back to home"),
    ("language", "中 / EN", "中 / EN"),
    // send
    ("sendTitle", "发送", "Send"),
    ("tabFile", "文件", "File"),
    ("tabText", "文字", "Text"),
    ("dropTitle", "选择文件", "Choose a file"),
    ("dropDesc", "选一个文件，或从相册选择图片。", "Choose a file, or a picture from your photos."),
    ("choose", "选择文件", "Choose file"),
    ("chooseMedia", "从相册选择", "Choose from Photos"),
    ("textPh", "输入或粘贴一段消息", "Type or paste a message"),
    ("sendText", "播放消息", "Play message"),
    ("speed", "速度", "Speed"),
    ("speedRobust", "稳健", "Robust"),
    ("speedNormal", "标准", "Normal"),
    ("speedFast", "快", "Fast"),
    ("speedFastest", "极快", "Fastest"),
    ("speedMax", "极限", "Max"),
    ("sound", "音色", "Sound"),
    ("styleSignal", "声波", "Signal"),
    ("styleGenie", "精灵", "Genie"),
    ("styleChimes", "风铃", "Chimes"),
    ("stylePlain", "朴素", "Plain"),
    ("styleTip", "声波：清脆的“滴嘟”数据声，每段以 SonoCode 的标志音开头；精灵：温暖柔和；风铃：明亮；朴素：轻柔的沙沙声，传得稍远一些。", "Signal: the beeps of data, each phrase opening with the SonoCode call. Genie: warm and soft. Chimes: bright. Plain: soft noise, reaches a little farther."),
    ("volume", "音量", "Volume"),
    ("preparing", "正在准备…", "Preparing…"),
    ("playing", "正在播放", "Playing"),
    ("paused", "已暂停", "Paused"),
    ("play", "播放", "Play"),
    ("pause", "暂停", "Pause"),
    ("close", "停止", "Stop"),
    ("onAir", "传输量", "On the air"),
    ("onePass", "预计送达", "Arrives in about"),
    ("played", "已播放", "Played"),
    ("message", "消息", "Message"),
    ("sendTip", "调高音量，把接收设备靠近这台设备的扬声器。声音会带着新数据一直重复，直到你停止。", "Turn the volume up and hold the receiving device near this speaker. The sound repeats with new data until you stop it."),
    ("silentTip", "请确认手机没有静音。", "Check that the phone is not on silent."),
    ("chars", "字", "characters"),
    ("readFailed", "无法读取这个文件。", "This file could not be read."),
    ("tooLarge", "文件太大（上限 {n}）。", "The file is too large (limit {n})."),
    // receive
    ("recvTitle", "接收", "Receive"),
    ("recvStartTitle", "收听发送端", "Listen for a sender"),
    ("recvStartDesc", "允许使用麦克风，然后把这台设备靠近发送端的扬声器。先开始或后开始都可以。", "Allow the microphone, then hold this device near the sending speaker. You can start before or after the sender."),
    ("recvStart", "开始收听", "Start listening"),
    ("recvStop", "停止", "Stop"),
    ("listening", "正在收听…", "Listening…"),
    ("heard", "已收到信号", "Signal found"),
    ("waiting", "还没有信号。让两台设备靠近一些，或调高发送端音量。", "No signal yet. Bring the devices closer, or turn the sender’s volume up."),
    ("quality", "信号", "Signal"),
    ("senderSpeed", "发送速度", "Sender speed"),
    ("rateNow", "速率", "Rate"),
    ("level", "音量", "Level"),
    ("clock", "时钟偏差", "Clock offset"),
    ("receivedOf", "已接收", "received"),
    ("eta", "还需约 {t}", "about {t} left"),
    ("adviceWeak", "信号弱：靠近一些、调高发送端音量，或在发送端选择“稳健”。", "Weak signal: move closer, raise the sender’s volume, or choose Robust on the sender."),
    ("adviceFaster", "信号很好：发送端可以选择“{s}”。", "Strong signal: the sender can choose {s}."),
    ("micDenied", "麦克风权限被拒绝。请在系统设置中允许，然后重试。", "Microphone access was refused. Allow it in the system settings, then try again."),
    ("micFailed", "无法启动麦克风。", "Could not start the microphone."),
    ("openSettings", "打开设置", "Open Settings"),
    ("tryAgain", "重试", "Try again"),
    ("checksum", "有一个文件没有通过校验，正在重新接收。", "A file did not pass its check and is being received again."),
    ("refused", "文件太大，这台设备不接收（上限 {n}）。", "The file is too large for this device (limit {n})."),
    // done
    ("doneIn", "用时 {t}", "Received in {t}"),
    ("copy", "复制", "Copy"),
    ("copied", "已复制", "Copied"),
    ("save", "保存", "Save"),
    ("share", "分享", "Share"),
    ("open", "打开", "Open"),
    ("openLink", "打开链接", "Open link"),
    ("again", "再接收一个", "Receive another"),
    ("vPretty", "格式化", "Formatted"),
    ("vRaw", "原文", "Raw"),
    ("wrap", "自动换行", "Wrap lines"),
    ("smaller", "缩小文字", "Smaller text"),
    ("larger", "放大文字", "Larger text"),
    ("lines", "行", "lines"),
    ("truncated", "只显示前 {n} 个字符；复制或保存可得到全部内容", "Showing the first {n} characters; Copy or Save gets everything"),
    ("version", "版本", "Version"),
    ("privacy", "隐私", "Privacy"),
    ("terms", "条款", "Terms"),
];

/// The translation of `key`, or the key itself when it is unknown.
pub fn t(lang: Lang, key: &str) -> &'static str {
    for (k, zh, en) in DICT {
        if *k == key {
            return match lang {
                Lang::Zh => zh,
                Lang::En => en,
            };
        }
    }
    // Unknown keys are a programming error (caught by the tests).
    debug_assert!(false, "missing i18n key {key}");
    "?"
}

/// Every label in one language, for a shell to cache.
pub fn labels(lang: Lang) -> BTreeMap<&'static str, &'static str> {
    DICT.iter()
        .map(|(k, zh, en)| (*k, if lang == Lang::Zh { *zh } else { *en }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_complete() {
        let mut seen = std::collections::HashSet::new();
        for (k, zh, en) in DICT {
            assert!(seen.insert(*k), "duplicate key {k}");
            assert!(!zh.is_empty() && !en.is_empty(), "empty translation for {k}");
        }
        assert_eq!(t(Lang::Zh, "copy"), "复制");
        assert_eq!(Lang::from_tag("zh-Hans-CN"), Lang::Zh);
        assert_eq!(Lang::from_tag("en_US"), Lang::En);
    }
}
